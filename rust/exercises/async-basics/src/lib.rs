//! ライブラリ側（`notes/rust-async.md`）。
//!
//! async の部品のうち、**テストで結果を確かめられるもの**をまとめてある。
//! `main.rs` からは `async_basics::...` として使う（crate 名の `-` は `_` になる）。
//!
//! | 章 | このファイルの中身 |
//! |---|---|
//! | 1 | `CountDown`（`Future` を手で実装する。`poll` が何回呼ばれたかを返す） |
//! | 10 | `Entry` / `trial_balance`（`exercises/concurrency` と同じ形） |
//! | 10 | `Source` / `fetch` / `import_all`（複数ソースを `JoinSet` で並行に読み、タイムアウトを付ける） |
//! | 10 | `LedgerHandle`（`mpsc` + `oneshot` で台帳を 1 つのタスクに持たせる「アクター」） |

use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinSet;

// ---------------------------------------------------------------------------
// 1. Future を手で実装する
// ---------------------------------------------------------------------------

/// `remaining` 回だけ `Pending` を返し、その後 `Ready(poll された回数)` を返す future。
///
/// `Pending` を返すときは**必ず waker を起こす**（`wake_by_ref`）。
/// 起こさないと、ランタイムは「もう一度 poll すべき」と知る手段がなく、永遠に止まる
#[derive(Debug)]
pub struct CountDown {
    remaining: u32,
    polls: u32,
}

impl CountDown {
    pub fn new(remaining: u32) -> Self {
        CountDown {
            remaining,
            polls: 0,
        }
    }
}

impl Future for CountDown {
    type Output = u32;

    // `CountDown` は自己参照を持たないので `Unpin`。だから `&mut *self` のように普通に触れる
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
        self.polls += 1;
        if self.remaining == 0 {
            Poll::Ready(self.polls)
        } else {
            self.remaining -= 1;
            cx.waker().wake_by_ref(); // 「すぐまた poll して」とランタイムに伝える
            Poll::Pending
        }
    }
}

// ---------------------------------------------------------------------------
// 10. ステージ2 のスケッチ — 仕訳と試算表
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

/// 試算表。勘定科目ごとに合計する
pub fn trial_balance(entries: &[Entry]) -> BTreeMap<String, i64> {
    let mut out = BTreeMap::new();
    for e in entries {
        *out.entry(e.account.clone()).or_insert(0) += e.amount;
    }
    out
}

// ---------------------------------------------------------------------------
// 10. 複数ソースからの非同期インポート
// ---------------------------------------------------------------------------

/// 仕訳の取り込み元（本物なら HTTP API やファイル）。
/// ここでは `delay` だけ待ってから `lines` を返すことで、遅い I/O を模擬する
#[derive(Debug, Clone)]
pub struct Source {
    pub name: String,
    pub delay: Duration,
    pub lines: Vec<String>,
}

impl Source {
    pub fn new(name: &str, delay_ms: u64, lines: &[&str]) -> Self {
        Source {
            name: name.to_string(),
            delay: Duration::from_millis(delay_ms),
            lines: lines.iter().map(|s| s.to_string()).collect(),
        }
    }
}

/// 1 つのソースを読む。1 行でも読めなければ、そのソース全体をエラーにする
pub async fn fetch(src: &Source) -> Result<Vec<Entry>, String> {
    tokio::time::sleep(src.delay).await; // ← ここでほかのタスクに順番を譲る
    src.lines.iter().map(|l| Entry::parse(l)).collect()
}

/// 取り込みの結果
#[derive(Debug, PartialEq, Eq)]
pub struct ImportReport {
    pub balances: BTreeMap<String, i64>,
    /// 取り込めたソース名（名前順）
    pub imported: Vec<String>,
    /// 取り込めなかったソースとその理由（名前順）
    pub errors: Vec<String>,
}

