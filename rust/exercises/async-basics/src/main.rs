//! `notes/rust-async.md` のサンプルを実際に動かすための crate（使う側）。
//!
//! 実行: `cargo run -p async-basics`
//! テスト: `cargo test -p async-basics`（テストは src/lib.rs にある）
//!
//! 外部 crate として tokio を使う（このリポジトリで初めての外部依存）。
//! 経過時間は 50ms 単位に丸めて表示している。タスクの完了順が毎回変わりうる箇所は、そう注記してある。
//!
//! `// error[...]` と書いてある行はコンパイルエラーになる例。
//! コメントを外して `cargo build -p async-basics` すると、そのエラーが出ることを確かめられる。

use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinSet;
use tokio::time::sleep;

use async_basics::{CountDown, Entry, LedgerHandle, Source, import_all};

/// 経過時間を 50ms 単位に丸めて表示する
fn approx(start: Instant) -> String {
    let ms = start.elapsed().as_millis();
    format!("約 {}ms", (ms + 25) / 50 * 50)
}

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

#[tokio::main]
async fn main() {
    println!("== 0. 前提: スレッドと async ==");
    c0_many_tasks().await;

    println!("\n== 1. Future と async fn ==");
    c1_lazy().await;
    c1_async_block().await;
    c1_desugar().await;
    c1_countdown().await;

    println!("\n== 2. ランタイム ==");
    c2_runtimes();

    println!("\n== 3. 並行実行: join! / try_join! / select! / spawn / JoinSet ==");
    c3_sequential_vs_join().await;
    c3_try_join().await;
    c3_select().await;
    c3_spawn_is_eager().await;
    c3_spawn_panic().await;
    c3_joinset().await;

    println!("\n== 4. Send と 'static ==");
    c4_static().await;
    c4_rc_scoped().await;
    c4_local_set().await;

    println!("\n== 5. 共有状態とチャネル ==");
    c5_std_mutex().await;
    c5_tokio_mutex().await;
    c5_mpsc().await;
    c5_oneshot().await;

    println!("\n== 6. ブロッキング処理 ==");
    c6_blocking_stalls_runtime();
    c6_spawn_blocking().await;

    println!("\n== 7. タイムアウトとキャンセル ==");
    c7_timeout().await;
    c7_drop_cancels().await;
    c7_abort().await;

    println!("\n== 8. Pin ==");
    c8_boxed_futures().await;
    c8_pin_macro().await;

    println!("\n== 10. ステージ2 のスケッチ ==");
    c10_import().await;
    c10_ledger().await;
}

// ---------------------------------------------------------------------------
// 0. 前提
// ---------------------------------------------------------------------------

/// 1 万個のタスクがそれぞれ 100ms 待つ。全部で約 100ms で終わる。
/// 1 万本の OS スレッドを作ると、スタック（既定 2MiB）とスレッド作成のコストが 1 万倍かかる
async fn c0_many_tasks() {
    let start = Instant::now();
    let mut set = JoinSet::new();
    for i in 0..10_000u64 {
        set.spawn(async move {
            sleep(ms(100)).await;
            i
        });
    }
    let mut sum = 0;
    while let Some(r) = set.join_next().await {
        sum += r.unwrap();
    }
    println!("1 万タスク完了: 合計 {sum}, {}", approx(start));
}

// ---------------------------------------------------------------------------
// 1. Future と async fn
// ---------------------------------------------------------------------------

async fn greet(name: &str) -> String {
    println!("  greet の中身が動いた");
    format!("こんにちは、{name}")
}

/// async fn は呼んでも中身が動かない。`.await`（または spawn）して初めて動く。
/// JS の `async function` は呼んだ瞬間に最初の `await` まで動くので、ここが違う
async fn c1_lazy() {
    let fut = greet("Rust"); // future を作っただけ
    println!("  greet を呼んだ（まだ何も出ていない）");
    let s = fut.await;
    println!("  結果: {s}");

    // `.await` を忘れると、何も起きずに future が捨てられる。コンパイラが警告してくれる:
    // greet("忘れた"); // warning: unused implementer of `Future` that must be used
}

/// async ブロックはその場で future を作る式。`move` で変数の所有権を取り込める
async fn c1_async_block() {
    let base = 100;
    let fut = async move { base + 1 };
    println!("async ブロック: {}", fut.await);
}

