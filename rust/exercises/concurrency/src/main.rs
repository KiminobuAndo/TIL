//! `notes/rust-concurrency.md` のサンプルを実際に動かすための crate（使う側）。
//!
//! 実行: `cargo run -p concurrency`
//! テスト: `cargo test -p concurrency`（テストは src/lib.rs にある）
//!
//! スレッドの実行順は毎回変わる。出力の順番が揃って見える箇所は、並べ替えてから表示している。
//!
//! `// error[...]` と書いてある行はコンパイルエラーになる例。
//! コメントを外して `cargo build -p concurrency` すると、そのエラー番号が出ることを確かめられる。

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Barrier, LazyLock, Mutex, OnceLock, RwLock};
use std::thread;
use std::time::Duration;

use concurrency::{
    Accounts, Entry, HitCounter, JobQueue, import_pipeline, parallel_map_reduce, parallel_sum,
    trial_balance, trial_balance_parallel,
};

fn main() {
    println!("== 0. 前提 ==");
    c0_lost_update();

    println!("\n== 1. thread::spawn と JoinHandle ==");
    c1_spawn_join();
    c1_move();
    c1_panic();
    c1_builder();

    println!("\n== 2. thread::scope ==");
    c2_scope_borrow();
    c2_scope_split_mut();

    println!("\n== 3. Send と Sync ==");
    c3_send_sync();

    println!("\n== 4. 共有状態: Arc<Mutex<T>> / RwLock ==");
    c4_guard_scope();
    c4_poison();
    c4_rwlock();
    c4_lock_order();

    println!("\n== 5. メッセージパッシング: mpsc ==");
    c5_multi_producer();
    c5_sync_channel();
    c5_worker_results();

    println!("\n== 6. アトミック型と Ordering ==");
    c6_counter();
    c6_publish();
    c6_fetch_max();

    println!("\n== 7. Condvar / Barrier / OnceLock / LazyLock ==");
    c7_job_queue();
    c7_barrier();
    c7_once();

    println!("\n== 8. データ並列 ==");
    c8_parallel_sum();

    println!("\n== 10. ステージ2 のスケッチ ==");
    c10_trial_balance();
    c10_pipeline();
}

// ---------------------------------------------------------------------------
// 0. 前提
// ---------------------------------------------------------------------------

/// データ競合は無いが、競合状態（race condition）はある例。
/// load と store はそれぞれアトミックでも、「読んで +1 して書く」の間に他のスレッドが割り込む
fn c0_lost_update() {
    let racy = AtomicU64::new(0);
    let correct = AtomicU64::new(0);
    thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                for _ in 0..100_000 {
                    let v = racy.load(Ordering::Relaxed);
                    racy.store(v + 1, Ordering::Relaxed); // 間に割り込まれると、他のスレッドの +1 が消える
                    correct.fetch_add(1, Ordering::Relaxed); // 読み・足し・書きを 1 つの操作で行う
                }
            });
        }
    });
    let racy = racy.into_inner();
    println!(
        "load+store: {} (400000 より少ない: {})",
        racy,
        racy < 400_000
    );
    println!("fetch_add : {}", correct.into_inner());
}

// ---------------------------------------------------------------------------
// 1. thread::spawn と JoinHandle
// ---------------------------------------------------------------------------

fn c1_spawn_join() {
    // spawn は JoinHandle<T> を返す。T はクロージャの戻り値
    let handle: thread::JoinHandle<u64> = thread::spawn(|| (1..=10).sum());
    // join はスレッドの終了を待ち、戻り値を Result で返す
    let sum = handle.join().unwrap();
    println!("別スレッドで計算した合計: {sum}");

    // 複数のスレッドを立てて、立てた順に join する
    let handles: Vec<_> = (1..=3).map(|n| thread::spawn(move || n * n)).collect();
    let squares: Vec<u64> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    println!("二乗: {squares:?}");
}

