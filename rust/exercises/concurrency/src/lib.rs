//! ライブラリ側（`notes/rust-concurrency.md`）。
//!
//! 並行処理の部品のうち、**テストで結果を確かめられるもの**をまとめてある。
//! `main.rs` からは `concurrency::...` として使う。
//!
//! | 章 | このファイルの中身 |
//! |---|---|
//! | 4 | `Accounts`（ロックの順番を揃えてデッドロックを避ける振替） |
//! | 6 | `HitCounter`（アトミック型のカウンタ） |
//! | 7 | `JobQueue<T>`（`Mutex` + `Condvar` の待ち合わせ） |
//! | 8 | `parallel_sum` / `parallel_map_reduce`（`chunks` + `thread::scope`） |
//! | 10 | `Entry` / `trial_balance` / `trial_balance_parallel` / `import_pipeline`（ステージ2 のスケッチ） |

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Condvar, Mutex};
use std::thread;

// ---------------------------------------------------------------------------
// 4. ロックの順番 — デッドロックを避ける
// ---------------------------------------------------------------------------

/// 口座ごとに `Mutex` を持つ。振替は 2 つのロックを同時に取る必要がある
#[derive(Debug)]
pub struct Accounts {
    balances: Vec<Mutex<i64>>,
}

/// 振替の失敗理由
#[derive(Debug, PartialEq, Eq)]
pub enum TransferError {
    SameAccount,
    NoSuchAccount(usize),
    Insufficient { balance: i64, amount: i64 },
}

impl Accounts {
    pub fn new(initial: &[i64]) -> Self {
        Accounts {
            balances: initial.iter().map(|&b| Mutex::new(b)).collect(),
        }
    }

    /// `from` から `to` へ `amount` を移す。
    ///
    /// **常に添字の小さい口座から先にロックする**。
    /// 「A→B」と「B→A」が同時に走っても、どちらも A を先に取りに行くので、
    /// 「互いに相手のロックを待つ」状態（デッドロック）にならない。
    pub fn transfer(&self, from: usize, to: usize, amount: i64) -> Result<(), TransferError> {
        if from == to {
            return Err(TransferError::SameAccount);
        }
        for i in [from, to] {
            if i >= self.balances.len() {
                return Err(TransferError::NoSuchAccount(i));
            }
        }

        let (first, second) = if from < to { (from, to) } else { (to, from) };
        let mut a = self.balances[first].lock().unwrap();
        let mut b = self.balances[second].lock().unwrap();
        let (src, dst) = if from < to {
            (&mut *a, &mut *b)
        } else {
            (&mut *b, &mut *a)
        };

        if *src < amount {
            return Err(TransferError::Insufficient {
                balance: *src,
                amount,
            });
        }
        *src -= amount;
        *dst += amount;
        Ok(())
    }

    /// 全口座の残高。1 口座ずつロックするので、振替の途中では合計がずれて見えることがある
    pub fn snapshot(&self) -> Vec<i64> {
        self.balances.iter().map(|m| *m.lock().unwrap()).collect()
    }

    pub fn total(&self) -> i64 {
        self.snapshot().iter().sum()
    }
}

// ---------------------------------------------------------------------------
// 6. アトミック型
// ---------------------------------------------------------------------------

/// 件数を数えるだけのカウンタ。`Mutex` を使わず、`&self` のまま増やせる。
///
/// 「何回呼ばれたか」だけが欲しく、他のデータとの前後関係は要らないので `Relaxed` で足りる
#[derive(Debug, Default)]
pub struct HitCounter {
    hits: AtomicU64,
}

impl HitCounter {
    pub const fn new() -> Self {
        HitCounter {
            hits: AtomicU64::new(0),
        }
    }

    /// 増やす前の値を返す
    pub fn hit(&self) -> u64 {
        self.hits.fetch_add(1, Ordering::Relaxed)
    }

    pub fn get(&self) -> u64 {
        self.hits.load(Ordering::Relaxed)
    }
}

// ---------------------------------------------------------------------------
// 7. Mutex + Condvar — 空なら待つキュー
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct QueueState<T> {
    items: VecDeque<T>,
    closed: bool,
}

/// 複数の worker が仕事を取り合うキュー。
///
/// - `pop` はキューが空なら**眠って待つ**（ビジーループで CPU を使わない）
/// - `close` すると、空になった時点で `pop` が `None` を返し、worker のループが終わる
#[derive(Debug)]
pub struct JobQueue<T> {
    state: Mutex<QueueState<T>>,
    ready: Condvar,
}

impl<T> Default for JobQueue<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> JobQueue<T> {
    pub fn new() -> Self {
        JobQueue {
            state: Mutex::new(QueueState {
                items: VecDeque::new(),
                closed: false,
            }),
            ready: Condvar::new(),
        }
    }