/// `async fn f(..) -> T` は `fn f(..) -> impl Future<Output = T>` の糖衣構文。
/// 展開した形をわざと書いているので、clippy の「async fn で書ける」という指摘を黙らせている
#[allow(clippy::manual_async_fn)]
fn add_later(a: i32, b: i32) -> impl Future<Output = i32> {
    async move { a + b }
}

async fn c1_desugar() {
    println!("impl Future を返す普通の fn: {}", add_later(2, 3).await);
}

/// 手で実装した Future（lib.rs）。Pending を 3 回返すので、poll は 4 回呼ばれる
async fn c1_countdown() {
    let polls = CountDown::new(3).await;
    println!("CountDown(3) は {polls} 回 poll された");
}

// ---------------------------------------------------------------------------
// 2. ランタイム
// ---------------------------------------------------------------------------

/// ランタイムを手で作る。`#[tokio::main]` はこれを自動で書いてくれるマクロ。
///
/// ここは `main` の tokio ランタイムの中なので、**別の OS スレッドを立ててから**新しいランタイムを作る
/// （ランタイムの中で `block_on` すると panic する: "Cannot start a runtime from within a runtime"）
fn c2_runtimes() {
    thread::spawn(|| {
        for (label, rt) in [
            (
                "current_thread",
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap(),
            ),
            (
                "multi_thread(4)",
                tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(4)
                    .enable_all()
                    .build()
                    .unwrap(),
            ),
        ] {
            let threads = rt.block_on(async {
                let mut set = JoinSet::new();
                for _ in 0..20 {
                    set.spawn(async {
                        sleep(ms(10)).await;
                        thread::current().id()
                    });
                }
                let mut ids = BTreeSet::new();
                while let Some(id) = set.join_next().await {
                    ids.insert(format!("{:?}", id.unwrap()));
                }
                ids.len()
            });
            println!("{label}: 20 タスクが {threads} 本のスレッドで動いた");
        }
    })
    .join()
    .unwrap();
    println!("（multi_thread の本数は実行ごとに変わる）");
}

// ---------------------------------------------------------------------------
// 3. 並行実行
// ---------------------------------------------------------------------------

async fn work(name: &str, wait: u64) -> String {
    sleep(ms(wait)).await;
    format!("{name}({wait}ms)")
}

async fn c3_sequential_vs_join() {
    let start = Instant::now();
    let a = work("A", 200).await; // A が終わってから
    let b = work("B", 300).await; // B を始める
    println!("順に .await : {a} {b} → {}", approx(start));

    let start = Instant::now();
    let (a, b) = tokio::join!(work("A", 200), work("B", 300)); // 同時に進める
    println!("join!       : {a} {b} → {}", approx(start));
}

async fn may_fail(name: &str, wait: u64, ok: bool) -> Result<String, String> {
    sleep(ms(wait)).await;
    if ok {
        Ok(name.to_string())
    } else {
        Err(format!("{name} が失敗"))
    }
}

/// try_join! は 1 つでも Err になった時点で、残りを待たずに Err を返す
async fn c3_try_join() {
    let start = Instant::now();
    let r = tokio::try_join!(may_fail("A", 300, true), may_fail("B", 100, false));
    println!("try_join!   : {r:?} → {}", approx(start));
}

/// select! は最初に終わった枝だけを使い、残りの future は drop する（= キャンセル）
async fn c3_select() {
    let start = Instant::now();
    let winner = tokio::select! {
        a = work("A", 300) => a,
        b = work("B", 100) => b,
    };
    println!("select!     : 勝ったのは {winner} → {}", approx(start));
}

/// spawn したタスクは、JoinHandle を `.await` しなくても**すぐ動き始める**（future と違う）
async fn c3_spawn_is_eager() {
    static DONE: AtomicBool = AtomicBool::new(false);
    let handle = tokio::spawn(async {
        DONE.store(true, Ordering::SeqCst);
        42
    });
    sleep(ms(50)).await; // ほかのことをしている間に…
    println!(
        "spawn: await 前に動いていたか = {}",
        DONE.load(Ordering::SeqCst)
    );
    println!("spawn: 結果 = {}", handle.await.unwrap());
}

/// タスクの中の panic は、そのタスクの JoinHandle に `Err(JoinError)` として届く。
/// ランタイムや他のタスクは止まらない（スレッドの `join` と同じ考え方）
async fn c3_spawn_panic() {
    let handle = tokio::spawn(async {
        if true {
            panic!("タスクの中で panic");
        }
        1
    });
    let err = handle.await.unwrap_err();
    println!("spawn: panic した? {}", err.is_panic());
}