/// 全ソースを**並行に**読み、ソースごとに `limit` のタイムアウトを付ける。
///
/// - `JoinSet` に入れたタスクは、終わった順に `join_next` で取り出せる
/// - `tokio::spawn` するには future が `'static` でなければならないので、`Source` は所有権ごと渡す
/// - 1 つのソースが失敗・タイムアウトしても、ほかのソースは取り込む
pub async fn import_all(sources: Vec<Source>, limit: Duration) -> ImportReport {
    let mut set = JoinSet::new();
    for src in sources {
        set.spawn(async move {
            let result = match tokio::time::timeout(limit, fetch(&src)).await {
                Ok(r) => r,
                Err(_elapsed) => Err(format!("{limit:?} 以内に終わらなかった")),
            };
            (src.name, result)
        });
    }

    let mut entries = Vec::new();
    let mut imported = Vec::new();
    let mut errors = Vec::new();
    // 終わった順に出てくる。順番に依存しないように、最後に並べ替える
    while let Some(joined) = set.join_next().await {
        // `Err` になるのはタスクが panic したかキャンセルされたとき
        let (name, result) = joined.expect("取り込みタスクが panic した");
        match result {
            Ok(mut es) => {
                entries.append(&mut es);
                imported.push(name);
            }
            Err(e) => errors.push(format!("{name}: {e}")),
        }
    }
    imported.sort();
    errors.sort();

    ImportReport {
        balances: trial_balance(&entries),
        imported,
        errors,
    }
}

// ---------------------------------------------------------------------------
// 10. 台帳アクター — 状態を 1 つのタスクに閉じ込める
// ---------------------------------------------------------------------------

/// 台帳タスクへの依頼。返事は依頼ごとに付けた `oneshot` で返す
enum Command {
    Post {
        entries: Vec<Entry>,
        reply: oneshot::Sender<Result<(), String>>,
    },
    Balances {
        reply: oneshot::Sender<BTreeMap<String, i64>>,
    },
}

/// 台帳タスクへの窓口。`Clone` して複数のタスクから使える。
///
/// 台帳の中身（`Vec<Entry>`）は台帳タスクだけが持つので、`Mutex` が要らない。
/// 依頼はチャネルに並び、**1 件ずつ順番に**処理される
#[derive(Clone)]
pub struct LedgerHandle {
    tx: mpsc::Sender<Command>,
}

impl LedgerHandle {
    /// 台帳タスクを起動して、その窓口を返す。tokio のランタイムの中で呼ぶこと
    pub fn spawn() -> Self {
        let (tx, mut rx) = mpsc::channel::<Command>(32);
        tokio::spawn(async move {
            let mut journal: Vec<Entry> = Vec::new();
            // 窓口（`Sender`）が全部 drop されると `recv` が `None` を返し、タスクが終わる
            while let Some(cmd) = rx.recv().await {
                match cmd {
                    Command::Post { entries, reply } => {
                        let sum: i64 = entries.iter().map(|e| e.amount).sum();
                        let result = if sum == 0 {
                            journal.extend(entries);
                            Ok(())
                        } else {
                            Err(format!("貸借が一致しない（差額 {sum}）"))
                        };
                        // 依頼した側がもう待っていなければ送信は失敗するが、気にしなくてよい
                        let _ = reply.send(result);
                    }
                    Command::Balances { reply } => {
                        let _ = reply.send(trial_balance(&journal));
                    }
                }
            }
        });
        LedgerHandle { tx }
    }

