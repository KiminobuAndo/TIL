# 非同期処理 — `async` / `.await` と tokio（P3 後半）

> マトリクスの P3（非同期・並行）のうち、**`async` / `.await` による非同期処理**を扱う。OS スレッドによる並行処理は前半の [`rust-concurrency.md`](rust-concurrency.md) で扱った。
> 前提: [`rust-concurrency.md`](rust-concurrency.md) §3（`Send` / `Sync`）・§4（`Mutex`）・§5（チャネル）、[`rust-traits-advanced.md`](rust-traits-advanced.md) §4（auto trait）・§7（trait の中の `async fn`）、[`rust-closures.md`](rust-closures.md) §3（`move`）、[`rust-smart-pointers.md`](rust-smart-pointers.md) §3（`Rc`）・§7（`Arc` / `Mutex`）。ここでは前提ノートの内容は繰り返さず、**スレッドとどこが違うのか**を中心に掘り下げる。
> サンプルコードは `exercises/async-basics/` にある（crate 名 `async` は予約語なので使えない）。**テストできる部品（`src/lib.rs`）** と **章ごとのデモ（`src/main.rs`）** にファイルを分けてあり、`cargo run -p async-basics` でそのまま動く（テストは `cargo test -p async-basics`）。
> **このリポジトリで初めて外部 crate（tokio 1.54）を使う**。Rust の標準ライブラリには `Future` trait と `async` / `.await` の構文はあるが、future を動かす**ランタイム**が入っていないため。
> 出力例・エラーメッセージはすべて cargo 1.100.0 での実行結果。経過時間は 50ms 単位に丸めて表示している。エラーになる例はコメントアウトしてあるので、外してエラーメッセージを実際に読むこと。
> マトリクス（`rust-3layer-matrix.md`）の P3 には**このファイルを写さず**、自分の言葉で書くこと。

---

## 目次