/// JoinSet: 終わった順に結果を受け取る
async fn c3_joinset() {
    let mut set = JoinSet::new();
    for (name, wait) in [("遅い", 300), ("速い", 100), ("普通", 200)] {
        set.spawn(work(name, wait));
    }
    let mut order = Vec::new();
    while let Some(r) = set.join_next().await {
        order.push(r.unwrap());
    }
    println!("JoinSet の完了順: {order:?}");
}

// ---------------------------------------------------------------------------
// 4. Send と 'static
// ---------------------------------------------------------------------------

/// `tokio::spawn` に渡す future は `'static`（借用を持たない）でなければならない
async fn c4_static() {
    let v = String::from("仕訳帳");

    // error[E0373]: async block may outlive the current function, but it borrows `v`
    //（下の `move` で v を渡している行も E0505: cannot move out of `v` because it is borrowed になる）
    // tokio::spawn(async { println!("{v}") });

    // 直し方 1: move で所有権ごと渡す
    let h = tokio::spawn(async move { v.chars().count() });
    println!("move で渡したタスクの結果: {}", h.await.unwrap());

    // 直し方 2: 共有したいなら Arc
    let shared = Arc::new(vec![10, 20]);
    let s2 = Arc::clone(&shared);
    let h = tokio::spawn(async move { s2.len() });
    println!(
        "Arc で共有: 長さ {} / 元の Vec も使える {:?}",
        h.await.unwrap(),
        shared
    );
}

/// multi_thread のランタイムでは、タスクは `.await` のたびに別のスレッドへ移りうる。
/// だから `.await` をまたいで `!Send` な値（`Rc` など）を持っていると spawn できない
async fn c4_rc_scoped() {
    // error: future cannot be sent between threads safely
    //        note: future is not `Send` as this value is used across an await
    //        （has type `Rc<i32>` which is not `Send`）
    // tokio::spawn(async {
    //     let rc = Rc::new(1);
    //     sleep(ms(10)).await;
    //     println!("{rc}");
    // });

    // 直し方: `.await` の前に Rc を drop する（ブロックで寿命を区切る）
    let h = tokio::spawn(async {
        let n = {
            let rc = Rc::new(1);
            *rc + 1
        }; // ← ここで rc は消える
        sleep(ms(10)).await; // `.await` の時点で Rc を持っていないので Send
        n
    });
    println!(
        "Rc を .await 前に捨てれば spawn できる: {}",
        h.await.unwrap()
    );
}

/// どうしても `!Send` な値を `.await` をまたいで使いたいなら、
/// 同じスレッドから動かない `LocalSet` + `spawn_local` を使う
async fn c4_local_set() {
    let local = tokio::task::LocalSet::new();
    let n = local
        .run_until(async {
            let rc = Rc::new(5);
            let rc2 = Rc::clone(&rc);
            tokio::task::spawn_local(async move {
                sleep(ms(10)).await;
                *rc2 * 2
            })
            .await
            .unwrap()
        })
        .await;
    println!("LocalSet + spawn_local で Rc を使う: {n}");
}

// ---------------------------------------------------------------------------
// 5. 共有状態とチャネル
// ---------------------------------------------------------------------------

/// ロックを `.await` をまたいで持たないなら、std の Mutex で十分（しかも速い）
async fn c5_std_mutex() {
    let total = Arc::new(Mutex::new(0i64));
    let mut set = JoinSet::new();
    for i in 1..=100 {
        let total = Arc::clone(&total);
        set.spawn(async move {
            sleep(ms(1)).await;
            *total.lock().unwrap() += i; // ロックはこの文の終わりで解放される
        });
    }
    while set.join_next().await.is_some() {}
    println!("std::sync::Mutex で合計: {}", total.lock().unwrap());

    // error: future cannot be sent between threads safely
    //        note: future is not `Send` as this value is used across an await
    //        （has type `std::sync::MutexGuard<'_, i64>` which is not `Send`）
    // let t = Arc::clone(&total);
    // tokio::spawn(async move {
    //     let mut g = t.lock().unwrap();
    //     sleep(ms(1)).await; // ← ガードを持ったまま .await
    //     *g += 1;
    // });
}