    pub fn push(&self, item: T) {
        self.state.lock().unwrap().items.push_back(item);
        self.ready.notify_one(); // 眠っている worker を 1 つ起こす
    }

    pub fn close(&self) {
        self.state.lock().unwrap().closed = true;
        self.ready.notify_all(); // 全員起こして、終わりを知らせる
    }

    /// 仕事を 1 つ取る。空なら待ち、閉じられて空なら `None`
    pub fn pop(&self) -> Option<T> {
        let guard = self.state.lock().unwrap();
        // wait_while は「条件が true の間」眠る。起きたら必ず条件を確かめ直す（spurious wakeup 対策）
        let mut state = self
            .ready
            .wait_while(guard, |s| s.items.is_empty() && !s.closed)
            .unwrap();
        state.items.pop_front()
    }
}

// ---------------------------------------------------------------------------
// 8. データ並列 — chunks + thread::scope
// ---------------------------------------------------------------------------

/// `xs` を `threads` 個ほどの塊に分けて、塊ごとに別スレッドで足す
pub fn parallel_sum(xs: &[i64], threads: usize) -> i64 {
    parallel_map_reduce(xs, threads, |chunk| chunk.iter().sum(), |a, b| a + b, 0)
}

/// 手作りの並列 map-reduce。
///
/// - `map`: 塊 1 つを結果 1 つに変える。複数スレッドから**同時に**呼ばれるので `Fn + Sync`
/// - `reduce`: 結果同士をまとめる。呼び出し元のスレッドで、塊の順に呼ぶ
/// - `xs` は借用のまま各スレッドに渡す（`thread::scope` なので `'static` は要らない）
pub fn parallel_map_reduce<T, R, M, F>(xs: &[T], threads: usize, map: M, reduce: F, init: R) -> R
where
    T: Sync,
    R: Send,
    M: Fn(&[T]) -> R + Sync,
    F: Fn(R, R) -> R,
{
    if xs.is_empty() {
        return init;
    }
    let threads = threads.max(1);
    let chunk_size = xs.len().div_ceil(threads);
    let map = &map;

    thread::scope(|s| {
        let handles: Vec<_> = xs
            .chunks(chunk_size)
            .map(|chunk| s.spawn(move || map(chunk)))
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap())
            .fold(init, &reduce)
    })
}

// ---------------------------------------------------------------------------
// 10. ステージ2 のスケッチ — 仕訳の集計
// ---------------------------------------------------------------------------

/// 仕訳の 1 行（簡略版）。金額は整数（円）。借方は正、貸方は負で持つ
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub account: String,
    pub amount: i64,
}

impl Entry {
    pub fn new(account: impl Into<String>, amount: i64) -> Self {
        Entry {
            account: account.into(),
            amount,
        }
    }

    /// `"現金,1000"` の形を読む
    pub fn parse(line: &str) -> Result<Self, String> {
        let (account, amount) = line
            .split_once(',')
            .ok_or_else(|| format!("カンマがない: {line:?}"))?;
        let amount = amount
            .trim()
            .parse()
            .map_err(|e| format!("金額が読めない: {line:?} ({e})"))?;
        Ok(Entry::new(account.trim(), amount))
    }
}

/// 逐次版の試算表。勘定科目ごとに合計する
pub fn trial_balance(entries: &[Entry]) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for e in entries {
        *out.entry(e.account.clone()).or_insert(0) += e.amount;
    }
    out
}

/// 並列版の試算表。塊ごとに `trial_balance` を作り、最後にマージする。
///
/// 共有の `Mutex<BTreeMap>` に全スレッドが書き込む形にすると、ロックの取り合いで遅くなる。
/// **スレッドごとに手元で集計し、最後に 1 回だけまとめる**のが基本形
pub fn trial_balance_parallel(entries: &[Entry], threads: usize) -> BTreeMap<String, i64> {
    parallel_map_reduce(
        entries,
        threads,
        trial_balance,
        |mut acc, part| {
            for (k, v) in part {
                *acc.entry(k).or_insert(0) += v;
            }
            acc
        },
        BTreeMap::new(),
    )
}

/// 取り込みの結果
#[derive(Debug, PartialEq, Eq)]
pub struct ImportReport {
    pub balances: BTreeMap<String, i64>,
    pub errors: Vec<String>,
}