0. [前提: スレッドと async は何が違うか](#0-前提-スレッドと-async-は何が違うか)
1. [`Future` と `async fn` — 呼んだだけでは動かない](#1-future-と-async-fn--呼んだだけでは動かない)
2. [ランタイム: tokio](#2-ランタイム-tokio)
3. [並行実行: `join!` / `try_join!` / `select!` / `spawn` / `JoinSet`](#3-並行実行-join--try_join--select--spawn--joinset)
4. [`Send` と `'static` — `spawn` が要求するもの](#4-send-と-static--spawn-が要求するもの)
5. [共有状態とチャネル](#5-共有状態とチャネル)
6. [ブロッキング処理の扱い](#6-ブロッキング処理の扱い)
7. [タイムアウトとキャンセル](#7-タイムアウトとキャンセル)
8. [`Pin` — エラーで出会ったときに読める程度に](#8-pin--エラーで出会ったときに読める程度に)
9. [よくあるコンパイルエラーと直し方](#9-よくあるコンパイルエラーと直し方)
10. [設計の指針とステージ2 のスケッチ](#10-設計の指針とステージ2-のスケッチ)
11. [理解度チェック](#11-理解度チェック)

---

## 0. 前提: スレッドと async は何が違うか

スレッドも async も「複数の処理を同時に進める」ための道具だが、**何を待つ処理に向いているか**が違う。

| | OS スレッド（前半） | async タスク（このノート） |
|---|---|---|
| 切り替えるのは | OS（いつでも割り込める＝プリエンプティブ） | ランタイム（**`.await` の所でだけ**切り替わる＝協調的） |
| 1 つあたりのコスト | スタック（既定 2MiB）＋作成に数十マイクロ秒 | 状態機械 1 個ぶんのメモリ（数百バイト程度のことが多い） |
| 向いている処理 | **CPU を使い続ける**処理（計算・集計） | **待ち時間が長い**処理（ネットワーク・DB・ファイル・タイマー） |
| 数千〜数万個 | 現実的でない | 普通にできる |
| 必要なもの | 標準ライブラリだけ | ランタイム（tokio 等）が別途要る |

`c0_many_tasks` は 1 万個のタスクがそれぞれ 100ms 待つ:

```
1 万タスク完了: 合計 49995000, 約 150ms
```

待っている間はスレッドを占有しないので、1 万個がまとめて約 100ms（＋タスクを作るコスト）で終わる。同じことを 1 万本の OS スレッドでやると、スタックだけで 20GB 近くを予約することになる。

**JS との比較**: JS もイベントループで「待っている間にほかの処理を進める」点は同じ。違いは 2 つ:

| | JS | Rust |
|---|---|---|
| ランタイム | 言語に内蔵（ブラウザ / Node.js のイベントループ） | 自分で選んで入れる（tokio / async-std / smol / 組み込み用の embassy 等） |
| スレッド | 1 本（Worker を使わない限り） | tokio の既定は**複数のスレッド**でタスクを動かす。だから `Send` が問題になる（4 章） |

ここから分かるとおり、**async は「速くする」道具ではなく「待ち時間を有効に使う」道具**。CPU を使い続ける処理を async にしても速くならない（6 章）。

---

## 1. `Future` と `async fn` — 呼んだだけでは動かない

### 1.1 `async fn` は future を返すだけ

```rust
async fn greet(name: &str) -> String {
    println!("  greet の中身が動いた");
    format!("こんにちは、{name}")
}

let fut = greet("Rust");               // future を作っただけ
println!("  greet を呼んだ（まだ何も出ていない）");
let s = fut.await;                     // ここで初めて中身が動く
```

```
  greet を呼んだ（まだ何も出ていない）
  greet の中身が動いた
  結果: こんにちは、Rust
```

**Rust の future は遅延評価（lazy）**。呼んだ時点では「これから行う処理」を表す値ができるだけで、`.await`（またはランタイムに `spawn`）して初めて動く。

JS の `async function` は逆で、呼んだ瞬間に最初の `await` まで同期的に実行され、`Promise` は**もう動いている**処理を表す。JS の感覚で「呼べば始まる」と思っていると、Rust では何も起きない。`.await` を忘れるとコンパイラが警告してくれる:

```
warning: unused implementer of `Future` that must be used
    = note: futures do nothing unless you `.await` or poll them
```

### 1.2 `async fn` は糖衣構文

```rust
async fn add(a: i32, b: i32) -> i32 { a + b }
// ↑ はおおよそ ↓ と同じ
fn add_later(a: i32, b: i32) -> impl Future<Output = i32> {
    async move { a + b }
}
```

`async { ... }` ブロックはその場で future を作る**式**。クロージャと同じく、`move` を付けると変数の所有権を取り込む（[`rust-closures.md`](rust-closures.md) §3）。`async fn` の引数が参照なら、返る future もその参照を借りている（= 引数より長くは生きられない）。これが 4 章の `'static` の問題につながる。

### 1.3 `Future` trait の中身

```rust
pub trait Future {
    type Output;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output>;
}

pub enum Poll<T> { Ready(T), Pending }
```

ランタイムは future の `poll` を呼ぶ。返事は 2 種類:

- `Ready(値)`: 終わった
- `Pending`: まだ。**準備ができたら `cx.waker()` を通じて起こすので、それまで poll しなくていい**

`lib.rs` の `CountDown` は、決まった回数だけ `Pending` を返す future を手で実装したもの:

```rust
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
```

```
CountDown(3) は 4 回 poll された
```

`Pending` を返すのに waker を起こさないと、ランタイムには「いつまた poll すればいいか」を知る手段がなく、その future は**永遠に止まる**（エラーにもならない）。本物の I/O の future は、OS から「データが届いた」と通知されたときに waker を起こす。

`async fn` / `async` ブロックは、コンパイラがこの `poll` を自動で書いてくれたもの。中身は「どの `.await` まで進んだか」を覚えている**状態機械**（`enum`）で、`.await` を 1 つ通るごとに状態が 1 つ進む。`.await` をまたいで使う変数は、この状態機械の中に保存される。4 章と 8 章の話はすべてここから来る。

普段のコードで `poll` を手書きすることはまず無い。ここで覚えるのは「**future は poll されないと進まない**」「**`.await` が切り替わりの地点**」の 2 点で十分。

---

## 2. ランタイム: tokio

### 2.1 `#[tokio::main]`

```rust
#[tokio::main]
async fn main() {
    // ...
}
```

`main` は async にできない（呼んでも future が返るだけで、誰も poll しない）。`#[tokio::main]` はおおよそ次のコードに展開されるマクロ:

```rust
fn main() {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()   // タイマーと I/O のドライバを有効にする
        .build()
        .unwrap()
        .block_on(async {
            // 元の main の中身
        })
}
```

`block_on` は「この future が終わるまで、今のスレッドを使って poll し続ける」。async の世界と同期の世界をつなぐ入口になる。

### 2.2 2 種類のランタイム

| | `current_thread` | `multi_thread`（既定） |
|---|---|---|
| タスクを動かすスレッド | `block_on` を呼んだ 1 本だけ | ワーカースレッド（既定は CPU コア数） |
| `spawn` する future に `Send` が要るか | 要る（`spawn` の型が同じなので）。要らなくしたいなら `LocalSet`（4 章） | 要る |
| 指定方法 | `#[tokio::main(flavor = "current_thread")]` | `#[tokio::main]` |
| 向いている場面 | テスト、小さな CLI、`!Send` な値を多用するとき | サーバーなど一般的な用途 |

```
current_thread: 20 タスクが 1 本のスレッドで動いた
multi_thread(4): 20 タスクが 3 本のスレッドで動いた
（multi_thread の本数は実行ごとに変わる）
```

`c2_runtimes` はランタイムを手で作っている。このとき、`main` のランタイムの中で別のランタイムを `block_on` すると panic する（`Cannot start a runtime from within a runtime`）ので、**別の OS スレッドを立ててから**作っている。

### 2.3 tokio の feature

tokio は機能ごとに feature が分かれている。学習中は `features = ["full"]` で全部入れておけば困らない。テストで時計を止める（10 章）には、`full` に含まれない `test-util` が要るので、`Cargo.toml` の `[dev-dependencies]` で追加している。

---

## 3. 並行実行: `join!` / `try_join!` / `select!` / `spawn` / `JoinSet`

**`.await` を順番に書くと、順番に実行される**。async にしただけでは並行にならない。

```rust
let a = work("A", 200).await;   // A が終わってから
let b = work("B", 300).await;   // B を始める
```

```
順に .await : A(200ms) B(300ms) → 約 500ms
join!       : A(200ms) B(300ms) → 約 300ms
try_join!   : Err("B が失敗") → 約 100ms
select!     : 勝ったのは B(100ms) → 約 100ms
```

### 3.1 同じタスクの中で同時に進める: `join!` / `try_join!` / `select!`

| マクロ | 動き | JS で近いもの |
|---|---|---|
| `join!(a, b)` | 全部終わるまで待ち、結果をタプルで返す | `Promise.all`（ただし失敗で打ち切らない） |
| `try_join!(a, b)` | 全部 `Ok` ならタプル。**1 つでも `Err` になった時点で、残りを待たずに `Err`** | `Promise.all` |
| `select! { x = a => .., y = b => .. }` | **最初に終わった枝だけ**を使い、残りは drop（= キャンセル、7 章） | `Promise.race` |

これらは**1 つのタスクの中で**複数の future を交互に poll する。スレッドは増えないので、`Send` も `'static` も要らない（ローカル変数を借用したままでよい）。そのかわり、1 つのタスクなので複数のコアは使わない。

### 3.2 別のタスクとして動かす: `tokio::spawn`

```rust
let handle = tokio::spawn(async { 42 });   // すぐに動き始める
// ... ほかのことをする ...
let v = handle.await.unwrap();             // JoinHandle を await すると結果
```

```
spawn: await 前に動いていたか = true
spawn: 結果 = 42
```

`spawn` したタスクは、future と違って**`.await` しなくても動き始める**（JS の `Promise` に近い）。マルチスレッドのランタイムなら、ほかのワーカースレッドで本当に並列に動く。

`JoinHandle` を `.await` すると `Result<T, JoinError>` が返る。タスクの中で panic すると、その panic は**ランタイムを落とさず**、`JoinHandle` に `Err` として届く（スレッドの `join` と同じ考え方）:

```
thread 'tokio-rt-worker' (322) panicked at exercises/async-basics/src/main.rs:268:13:
タスクの中で panic
spawn: panic した? true
```

（上 2 行は panic のメッセージで、stderr に出る）

### 3.3 たくさんのタスクを管理する: `JoinSet`

```rust
let mut set = JoinSet::new();
for (name, wait) in [("遅い", 300), ("速い", 100), ("普通", 200)] {
    set.spawn(work(name, wait));
}
while let Some(r) = set.join_next().await {   // 終わった順に出てくる
    order.push(r.unwrap());
}
```

```
JoinSet の完了順: ["速い(100ms)", "普通(200ms)", "遅い(300ms)"]
```

`JoinSet` が drop されると、中のタスクはすべて abort される（7 章）。`Vec<JoinHandle>` で管理すると、handle を drop してもタスクは止まらない。「全部片付けてから抜ける」ことを保証しやすいので、複数のタスクは `JoinSet` で持つのが基本。

### 3.4 どれを使うか

| やりたいこと | 使うもの |
|---|---|
| 決まった数の処理を同時に待つ（数個） | `join!` / `try_join!` |
| どれか 1 つ終わったら先へ進む（タイムアウト、停止の合図） | `select!` |
| 個数が実行時に決まる / CPU を複数使いたい / 呼び出し元より長く生かしたい | `spawn` + `JoinSet` |

---

## 4. `Send` と `'static` — `spawn` が要求するもの

`tokio::spawn` のシグネチャ:

```rust
pub fn spawn<F>(future: F) -> JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
```

`thread::spawn` の `F: FnOnce() -> T + Send + 'static` とほぼ同じ形で、理由も同じ（[`rust-concurrency.md`](rust-concurrency.md) §1、§3）。

### 4.1 `'static`: 借用を持ち込めない

spawn したタスクは呼び出し元の関数より長く生きるかもしれないので、ローカル変数を借用できない:

```rust
let v = String::from("仕訳帳");
// tokio::spawn(async { println!("{v}") });
```

```
error[E0373]: async block may outlive the current function, but it borrows `v`, which is owned by the current function
```

直し方はスレッドと同じで、`async move` で所有権ごと渡すか、`Arc` で共有する:

```
move で渡したタスクの結果: 3
Arc で共有: 長さ 2 / 元の Vec も使える [10, 20]
```

`thread::scope` に相当する「借用のまま spawn する」仕組みは、tokio には無い（future は途中で drop できるので、スコープの終わりまでに必ず終わることを保証できないため）。借用のまま並行にしたいなら、`spawn` ではなく `join!` を使う（3.1）。

### 4.2 `Send`: `.await` をまたいで持っている値が問題になる

マルチスレッドのランタイムでは、タスクは `.await` で止まるたびに、**再開するときには別のスレッドに移っている**かもしれない。だから、`.await` をまたいで状態機械の中に保存される値は、すべて `Send` でなければならない。

```rust
tokio::spawn(async {
    let rc = Rc::new(1);
    sleep(ms(10)).await;   // ← rc を持ったまま .await
    println!("{rc}");
});
```

```
error: future cannot be sent between threads safely
    = help: within `{async block@...}`, the trait `Send` is not implemented for `Rc<i32>`
note: future is not `Send` as this value is used across an await
    |             -- has type `Rc<i32>` which is not `Send`
```

注目するのは `note:` の行。**どの変数が、どの `.await` をまたいでいるか**を教えてくれる。エラーコードは付かない（E 番号なしの `error:`）。

`.await` の**前に**値が消えていれば問題ない。ブロックで寿命を区切るのが定番の直し方:

```rust
tokio::spawn(async {
    let n = {
        let rc = Rc::new(1);
        *rc + 1
    }; // ← ここで rc は消える
    sleep(ms(10)).await; // .await の時点で Rc を持っていないので Send
    n
});
```

```
Rc を .await 前に捨てれば spawn できる: 2
```

`.await` の前に `drop(rc);` と書いても、**このエラーは消えない**（cargo 1.100.0 で確認）。コンパイラは「変数のスコープが `.await` をまたいでいるか」で判定するので、`drop` の呼び出しでは足りない。**ブロックでスコープを区切る**のが確実な直し方。

### 4.3 どうしても `!Send` を使いたいとき: `LocalSet`

`LocalSet` の中で `spawn_local` したタスクは、そのスレッドから移動しない。だから `Send` が要らない:

```rust
let local = tokio::task::LocalSet::new();
local.run_until(async {
    let rc = Rc::new(5);
    tokio::task::spawn_local(async move {
        sleep(ms(10)).await;
        *rc * 2           // Rc を持ったまま .await してよい
    }).await.unwrap()
}).await;
```

```
LocalSet + spawn_local で Rc を使う: 10
```

普段は使わない。「`!Send` なライブラリの型を使わざるを得ない」ときの逃げ道として知っておく。

### 4.4 自作の async 関数が `Send` かどうか

`async fn` の戻り値の future が `Send` かどうかは、**本体の中身で自動的に決まる**（auto trait、[`rust-traits-advanced.md`](rust-traits-advanced.md) §4）。だから、関数の中に `Rc` を 1 つ足しただけで、遠く離れた `spawn` の呼び出し側でエラーになることがある。trait に `async fn` を書くときの問題（`Send` かどうかが実装しだいになる）は [`rust-traits-advanced.md`](rust-traits-advanced.md) §7 を参照。

---

## 5. 共有状態とチャネル

### 5.1 `std::sync::Mutex` と `tokio::sync::Mutex`

| | `std::sync::Mutex` | `tokio::sync::Mutex` |
|---|---|---|
| ロックの取り方 | `lock()`（取れるまで**スレッドが止まる**） | `lock().await`（取れるまで**タスクが譲る**） |
| ガードを `.await` をまたいで持てるか | **持てない**（`MutexGuard` は `!Send` なので spawn できない） | 持てる |
| 速さ | 速い | 遅い（内部でキューを管理する） |

**基本は `std::sync::Mutex`**。ロックを取って、すぐに値を書き換えて、すぐに離す（`.await` をはさまない）のであれば、std のほうが速くて単純:

```rust
set.spawn(async move {
    sleep(ms(1)).await;
    *total.lock().unwrap() += i; // ロックはこの文の終わりで解放される
});
```

```
std::sync::Mutex で合計: 5050
```

ガードを持ったまま `.await` すると、4.2 と同じエラーになる:

```
error: future cannot be sent between threads safely
    = help: within `{async block@...}`, the trait `Send` is not implemented for `std::sync::MutexGuard<'_, i64>`
note: future is not `Send` as this value is used across an await
```

これはコンパイラが**デッドロックを防いでくれている**とも言える。std のロックを持ったままタスクが止まると、同じスレッドで次に動いたタスクが同じロックを取ろうとしてスレッドごと止まり、ロックを持っているタスクも再開できなくなる。

**ロックを持ったまま `.await` する必要が本当にある**（例: 共有の DB 接続を使い終わるまで他に渡したくない）ときだけ `tokio::sync::Mutex` を使う:

```rust
let mut g = log.lock().await;
sleep(ms(10)).await; // ガードを持ったまま .await してよい
g.push(format!("task{i}"));
```

```
tokio::sync::Mutex: ["task0", "task1", "task2"]
```

### 5.2 チャネル: `mpsc` と `oneshot`

tokio のチャネルは std のもの（[`rust-concurrency.md`](rust-concurrency.md) §5）の async 版。`send` / `recv` が `.await` で待つ。

| | 用途 |
|---|---|
| `mpsc::channel(容量)` | 複数の送り手 → 1 つの受け手。容量を超えると `send().await` が待つ（背圧）。容量なしの版は `unbounded_channel` |
| `oneshot::channel()` | **1 回だけ**値を送る。「依頼に返事を付ける」ときに使う |
| `broadcast::channel(容量)` | 1 つの送り手 → 全員に配る（停止の合図など） |
| `watch::channel(初期値)` | 最新の値だけを共有する（設定の更新など） |

```
mpsc で受け取った（並べ替え済み）: ["p0-0", "p0-1", "p1-0", "p1-1", "p2-0", "p2-1"]
oneshot の返事: 1000
```

std と同じく、**送り手が全部 drop されると `recv` が `None` を返して受信ループが終わる**。手元の `tx` を `drop(tx)` し忘れると永遠に終わらないのも同じ。

`mpsc` と `oneshot` を組み合わせると、10 章の「アクター」（状態を 1 つのタスクに閉じ込めて、依頼をメッセージで送る）が作れる。

---

## 6. ブロッキング処理の扱い

### 6.1 async の中で止めてはいけない

タスクは `.await` の所でしか切り替わらない（0 章）。だから、`.await` の無い所で時間のかかる処理をすると、**そのスレッドで動くはずのほかのタスクも全部止まる**。

`c6_blocking_stalls_runtime` は `current_thread` ランタイムで、100ms 待つだけのタスクと 300ms かかるタスクを同時に動かす:

```rust
if blocking {
    thread::sleep(ms(300)); // NG: スレッドを止める
} else {
    sleep(ms(300)).await;   // OK: タスクだけが待つ
}
```

```
thread::sleep     : 100ms で終わるはずのタスクが 約 300ms で終了
tokio::time::sleep: 100ms で終わるはずのタスクが 約 100ms で終了
```

`thread::sleep` のほうは、スレッドが 300ms 止まっている間、100ms のタイマーが鳴っても誰も poll しないので、巻き添えで 300ms 待たされた。**コンパイルエラーにも警告にもならない**ので、自分で気をつけるしかない。

async の中で避けるもの:

| 避けるもの | 代わりに |
|---|---|
| `std::thread::sleep` | `tokio::time::sleep(..).await` |
| `std::fs::read_to_string` などの同期ファイル I/O | `tokio::fs::...` か、`spawn_blocking` |
| `std::net` の同期ソケット、同期の HTTP クライアント | tokio 対応のライブラリ（`reqwest` など） |
| 重い計算（数ミリ秒以上） | `spawn_blocking`（または rayon など） |
| `std::sync::Mutex` を長く持つ | ロックを短くする / `tokio::sync::Mutex` |

### 6.2 `spawn_blocking`

重い計算や同期 I/O は、tokio が持っている**ブロッキング専用のスレッドプール**に逃がす:

```rust
let heavy = tokio::task::spawn_blocking(|| {
    thread::sleep(ms(200)); // 重い処理の代わり
    (1..=1_000_000u64).sum::<u64>()
});
```

```
spawn_blocking: 合計 500000500000 / その間に tick 4 回 → 約 200ms
```

重い処理が別スレッドで動いている間も、50ms ごとの tick はちゃんと進んでいる。`spawn_blocking` に渡すのは future ではなく**普通のクロージャ**で、`JoinHandle` が返るので `.await` で結果を受け取れる。

---

## 7. タイムアウトとキャンセル

### 7.1 `tokio::time::timeout`

```rust
let r = tokio::time::timeout(ms(100), work("遅い", 1000)).await;
```

```
timeout(100ms, 1000ms の処理): Err(Elapsed(()))
timeout(100ms, 10ms の処理)  : Ok("速い(10ms)")
```

`timeout` は中身の future とタイマーを `select!` しているだけ。期限が来たら、中身の future は drop される。

### 7.2 Rust では「drop = キャンセル」

future は poll されないと進まない（1 章）。だから、future を drop すれば、それ以上は何も実行されない。これが Rust の async のキャンセルの仕組みで、**特別な API は無い**。

```rust
let fut = async {
    let _guard = Noisy("future の中の値（キャンセルで片付けられた）");
    println!("  処理開始");
    sleep(ms(1000)).await;
    println!("  ここには来ない");
};
let r = tokio::time::timeout(ms(100), fut).await;
```

```
  処理開始
  drop: future の中の値（キャンセルで片付けられた）
drop によるキャンセル: is_err = true
```

途中の `.await` で止まったまま捨てられ、それ以降の行は実行されない。持っていた値はきちんと drop される（`Drop` が走る）ので、メモリやロックが漏れることはない。

JS の `Promise` は一度始まると外から止められない（`AbortController` を自分で渡して協力してもらう必要がある）。Rust は捨てれば止まる。そのかわり、次の点に気をつける:

- **どの `.await` で止まるか分からない**。「口座 A から引いて（`.await`）、口座 B に足す」途中でキャンセルされると、引いただけで終わる。複数の手順を「全部やるか、全部やらないか」にしたいなら、キャンセルされない所（`spawn` したタスクや DB のトランザクション）でまとめて行う
- `select!` でループするときも、負けた枝の future は毎回 drop される。途中まで読んだデータを捨てても困らないか（**キャンセル安全か**）を、使う API のドキュメントで確かめる

### 7.3 `spawn` したタスクを止める: `abort`

`spawn` したタスクは `JoinHandle` を drop しても**止まらない**（切り離されて動き続ける）。止めるには `abort()`:

```
  drop: abort されたタスクの中の値
abort: is_cancelled = true
```

abort されたタスクも、次に `.await` で止まった所で drop される。`JoinSet` は drop されたときに中のタスクを全部 abort する（3.3）。

---

## 8. `Pin` — エラーで出会ったときに読める程度に

1 章で書いたとおり、async ブロックは状態機械で、`.await` をまたぐ変数はその中に保存される。そこで、変数が**同じ async ブロックの中の別の変数を参照している**と、状態機械が自分自身の中を指す参照を持つことになる（自己参照）。

```rust
async {
    let v = vec![1, 2, 3];
    let r = &v;          // 状態機械の中の v を指す参照
    sleep(..).await;     // ← ここで v と r を保存する
    println!("{r:?}");
}
```

この状態機械がメモリ上でムーブされると、`r` は古い場所を指したままになる。そこで、**一度 poll し始めた future はムーブしない**という約束が要る。それを型で表したのが `Pin<&mut Self>`（`poll` の引数の型）。

覚えておくのは次の 3 つだけでよい:

| 言葉 | 意味 |
|---|---|
| `Pin<P>` | 「指している先をもうムーブしない」という約束付きのポインタ |
| `Unpin` | 「ムーブしても困らない」という auto trait。普通の型はほぼすべて `Unpin`。async ブロックの future や `tokio::time::Sleep` は `!Unpin` |
| pin する方法 | ヒープに置く `Box::pin(fut)`、またはスタックに固定する `tokio::pin!(fut)` / `std::pin::pin!(fut)` |

`.await` は内部で自動的に pin してくれるので、**普段は意識しなくてよい**。出会うのは次の 2 つの場面。

### 8.1 型の違う future をまとめて持つ

async ブロックはそれぞれ名前の無い別の型なので、そのままでは `Vec` に入らない。trait オブジェクトにするには、`Box::pin` で pin してから入れる（[`rust-trait-objects.md`](rust-trait-objects.md)）:

```rust
let futs: Vec<Pin<Box<dyn Future<Output = u64> + Send>>> = vec![
    Box::pin(async { 1 }),
    Box::pin(async { sleep(ms(10)).await; 2 }),
    Box::pin(async { u64::from(CountDown::new(2).await) }),
];
```

```
Pin<Box<dyn Future>> の Vec: [1, 2, 3]
```

### 8.2 同じ future を何度も poll する

`select!` をループで回して、同じ締め切りの future を毎回比べたいときは、future そのものではなく `&mut fut` を渡す。`&mut` 経由で poll するには、future が pin されていなければならない:

```rust
let deadline = sleep(ms(200));
tokio::pin!(deadline);   // ← これを外すと下のエラー
loop {
    tokio::select! {
        _ = &mut deadline => break,
        _ = interval.tick() => ticks += 1,
    }
}
```

```
error[E0277]: `PhantomPinned` cannot be unpinned
    = note: required because it appears within the type `(PhantomData<&()>, PhantomPinned)`
    = note: required for `Sleep` to implement `Unpin`
    = note: required for `&mut Sleep` to implement `Future`
```

**`... cannot be unpinned` や `the trait Unpin is not implemented` が出たら、`tokio::pin!` か `Box::pin` で pin する**、と覚えておけば足りる。`Pin` を使って自分で自己参照型を作る（`poll` を手書きする）のは、ライブラリを作る人の仕事。

---

## 9. よくあるコンパイルエラーと直し方

| エラー | よくある原因 | 直し方 |
|---|---|---|
| warning `unused implementer of Future that must be used` | `.await` を忘れた | `.await` を付ける。動かす気が無いなら呼ばない |
| E0373 `async block may outlive the current function, but it borrows ...` | `spawn` にローカル変数を借用したまま渡した | `async move` にする / `Arc` で共有する / `spawn` をやめて `join!` にする |
| `error: future cannot be sent between threads safely`（`Rc` 等） | `!Send` な値を `.await` をまたいで持っている | `.await` の前にブロックで寿命を終わらせる / `Arc` に替える / `LocalSet` |
| 同上（`std::sync::MutexGuard`） | std のロックを持ったまま `.await` した | ガードをブロックで区切ってから `.await` / 本当に必要なら `tokio::sync::Mutex` |
| E0277 `` `PhantomPinned` cannot be unpinned `` / `Unpin` is not implemented | pin されていない future を `&mut` で poll しようとした | `tokio::pin!(fut)` / `Box::pin(fut)` |
| E0308 型が合わない（`async` ブロック同士） | 型の違う async ブロックを `if` の両側や `Vec` に入れた | `Box::pin(..)` で `Pin<Box<dyn Future<Output = T>>>` にそろえる |
| E0752 `` `main` function is not allowed to be `async` `` | `#[tokio::main]` を付け忘れた | `#[tokio::main]` を付ける |
| panic `there is no reactor running` / `must be called from the context of a Tokio runtime` | ランタイムの外で `tokio::spawn` や `tokio::time::sleep` を使った | ランタイムの中（`block_on` の中）で呼ぶ |
| panic `Cannot start a runtime from within a runtime` | async の中で `block_on` した | `.await` する / 別スレッドで作る / `spawn_blocking` の中で `Handle::block_on` |

**コンパイルは通るのに動かない**ほうが厄介で、コンパイラは教えてくれない:

| 症状 | 原因 | 対処 |
|---|---|---|
| 何も起きない | future を作っただけで `.await` も `spawn` もしていない | 警告を読む |
| 思ったより遅い（並行になっていない） | `.await` を順番に書いている | `join!` / `JoinSet` |
| ほかのタスクがときどき止まる | async の中で `thread::sleep`・同期 I/O・重い計算をしている | 6 章 |
| 永遠に終わらない（受信ループ） | 手元の `Sender` を drop していない | `drop(tx)` |
| 処理が途中で消える | `select!` や `timeout` で future が drop された（キャンセル） | 7.2 のキャンセル安全性を確かめる |
| 止めたはずのタスクが動き続ける | `JoinHandle` を drop しただけ | `abort()` / `JoinSet` |

---

## 10. 設計の指針とステージ2 のスケッチ

### 10.1 指針

1. **async は I/O を待つ所にだけ使う**。仕訳の検証や試算表の集計のような計算は、普通の同期関数のままにしておく（`trial_balance` は async ではない）。async 関数から同期関数は呼べるが、逆は呼べない（呼ぶには `block_on` が要る）ので、**async は外側（入出力の層）に寄せる**
2. **並行にしたいなら明示的に書く**。`.await` を並べただけでは順番に動く
3. 複数のタスクは **`JoinSet`** で持つ。終わった順に受け取れて、抜けるときに全部片付く
4. 共有状態は、まず **`Arc<std::sync::Mutex<T>>` でロックを短く**。`.await` をまたいでロックが必要になったら `tokio::sync::Mutex`、それでも複雑になったら**アクター**（10.3）を考える
5. 外部への呼び出しには**必ずタイムアウト**を付ける。相手が止まるとこちらも止まる
6. キャンセル（drop）されても困らない作りにする。「全部やるか、全部やらないか」の処理は 1 か所にまとめる

### 10.2 複数ソースからの非同期インポート

`lib.rs` の `import_all`: 銀行 API・カード明細・レジのような複数の取り込み元を**同時に**読み、それぞれにタイムアウトを付け、読めたものだけで試算表を作る。

```rust
pub async fn import_all(sources: Vec<Source>, limit: Duration) -> ImportReport {
    let mut set = JoinSet::new();
    for src in sources {
        set.spawn(async move {        // Source は所有権ごと渡す（'static のため）
            let result = match tokio::time::timeout(limit, fetch(&src)).await {
                Ok(r) => r,
                Err(_elapsed) => Err(format!("{limit:?} 以内に終わらなかった")),
            };
            (src.name, result)
        });
    }
    // join_next で終わった順に受け取り、成功分の Entry を集めて trial_balance（同期関数）に渡す
    // ...
}
```

```
取り込み完了 → 約 500ms
  取り込めた: ["カード明細", "レジ", "銀行API"]
  失敗: 壊れたCSV: 金額が読めない: "現金,abc" (invalid digit found in string)
  失敗: 止まったAPI: 500ms 以内に終わらなかった
  売上: -8000
  売掛金: -50000
  普通預金: 50000
  未払金: -3000
  消耗品費: 3000
  現金: 8000
  貸借合計: 0
```

ポイント:

- 全体の時間は、一番遅いソース（ここではタイムアウトの 500ms）で決まる。逐次なら 10 秒以上待つ
- 1 つのソースが壊れていても、止まっていても、ほかは取り込める
- `JoinSet` は終わった順に結果を返すので、**最後に名前順に並べ替えて**から返す。こうしておくと、テストで結果を比べられる

**時間を扱うテスト**: `#[tokio::test(start_paused = true)]` を付けると、tokio の時計が止まった状態で始まる。全タスクが待ちに入ると、時計が次のタイマーまで一気に進む。だから「3 つのソースを並行に読むと、一番遅い 300ms ちょうどで終わる」ことを、実際には待たずに**正確に**確かめられる:

```rust
#[tokio::test(start_paused = true)]
async fn import_all_runs_sources_concurrently() {
    // A: 300ms, B: 200ms, C: 100ms
    let start = Instant::now();               // tokio::time::Instant
    let report = import_all(sources, Duration::from_secs(1)).await;
    assert_eq!(start.elapsed(), Duration::from_millis(300)); // 逐次なら 600ms
    // ...
}
```

### 10.3 台帳アクター

Web API にすると、複数のリクエストが同時に台帳へ書き込みに来る。`Arc<Mutex<Ledger>>` でも作れるが、ここでは別の形として**アクター**を作った: 台帳は 1 つのタスクだけが持ち、ほかのタスクは `mpsc` で依頼を送り、`oneshot` で返事を受け取る。

```rust
enum Command {
    Post { entries: Vec<Entry>, reply: oneshot::Sender<Result<(), String>> },
    Balances { reply: oneshot::Sender<BTreeMap<String, i64>> },
}

// 台帳タスク: journal はこのタスクだけが持つ（Mutex が要らない）
while let Some(cmd) = rx.recv().await {
    match cmd {
        Command::Post { entries, reply } => { /* 貸借一致を検査して記帳 */ }
        Command::Balances { reply } => { let _ = reply.send(trial_balance(&journal)); }
    }
}
```

使う側は `LedgerHandle`（中身は `mpsc::Sender` だけ）を `clone` して配り、普通の async メソッドとして呼ぶ:

```
台帳アクター: 不一致の仕訳 → Err("貸借が一致しない（差額 10）")
台帳アクター: 試算表 → {"売上": -1500, "現金": 1500}
```

| | `Arc<Mutex<Ledger>>` | アクター |
|---|---|---|
| 書きやすさ | 簡単 | 依頼の `enum` と窓口の型が要る |
| ロックの心配 | ガードの持ち方に気をつける（5.1） | 無い（1 つのタスクが順番に処理する） |
| 依頼の順番 | ロックを取れた順 | チャネルに入った順 |
| 向いている場面 | 状態が小さく、操作が単純 | 状態が大きい、操作の途中で `.await` したい、処理の順番を守りたい |

「貸借一致を検査してから記帳する」は 1 件の依頼の中で完結しているので、途中で別の依頼が割り込むことがない。これは**不変条件を 1 か所で守る**という、ステージ2 の設計（`rust-traits-advanced.md` の typestate や、コンストラクタで検査する方針）と同じ考え方。

### 10.4 ステージ2 での使いどころ

ステージ2 の最初は CLI で、ファイルを読んで集計するだけなら **async は要らない**（同期のコードで十分速く、単純）。async が必要になるのは:

- Web API にするとき（axum などのフレームワークは tokio の上で動く。ハンドラは `async fn` になる）
- 外部の API（銀行の明細など）から取り込むとき
- DB を async のドライバ（`sqlx` など）で使うとき

そのときに、計算（`trial_balance`、仕訳の検証）を同期関数として分けてあれば、そのまま async の中から呼べる。**ドメインのロジックは同期、入出力だけ async** にしておくのが、作りやすくテストもしやすい。

---

## 11. 理解度チェック

自分の言葉で説明できるか確かめる（答えはこのノートに書いてある）。

- [ ] スレッドと async タスクの違い。それぞれ、どんな処理に向いているか。async にすると速くなるのはどんな場合か
- [ ] 「タスクは `.await` の所でしか切り替わらない」から導かれることを 2 つ
- [ ] JS の `async function` と Rust の `async fn` で、呼んだ瞬間に起きることの違い
- [ ] `async fn f() -> T` を `impl Future` を使って書き直すと
- [ ] `Future::poll` が返す 2 つの値の意味。`Pending` を返すのに waker を起こさないと何が起きるか
- [ ] `#[tokio::main]` は何に展開されるか。なぜ `main` をそのまま async にできないのか
- [ ] `current_thread` と `multi_thread` の違い
- [ ] `.await` を 2 つ順番に書いたときと `join!` で書いたときの所要時間の違いと、その理由
- [ ] `join!` / `try_join!` / `select!` / `spawn` の使い分け。`join!` には `Send` や `'static` が要らないのはなぜか
- [ ] spawn したタスクの中で panic すると、どこに届くか
- [ ] `tokio::spawn` が `'static` を要求する理由。E0373 の直し方を 3 通り
- [ ] `Rc` を持ったまま `.await` すると spawn できない理由。エラーメッセージのどの行を読めば原因の変数が分かるか
- [ ] `std::sync::Mutex` と `tokio::sync::Mutex` の使い分け。std のガードを持ったまま `.await` できないのは、なぜ「ありがたい」のか
- [ ] async の中で `std::thread::sleep` すると何が起きるか。代わりに何を使うか。重い計算はどうするか
- [ ] Rust の future をキャンセルする方法。キャンセルされたとき、future が持っていた値はどうなるか
- [ ] キャンセル安全とは何か。「引いて、足す」の途中でキャンセルされると何が困るか
- [ ] `JoinHandle` を drop したときと `JoinSet` を drop したときの違い
- [ ] `Pin` が必要になる理由（自己参照）。`` `PhantomPinned` cannot be unpinned `` が出たときの直し方
- [ ] 型の違う async ブロックを 1 つの `Vec` に入れる方法
- [ ] `start_paused = true` のテストで、時間を正確に測れるのはなぜか
- [ ] `import_all` で最後に並べ替えている理由
- [ ] 台帳を `Arc<Mutex>` で持つ方法とアクターで持つ方法の違い。アクターで不変条件を守りやすいのはなぜか
- [ ] ステージ2 で「ドメインのロジックは同期、入出力だけ async」にする理由