fn c1_move() {
    let names = [String::from("現金"), String::from("売上")];

    // spawn のクロージャは 'static でなければならない。
    // names を借用したままでは、main が先に names を捨てるかもしれないので拒否される
    // error[E0373]: closure may outlive the current function, but it borrows `names`
    // let h = thread::spawn(|| names.len());

    // move で所有権ごと渡す
    let h = thread::spawn(move || names.len());
    println!("move で渡した names の長さ: {}", h.join().unwrap());

    // 渡したあとは使えない
    // error[E0382]: borrow of moved value: `names`
    // println!("{names:?}");

    // 両方で使いたいなら、渡す前に clone する（または Arc で共有する）
    let names = vec![String::from("現金")];
    let for_thread = names.clone();
    let h = thread::spawn(move || for_thread.len());
    println!(
        "clone を渡した: {} / 手元にも残る: {names:?}",
        h.join().unwrap()
    );

    // 参照を move しても、参照先が 'static でなければ通らない
    let local = vec![1, 2, 3];
    let r = &local;
    // error[E0597]: `local` does not live long enough
    // thread::spawn(move || r.len());
    let _ = r;

    // 'static な参照なら move で渡せる
    static ACCOUNTS: [&str; 2] = ["現金", "売上"];
    let r: &'static [&str] = &ACCOUNTS;
    let h = thread::spawn(move || r.len());
    println!("'static な参照: {}", h.join().unwrap());
}

fn c1_panic() {
    // スレッド内の panic はそのスレッドだけを止める。join すると Err で受け取れる
    let h = thread::spawn(|| {
        let v: Vec<i32> = Vec::new();
        v[0] // 範囲外アクセスで panic
    });
    match h.join() {
        Ok(v) => println!("値: {v}"),
        Err(payload) => {
            // payload は Box<dyn Any + Send>。panic のメッセージは &str か String
            let msg = payload
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| payload.downcast_ref::<&str>().copied())
                .unwrap_or("(不明)");
            println!("スレッドが panic した: {msg}");
        }
    }
}

fn c1_builder() {
    // 名前を付けると、panic のメッセージやデバッガに出る
    let h = thread::Builder::new()
        .name("集計係".into())
        .spawn(|| thread::current().name().map(String::from))
        .expect("スレッドを作れなかった");
    println!("スレッド名: {:?}", h.join().unwrap());
    println!(
        "使えるコア数（環境による）: {}",
        thread::available_parallelism().map_or(1, |n| n.get()) > 0
    );
}

// ---------------------------------------------------------------------------
// 2. thread::scope
// ---------------------------------------------------------------------------

fn c2_scope_borrow() {
    let entries = [1_000_i64, -1_000, 300, -300];
    let mut log = Vec::new();

    thread::scope(|s| {
        // スコープ内のスレッドは、スコープを抜ける前に必ず join される。
        // なので entries を借用のまま渡せる（move も Arc も要らない）
        s.spawn(|| {
            let debit: i64 = entries.iter().filter(|&&x| x > 0).sum();
            println!("借方合計: {debit}");
        });
        s.spawn(|| {
            let credit: i64 = entries.iter().filter(|&&x| x < 0).sum();
            println!("貸方合計: {credit}");
        });
        // &mut を 1 つのスレッドにだけ渡すのも OK
        s.spawn(|| log.push("集計した"));

        // 同じ値を 2 つのスレッドで可変借用するのは不可
        // error[E0499]: cannot borrow `log` as mutable more than once at a time
        // s.spawn(|| log.push("もう一度"));
    }); // ここで 3 つのスレッドすべてを待つ

    println!(
        "スコープの後で entries も log も使える: {} 件 / {log:?}",
        entries.len()
    );
}

fn c2_scope_split_mut() {
    // 1 つの Vec を split_at_mut で重ならない 2 つの &mut に分ければ、別々のスレッドで書き換えられる
    let mut amounts = vec![100, 200, 300, 400];
    let (left, right) = amounts.split_at_mut(2);
    thread::scope(|s| {
        s.spawn(|| left.iter_mut().for_each(|x| *x *= 2));
        s.spawn(|| right.iter_mut().for_each(|x| *x *= 10));
    });
    println!("split_at_mut で分けて更新: {amounts:?}");

    // scope の戻り値も使える。spawn の JoinHandle を join すれば値が取れる
    let total = thread::scope(|s| {
        let a = s.spawn(|| amounts[..2].iter().sum::<i32>());
        let b = s.spawn(|| amounts[2..].iter().sum::<i32>());
        a.join().unwrap() + b.join().unwrap()
    });
    println!("scope の戻り値: {total}");
}