/// 「読む」スレッドと「集計する」スレッドをチャネルでつなぐ。
///
/// - parser スレッドは行を `Entry` に変えて送る。読めない行は別のチャネルでエラーとして送る
/// - 集計は呼び出し元のスレッドで、チャネルを `for` で回す
/// - parser が終わって `Sender` が drop されると、`for` が終わる
/// - `sync_channel(bound)` なので、集計が遅いと parser は送信で待たされる（背圧）
pub fn import_pipeline(lines: Vec<String>, bound: usize) -> ImportReport {
    let (entry_tx, entry_rx) = mpsc::sync_channel::<Entry>(bound);
    let (err_tx, err_rx) = mpsc::channel::<String>();

    let parser = thread::spawn(move || {
        for line in lines {
            match Entry::parse(&line) {
                Ok(e) => entry_tx.send(e).unwrap(),
                Err(msg) => err_tx.send(msg).unwrap(),
            }
        }
        // ここで entry_tx と err_tx が drop され、受信側のループが終わる
    });

    let mut balances = BTreeMap::new();
    for e in entry_rx {
        *balances.entry(e.account).or_insert(0) += e.amount;
    }
    parser.join().unwrap();

    ImportReport {
        balances,
        errors: err_rx.into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn transfer_keeps_total_under_contention() {
        let accounts = Arc::new(Accounts::new(&[1_000, 1_000, 1_000]));
        let handles: Vec<_> = (0..8)
            .map(|t| {
                let accounts = Arc::clone(&accounts);
                thread::spawn(move || {
                    for i in 0..1_000 {
                        let from = (t + i) % 3;
                        let to = (t + i + 1 + t % 2) % 3;
                        let _ = accounts.transfer(from, to, 1);
                    }
                })
            })
            .collect();
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(accounts.total(), 3_000);
    }

    #[test]
    fn transfer_errors() {
        let a = Accounts::new(&[10, 0]);
        assert_eq!(a.transfer(0, 0, 1), Err(TransferError::SameAccount));
        assert_eq!(a.transfer(0, 5, 1), Err(TransferError::NoSuchAccount(5)));
        assert_eq!(
            a.transfer(1, 0, 1),
            Err(TransferError::Insufficient {
                balance: 0,
                amount: 1
            })
        );
        assert_eq!(a.transfer(0, 1, 10), Ok(()));
        assert_eq!(a.snapshot(), vec![0, 10]);
    }

    #[test]
    fn hit_counter_counts_every_hit() {
        let counter = HitCounter::new();
        thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    for _ in 0..10_000 {
                        counter.hit();
                    }
                });
            }
        });
        assert_eq!(counter.get(), 40_000);
    }

    #[test]
    fn job_queue_delivers_each_job_once() {
        let queue = JobQueue::new();
        let done = Mutex::new(Vec::new());
        thread::scope(|s| {
            for _ in 0..3 {
                s.spawn(|| {
                    while let Some(n) = queue.pop() {
                        done.lock().unwrap().push(n * 10);
                    }
                });
            }
            for n in 1..=100 {
                queue.push(n);
            }
            queue.close();
        });
        let mut done = done.into_inner().unwrap();
        done.sort();
        assert_eq!(done, (1..=100).map(|n| n * 10).collect::<Vec<_>>());
    }

    #[test]
    fn parallel_sum_matches_sequential() {
        let xs: Vec<i64> = (1..=10_001).collect();
        let expected: i64 = xs.iter().sum();
        for threads in [0, 1, 3, 8, 20_000] {
            assert_eq!(parallel_sum(&xs, threads), expected, "threads = {threads}");
        }
        assert_eq!(parallel_sum(&[], 4), 0);
    }

    #[test]
    fn map_reduce_keeps_chunk_order() {
        let words = ["a", "b", "c", "d", "e"];
        let joined = parallel_map_reduce(
            &words,
            2,
            |chunk| chunk.concat(),
            |a, b| a + &b,
            String::new(),
        );
        assert_eq!(joined, "abcde");
    }

    fn sample_entries() -> Vec<Entry> {
        vec![
            Entry::new("現金", 1_000),
            Entry::new("売上", -1_000),
            Entry::new("仕入", 300),
            Entry::new("現金", -300),
            Entry::new("現金", 500),
            Entry::new("売上", -500),
        ]
    }

    #[test]
    fn trial_balance_parallel_matches_sequential() {
        let entries: Vec<Entry> = std::iter::repeat_n(sample_entries(), 100)
            .flatten()
            .collect();
        let expected = trial_balance(&entries);
        assert_eq!(expected["現金"], 120_000);
        assert_eq!(expected.values().sum::<i64>(), 0); // 貸借一致
        for threads in [1, 2, 7] {
            assert_eq!(trial_balance_parallel(&entries, threads), expected);
        }
    }

    #[test]
    fn import_pipeline_collects_entries_and_errors() {
        let lines = ["現金,1000", "売上,-1000", "壊れた行", "現金,abc"]
            .map(String::from)
            .to_vec();
        let report = import_pipeline(lines, 1);
        assert_eq!(report.balances["現金"], 1_000);
        assert_eq!(report.balances["売上"], -1_000);
        assert_eq!(report.errors.len(), 2);
        assert!(report.errors[0].contains("カンマがない"));
        assert!(report.errors[1].contains("金額が読めない"));
    }
}