/// ロックを持ったまま `.await` したいときは `tokio::sync::Mutex`。
/// `lock()` 自体も `.await` で待つ（スレッドを止めずに、ほかのタスクへ譲る）
async fn c5_tokio_mutex() {
    let log = Arc::new(tokio::sync::Mutex::new(Vec::<String>::new()));
    let mut set = JoinSet::new();
    for i in 0..3 {
        let log = Arc::clone(&log);
        set.spawn(async move {
            let mut g = log.lock().await;
            sleep(ms(10)).await; // ガードを持ったまま .await してよい
            g.push(format!("task{i}"));
        });
    }
    while set.join_next().await.is_some() {}
    let mut v = log.lock().await.clone();
    v.sort();
    println!("tokio::sync::Mutex: {v:?}");
}

/// mpsc: 複数の送り手 → 1 つの受け手。送り手が全部 drop されると recv が None を返す
async fn c5_mpsc() {
    let (tx, mut rx) = mpsc::channel::<String>(8); // 容量 8: 満杯なら send().await が待つ（背圧）
    for id in 0..3 {
        let tx = tx.clone();
        tokio::spawn(async move {
            for n in 0..2 {
                sleep(ms(10)).await;
                tx.send(format!("p{id}-{n}")).await.unwrap();
            }
        });
    }
    drop(tx); // 手元の送り手を捨てないと、recv が永遠に終わらない

    let mut got = Vec::new();
    while let Some(msg) = rx.recv().await {
        got.push(msg);
    }
    got.sort();
    println!("mpsc で受け取った（並べ替え済み）: {got:?}");
}

/// oneshot: 1 回だけ値を送る。「依頼に返事を付ける」ときに使う
async fn c5_oneshot() {
    let (tx, rx) = oneshot::channel::<i64>();
    tokio::spawn(async move {
        sleep(ms(20)).await;
        let _ = tx.send(1000);
    });
    println!("oneshot の返事: {}", rx.await.unwrap());
}

// ---------------------------------------------------------------------------
// 6. ブロッキング処理
// ---------------------------------------------------------------------------

/// current_thread ランタイムで、あるタスクが `std::thread::sleep` すると、
/// スレッドごと止まるので**ほかのタスクも進めない**
fn c6_blocking_stalls_runtime() {
    thread::spawn(|| {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        rt.block_on(async {
            for blocking in [true, false] {
                let start = Instant::now();
                let quick = tokio::spawn(async move {
                    sleep(ms(100)).await;
                    approx(start)
                });
                let slow = tokio::spawn(async move {
                    if blocking {
                        thread::sleep(ms(300)); // NG: スレッドを止める
                    } else {
                        sleep(ms(300)).await; // OK: タスクだけが待つ
                    }
                });
                let quick_done = quick.await.unwrap();
                slow.await.unwrap();
                let label = if blocking {
                    "thread::sleep"
                } else {
                    "tokio::time::sleep"
                };
                println!("{label:<18}: 100ms で終わるはずのタスクが {quick_done} で終了");
            }
        });
    })
    .join()
    .unwrap();
}

/// 重い計算や同期 I/O は spawn_blocking で専用のスレッドプールへ逃がす
async fn c6_spawn_blocking() {
    let start = Instant::now();
    let heavy = tokio::task::spawn_blocking(|| {
        thread::sleep(ms(200)); // 重い処理の代わり
        (1..=1_000_000u64).sum::<u64>()
    });
    let ticker = async {
        let mut ticks = 0;
        for _ in 0..4 {
            sleep(ms(50)).await;
            ticks += 1;
        }
        ticks
    };
    let (sum, ticks) = tokio::join!(heavy, ticker);
    println!(
        "spawn_blocking: 合計 {} / その間に tick {ticks} 回 → {}",
        sum.unwrap(),
        approx(start)
    );
}

// ---------------------------------------------------------------------------
// 7. タイムアウトとキャンセル
// ---------------------------------------------------------------------------

async fn c7_timeout() {
    let r = tokio::time::timeout(ms(100), work("遅い", 1000)).await;
    println!("timeout(100ms, 1000ms の処理): {r:?}");
    let r = tokio::time::timeout(ms(100), work("速い", 10)).await;
    println!("timeout(100ms, 10ms の処理)  : {r:?}");
}