// ---------------------------------------------------------------------------
// 3. Send と Sync
// ---------------------------------------------------------------------------

fn assert_send<T: Send>() {}
fn assert_sync<T: Sync>() {}

fn c3_send_sync() {
    // コンパイルが通る = その trait を実装している
    assert_send::<Arc<Mutex<Vec<i64>>>>();
    assert_sync::<Arc<Mutex<Vec<i64>>>>();
    assert_send::<Cell<i32>>(); // Cell は送れる（Send）が……
    // error[E0277]: `Cell<i32>` cannot be shared between threads safely
    // assert_sync::<Cell<i32>>(); // ……共有はできない（Sync ではない）
    assert_sync::<std::sync::MutexGuard<'static, i32>>(); // ガードは共有できるが……
    // error[E0277]: `std::sync::MutexGuard<'static, i32>` cannot be sent between threads safely
    // assert_send::<std::sync::MutexGuard<'static, i32>>(); // ……別スレッドへは送れない

    // Rc は参照カウントをアトミックでない命令で増減するので、送れない
    let rc = Rc::new(5);
    // error[E0277]: `Rc<i32>` cannot be sent between threads safely
    // thread::spawn(move || println!("{rc}"));
    println!("Rc はこのスレッドの中だけ: {rc}");

    // Arc に変えれば送れる
    let arc = Arc::new(5);
    let h = thread::spawn({
        let arc = Arc::clone(&arc);
        move || *arc * 2
    });
    println!(
        "Arc なら送れる: {} (strong_count = {})",
        h.join().unwrap(),
        Arc::strong_count(&arc)
    );

    // Cell は Sync ではないので、scope でも &Cell を複数スレッドに渡せない
    let hits = Cell::new(0);
    // error[E0277]: `Cell<i32>` cannot be shared between threads safely
    // thread::scope(|s| { s.spawn(|| hits.set(hits.get() + 1)); });
    hits.set(hits.get() + 1);
    println!("Cell はシングルスレッドで: {}", hits.get());

    // Arc<RefCell<T>> も送れない。RefCell が Sync ではないので、Arc<RefCell<T>> は Send にならない
    // let shared = Arc::new(std::cell::RefCell::new(0));
    // error[E0277]: `RefCell<i32>` cannot be shared between threads safely
    // thread::spawn(move || *shared.borrow_mut() += 1);
}

// ---------------------------------------------------------------------------
// 4. 共有状態
// ---------------------------------------------------------------------------