    /// 1 件の仕訳（複数行）を記帳する。借方と貸方の合計が一致しなければ拒否する
    pub async fn post(&self, entries: Vec<Entry>) -> Result<(), String> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(Command::Post { entries, reply })
            .await
            .map_err(|_| "台帳タスクが止まっている".to_string())?;
        rx.await.map_err(|_| "返事が来なかった".to_string())?
    }

    /// 現時点の試算表
    pub async fn balances(&self) -> BTreeMap<String, i64> {
        let (reply, rx) = oneshot::channel();
        self.tx
            .send(Command::Balances { reply })
            .await
            .expect("台帳タスクが止まっている");
        rx.await.expect("返事が来なかった")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::time::Instant;

    #[test]
    fn entry_parse() {
        assert_eq!(Entry::parse("現金, 1000"), Ok(Entry::new("現金", 1000)));
        assert!(Entry::parse("現金 1000").is_err());
        assert!(Entry::parse("現金,abc").is_err());
    }

    #[tokio::test]
    async fn countdown_is_polled_remaining_plus_one_times() {
        assert_eq!(CountDown::new(0).await, 1);
        assert_eq!(CountDown::new(3).await, 4);
    }

    #[tokio::test]
    async fn async_fn_is_lazy() {
        use std::sync::atomic::{AtomicBool, Ordering};
        static RAN: AtomicBool = AtomicBool::new(false);
        async fn mark() {
            RAN.store(true, Ordering::SeqCst);
        }

        let fut = mark(); // 呼んだだけでは中身は動かない
        assert!(!RAN.load(Ordering::SeqCst));
        fut.await;
        assert!(RAN.load(Ordering::SeqCst));
    }

    // `start_paused = true`: tokio の時計を止めた状態で始める。
    // 全タスクが待ちに入ると、時計が次のタイマーまで一気に進むので、テストが一瞬で終わり、時間も正確に測れる
    #[tokio::test(start_paused = true)]
    async fn import_all_runs_sources_concurrently() {
        let sources = vec![
            Source::new("A", 300, &["現金,1000", "売上,-1000"]),
            Source::new("B", 200, &["仕入,400", "現金,-400"]),
            Source::new("C", 100, &["現金,50", "雑収入,-50"]),
        ];
        let start = Instant::now();
        let report = import_all(sources, Duration::from_secs(1)).await;

        // 逐次なら 600ms、並行なら一番遅い 300ms で終わる
        assert_eq!(start.elapsed(), Duration::from_millis(300));
        assert_eq!(report.imported, ["A", "B", "C"]);
        assert!(report.errors.is_empty());
        assert_eq!(report.balances["現金"], 650);
        assert_eq!(report.balances.values().sum::<i64>(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn import_all_reports_timeout_and_parse_error() {
        let sources = vec![
            Source::new("遅い", 5_000, &["現金,1"]),
            Source::new("壊れた", 10, &["現金,abc"]),
            Source::new("正常", 10, &["現金,100", "売上,-100"]),
        ];
        let start = Instant::now();
        let report = import_all(sources, Duration::from_millis(200)).await;

        // 遅いソースはタイムアウトで打ち切られるので、5 秒は待たない
        assert_eq!(start.elapsed(), Duration::from_millis(200));
        assert_eq!(report.imported, ["正常"]);
        assert_eq!(report.errors.len(), 2);
        assert!(report.errors[0].starts_with("壊れた: 金額が読めない"));
        assert!(report.errors[1].starts_with("遅い: 200ms 以内に"));
    }

    #[tokio::test]
    async fn ledger_rejects_unbalanced_entry() {
        let ledger = LedgerHandle::spawn();
        let bad = vec![Entry::new("現金", 1000), Entry::new("売上", -900)];
        assert_eq!(
            ledger.post(bad).await,
            Err("貸借が一致しない（差額 100）".to_string())
        );
        assert!(ledger.balances().await.is_empty());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn ledger_accepts_concurrent_posts() {
        let ledger = LedgerHandle::spawn();
        let mut set = JoinSet::new();
        for _ in 0..100 {
            let ledger = ledger.clone(); // 窓口を複製して各タスクに渡す
            set.spawn(async move {
                ledger
                    .post(vec![Entry::new("現金", 10), Entry::new("売上", -10)])
                    .await
            });
        }
        while let Some(r) = set.join_next().await {
            r.unwrap().unwrap();
        }

        let b = ledger.balances().await;
        assert_eq!(b["現金"], 1000);
        assert_eq!(b["売上"], -1000);
    }
}