/// drop されたときに知らせる型
struct Noisy(&'static str);
impl Drop for Noisy {
    fn drop(&mut self) {
        println!("  drop: {}", self.0);
    }
}

/// Rust の future は「drop = キャンセル」。途中の `.await` で止まったまま捨てられ、
/// それ以降の行は実行されない。持っていた値は普通に drop される
async fn c7_drop_cancels() {
    let fut = async {
        let _guard = Noisy("future の中の値（キャンセルで片付けられた）");
        println!("  処理開始");
        sleep(ms(1000)).await;
        println!("  ここには来ない");
    };
    let r = tokio::time::timeout(ms(100), fut).await;
    println!("drop によるキャンセル: is_err = {}", r.is_err());
}

/// spawn したタスクは JoinHandle を drop しても止まらない（切り離されるだけ）。
/// 止めたいときは `abort()` する
async fn c7_abort() {
    let h = tokio::spawn(async {
        let _guard = Noisy("abort されたタスクの中の値");
        sleep(ms(1000)).await;
    });
    sleep(ms(10)).await;
    h.abort();
    let err = h.await.unwrap_err();
    println!("abort: is_cancelled = {}", err.is_cancelled());
}

// ---------------------------------------------------------------------------
// 8. Pin
// ---------------------------------------------------------------------------

/// 型の違う future を 1 つの Vec に入れるには `Pin<Box<dyn Future>>` にする。
/// async ブロックはそれぞれ別の（名前のない）型なので、そのままでは Vec に入らない
async fn c8_boxed_futures() {
    let futs: Vec<Pin<Box<dyn Future<Output = u64> + Send>>> = vec![
        Box::pin(async { 1 }),
        Box::pin(async {
            sleep(ms(10)).await;
            2
        }),
        Box::pin(async { u64::from(CountDown::new(2).await) }),
    ];
    let mut out = Vec::new();
    for f in futs {
        out.push(f.await);
    }
    println!("Pin<Box<dyn Future>> の Vec: {out:?}");
}

/// 同じ future を `select!` のループで何度も poll するには、`&mut fut` で渡す。
/// そのためには future が pin されている必要がある（`tokio::pin!` でスタック上に固定する）
async fn c8_pin_macro() {
    let deadline = sleep(ms(200));
    tokio::pin!(deadline);
    // `tokio::pin!` を外すと:
    // error[E0277]: `PhantomPinned` cannot be unpinned

    let mut interval = tokio::time::interval(ms(50));
    let mut ticks = 0;
    loop {
        tokio::select! {
            _ = &mut deadline => break,
            _ = interval.tick() => ticks += 1,
        }
    }
    println!("200ms の締め切りまでに tick {ticks} 回（最初の tick は即座に来る）");
}

// ---------------------------------------------------------------------------
// 10. ステージ2 のスケッチ
// ---------------------------------------------------------------------------

async fn c10_import() {
    let sources = vec![
        Source::new("銀行API", 300, &["普通預金,50000", "売掛金,-50000"]),
        Source::new("カード明細", 200, &["消耗品費,3000", "未払金,-3000"]),
        Source::new("レジ", 100, &["現金,8000", "売上,-8000"]),
        Source::new("壊れたCSV", 50, &["現金,abc"]),
        Source::new("止まったAPI", 10_000, &["現金,1"]),
    ];
    let start = Instant::now();
    let report = import_all(sources, ms(500)).await;
    println!("取り込み完了 → {}", approx(start));
    println!("  取り込めた: {:?}", report.imported);
    for e in &report.errors {
        println!("  失敗: {e}");
    }
    for (account, amount) in &report.balances {
        println!("  {account}: {amount}");
    }
    let total: i64 = report.balances.values().sum();
    println!("  貸借合計: {total}");
}

async fn c10_ledger() {
    let ledger = LedgerHandle::spawn();
    let mut set = JoinSet::new();
    for i in 1..=5 {
        let ledger = ledger.clone();
        set.spawn(async move {
            ledger
                .post(vec![
                    Entry::new("現金", i * 100),
                    Entry::new("売上", -i * 100),
                ])
                .await
        });
    }
    while let Some(r) = set.join_next().await {
        r.unwrap().unwrap();
    }
    let bad = ledger
        .post(vec![Entry::new("現金", 100), Entry::new("売上", -90)])
        .await;
    println!("台帳アクター: 不一致の仕訳 → {bad:?}");
    println!("台帳アクター: 試算表 → {:?}", ledger.balances().await);
}