fn c4_guard_scope() {
    let ledger = Arc::new(Mutex::new(Vec::<i64>::new()));

    let handles: Vec<_> = (1..=4)
        .map(|n| {
            let ledger = Arc::clone(&ledger);
            thread::spawn(move || {
                // lock() は MutexGuard を返す。ガードが生きている間だけロックされる
                ledger.lock().unwrap().push(n * 100);
                // ↑ 一時値のガードは、この文の終わりで drop される（= ここでロック解放）
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }

    // 名前を付けて束縛すると、スコープの終わりまでロックが続く
    {
        let mut guard = ledger.lock().unwrap();
        guard.sort();
        println!("並べ替えた記帳: {:?}", *guard);
    } // ここで解放

    // 早めに解放したいなら drop(guard)
    let guard = ledger.lock().unwrap();
    let len = guard.len();
    drop(guard);
    println!("件数（ガードを drop した後）: {len}");

    // ロックしたまま時間のかかる処理をしない。必要な分だけコピーして、すぐ解放する
    let snapshot: Vec<i64> = ledger.lock().unwrap().clone();
    let total: i64 = snapshot.iter().sum(); // ロック無しで計算
    println!("合計: {total}");
}

fn c4_poison() {
    let balance = Arc::new(Mutex::new(1_000_i64));

    let h = {
        let balance = Arc::clone(&balance);
        thread::spawn(move || {
            let mut b = balance.lock().unwrap();
            *b -= 300; // 半分だけ更新した状態で……
            panic!("途中で失敗"); // ……ロックを持ったまま panic
        })
    };
    let _ = h.join(); // panic のメッセージは stderr に出る

    println!("poisoned: {}", balance.is_poisoned());
    match balance.lock() {
        Ok(b) => println!("値: {}", *b),
        Err(poisoned) => {
            // 中身は取り出せる。ただし「途中まで更新された値」かもしれない
            let b = poisoned.into_inner();
            println!(
                "PoisonError から取り出した値: {}（更新途中かもしれない）",
                *b
            );
        }
    }
    // 中身を確かめて直したら、毒を消せる
    balance.clear_poison();
    println!("clear_poison 後: poisoned = {}", balance.is_poisoned());
}

fn c4_rwlock() {
    // 読む側は同時に何人でも、書く側は 1 人だけ
    let rates = RwLock::new(HashMap::from([("USD", 150), ("EUR", 160)]));

    thread::scope(|s| {
        for currency in ["USD", "EUR"] {
            let rates = &rates;
            s.spawn(move || {
                let r = rates.read().unwrap(); // 共有ロック
                let _ = r[currency];
            });
        }
    });
    rates.write().unwrap().insert("USD", 155); // 排他ロック
    let mut snapshot: Vec<_> = rates
        .read()
        .unwrap()
        .iter()
        .map(|(k, v)| (*k, *v))
        .collect();
    snapshot.sort();
    println!("RwLock 更新後: {snapshot:?}");
}

fn c4_lock_order() {
    // 0→1 と 1→0 の振替を同時に大量に流しても、ロックの順番が揃っているのでデッドロックしない
    let accounts = Accounts::new(&[10_000, 10_000]);
    thread::scope(|s| {
        s.spawn(|| {
            for _ in 0..10_000 {
                accounts.transfer(0, 1, 1).unwrap();
            }
        });
        s.spawn(|| {
            for _ in 0..10_000 {
                accounts.transfer(1, 0, 1).unwrap();
            }
        });
    });
    println!(
        "振替後の残高: {:?} 合計 {}",
        accounts.snapshot(),
        accounts.total()
    );
    println!("残高不足: {:?}", accounts.transfer(0, 1, 1_000_000));
}

// ---------------------------------------------------------------------------
// 5. メッセージパッシング
// ---------------------------------------------------------------------------

fn c5_multi_producer() {
    // mpsc = multiple producer, single consumer
    let (tx, rx) = mpsc::channel::<String>();

    for id in 1..=3 {
        let tx = tx.clone(); // 送信側は clone して増やせる
        thread::spawn(move || {
            tx.send(format!("worker {id} の報告")).unwrap();
        }); // 各スレッドの終わりで tx の clone が drop される
    }
    drop(tx); // 元の tx も捨てる。これを忘れると、下の for が永遠に終わらない

    // すべての Sender が drop されると、rx のイテレータが終わる
    let mut reports: Vec<String> = rx.iter().collect();
    reports.sort(); // 届く順番は実行ごとに変わる
    println!("{reports:?}");
}

fn c5_sync_channel() {
    // 容量 2 の有界チャネル。満杯だと send が待たされる
    let (tx, rx) = mpsc::sync_channel::<u32>(2);
    let producer = thread::spawn(move || {
        for n in 1..=5 {
            tx.send(n).unwrap(); // 受信側が遅いと、ここで待つ（背圧）
        }
    });
    thread::sleep(Duration::from_millis(50)); // 受信を遅らせる
    let received: Vec<u32> = rx.iter().collect(); // 1 つの Sender からなら送った順に届く
    producer.join().unwrap();
    println!("sync_channel(2): {received:?}");

    // try_recv は待たない。空なら Err(Empty)、Sender が全部消えていたら Err(Disconnected)
    let (tx, rx) = mpsc::channel::<u32>();
    println!("空の try_recv: {:?}", rx.try_recv());
    drop(tx);
    println!("切断後の try_recv: {:?}", rx.try_recv());
}

fn c5_worker_results() {
    // 結果を (番号, 値) で送り返し、受信側で順番を戻す
    let (tx, rx) = mpsc::channel();
    let inputs = ["10", "20", "x", "40"];
    thread::scope(|s| {
        for (i, input) in inputs.iter().enumerate() {
            let tx = tx.clone();
            s.spawn(move || {
                let r: Result<i64, _> = input.parse();
                tx.send((i, r.map_err(|e| e.to_string()))).unwrap();
            });
        }
    });
    drop(tx);
    let mut results: Vec<_> = rx.into_iter().collect();
    results.sort_by_key(|(i, _)| *i);
    for (i, r) in results {
        println!("  input[{i}] = {:?} -> {r:?}", inputs[i]);
    }
}

// ---------------------------------------------------------------------------
// 6. アトミック型と Ordering
// ---------------------------------------------------------------------------

static REQUESTS: HitCounter = HitCounter::new(); // const fn なので static に置ける

fn c6_counter() {
    thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                for _ in 0..1_000 {
                    REQUESTS.hit();
                }
            });
        }
    });
    println!("HitCounter: {}", REQUESTS.get());
}

fn c6_publish() {
    // 「データを書いてから、旗を立てる」。旗を見た側がデータを必ず見られるようにする
    let data = AtomicU64::new(0);
    let ready = AtomicBool::new(false);

    thread::scope(|s| {
        s.spawn(|| {
            data.store(42, Ordering::Relaxed);
            ready.store(true, Ordering::Release); // これより前の書き込みを「公開」する
        });
        s.spawn(|| {
            while !ready.load(Ordering::Acquire) {
                // Acquire で旗を見たら、Release より前の書き込みが見える
                std::hint::spin_loop();
            }
            println!(
                "Acquire で旗を見た後の data: {}",
                data.load(Ordering::Relaxed)
            );
        });
    });
}

fn c6_fetch_max() {
    // 「最大値の更新」のような複合操作は、fetch_max / compare_exchange で 1 つの操作にする
    let max_amount = AtomicU64::new(0);
    let amounts = [300_u64, 1_200, 50, 980, 1_100];
    thread::scope(|s| {
        for &a in &amounts {
            let max_amount = &max_amount;
            s.spawn(move || {
                max_amount.fetch_max(a, Ordering::Relaxed);
            });
        }
    });
    println!("fetch_max: {}", max_amount.load(Ordering::Relaxed));

    // try_update（旧名 fetch_update）は compare_exchange のループを包んだもの。None を返すと更新しない
    let stock = AtomicU64::new(3);
    let take = |n: u64| {
        stock.try_update(Ordering::AcqRel, Ordering::Acquire, |cur| {
            cur.checked_sub(n)
        })
    };
    println!("在庫 3 から 2 取る: {:?}", take(2)); // Ok(更新前の値)
    println!("在庫 1 から 2 取る: {:?}", take(2)); // Err(現在の値)
}

// ---------------------------------------------------------------------------
// 7. Condvar / Barrier / OnceLock / LazyLock
// ---------------------------------------------------------------------------

fn c7_job_queue() {
    let queue = JobQueue::new();
    let processed = Mutex::new(Vec::new());

    thread::scope(|s| {
        for w in 0..3 {
            let (queue, processed) = (&queue, &processed);
            s.spawn(move || {
                while let Some(job) = queue.pop() {
                    processed.lock().unwrap().push((job, w));
                }
            });
        }
        for job in 1..=6 {
            queue.push(job);
        }
        queue.close(); // これが無いと worker は永遠に待ち続ける
    });

    let mut jobs: Vec<u32> = processed
        .into_inner()
        .unwrap()
        .into_iter()
        .map(|(j, _)| j)
        .collect();
    jobs.sort();
    println!("JobQueue で処理された仕事: {jobs:?}（どの worker が取ったかは毎回変わる）");
}

fn c7_barrier() {
    // 全員がそろうまで待つ。フェーズごとに足並みを揃えたいとき
    let n = 3;
    let barrier = Barrier::new(n);
    let phase1 = Mutex::new(Vec::new());
    let seen_in_phase2 = Mutex::new(Vec::new());

    thread::scope(|s| {
        for id in 0..n {
            let (barrier, phase1, seen) = (&barrier, &phase1, &seen_in_phase2);
            s.spawn(move || {
                phase1.lock().unwrap().push(id);
                let leader = barrier.wait().is_leader(); // 3 人目が来るまで全員ここで止まる
                // ここに来た時点で、全員のフェーズ 1 が終わっている
                seen.lock()
                    .unwrap()
                    .push((phase1.lock().unwrap().len(), leader));
            });
        }
    });
    let seen = seen_in_phase2.into_inner().unwrap();
    println!(
        "Barrier 後に見えたフェーズ1 の件数: {:?} / leader は {} 人",
        seen.iter().map(|(len, _)| *len).collect::<Vec<_>>(),
        seen.iter().filter(|(_, l)| *l).count()
    );
}

/// 最初に触ったときに 1 回だけ初期化される static
static CHART_OF_ACCOUNTS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    println!("  （勘定科目表を初期化）");
    vec!["現金", "売上", "仕入"]
});

/// 初期化する値を実行時に決めたいときは OnceLock
static CONFIG: OnceLock<String> = OnceLock::new();

fn c7_once() {
    thread::scope(|s| {
        for _ in 0..3 {
            s.spawn(|| {
                // 3 つのスレッドが同時に触っても、初期化は 1 回だけ
                let _ = CHART_OF_ACCOUNTS.len();
                // 最初に set したスレッドだけが勝つ
                let _ = CONFIG.set(String::from("fiscal_year=2026"));
            });
        }
    });
    println!("LazyLock: {:?}", *CHART_OF_ACCOUNTS);
    println!("OnceLock: {:?}", CONFIG.get());
    println!("2 回目の set: {:?}", CONFIG.set(String::from("other")));
}

// ---------------------------------------------------------------------------
// 8. データ並列
// ---------------------------------------------------------------------------

fn c8_parallel_sum() {
    let xs: Vec<i64> = (1..=1_000_000).collect();
    println!("parallel_sum(4 スレッド): {}", parallel_sum(&xs, 4));
    println!("逐次の sum             : {}", xs.iter().sum::<i64>());

    // map と reduce を差し替えれば、別の集計にも使える
    let words = ["借方", "貸方", "借方", "借方", "貸方"];
    let counts = parallel_map_reduce(
        &words,
        2,
        |chunk| {
            let mut m = HashMap::new();
            for w in chunk {
                *m.entry(*w).or_insert(0) += 1;
            }
            m
        },
        |mut a, b| {
            for (k, v) in b {
                *a.entry(k).or_insert(0) += v;
            }
            a
        },
        HashMap::new(),
    );
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort();
    println!("並列の単語カウント: {counts:?}");
}

// ---------------------------------------------------------------------------
// 10. ステージ2 のスケッチ
// ---------------------------------------------------------------------------

fn c10_trial_balance() {
    let one_day = vec![
        Entry::new("現金", 1_000),
        Entry::new("売上", -1_000),
        Entry::new("仕入", 300),
        Entry::new("現金", -300),
    ];
    // slice::repeat は T: Copy が必要なので、String を持つ Entry には使えない
    let entries: Vec<Entry> = std::iter::repeat_n(one_day, 1_000).flatten().collect();

    let seq = trial_balance(&entries);
    let par = trial_balance_parallel(&entries, 4);
    println!("試算表（並列）: {par:?}");
    println!(
        "逐次と一致: {} / 貸借合計: {}",
        seq == par,
        par.values().sum::<i64>()
    );
}

fn c10_pipeline() {
    let lines = [
        "現金,1000",
        "売上,-1000",
        "壊れた行",
        "仕入, 300",
        "現金,-300",
        "売上,abc",
    ]
    .map(String::from)
    .to_vec();
    let report = import_pipeline(lines, 2);
    println!("取り込み結果: {:?}", report.balances);
    for e in &report.errors {
        println!("  エラー: {e}");
    }
}
