# 並行処理 — スレッド・共有状態・メッセージパッシング（P3 前半）

> マトリクスの P3（非同期・並行）のうち、**OS スレッドによる並行処理**を扱う。`async` / `.await` は扱わない（P3 後半で別ノートにする予定）。
> 前提: [`rust-smart-pointers.md`](rust-smart-pointers.md) §7（`Arc` / `Mutex` / `RwLock` と `Send` / `Sync` の表）、[`rust-closures.md`](rust-closures.md) §3（`move` クロージャ）、[`rust-traits-advanced.md`](rust-traits-advanced.md) §4（auto trait）。ここでは表や基本の書き方は繰り返さず、**なぜそうなるのか**と**実際に使うときの形**を掘り下げる。
> サンプルコードは `exercises/concurrency/` にある。**テストできる部品（`src/lib.rs`）** と **章ごとのデモ（`src/main.rs`）** にファイルを分けてあり、`cargo run -p concurrency` でそのまま動く（テストは `cargo test -p concurrency`）。外部 crate は使わない。
> 出力例・エラーメッセージはすべて cargo 1.100.0 での実行結果。**スレッドの実行順は毎回変わる**ので、順番が揃って見える出力は並べ替えてから表示している。エラーになる例はコメントアウトしてあるので、外してエラーメッセージを実際に読むこと。
> マトリクス（`rust-3layer-matrix.md`）の P3 には**このファイルを写さず**、自分の言葉で書くこと。

---

## 目次

0. [前提: Rust が防ぐもの、防がないもの](#0-前提-rust-が防ぐもの防がないもの)
1. [`thread::spawn` と `JoinHandle`](#1-threadspawn-と-joinhandle)
2. [`thread::scope` — 借用のままスレッドに渡す](#2-threadscope--借用のままスレッドに渡す)
3. [`Send` と `Sync` をもう一段深く](#3-send-と-sync-をもう一段深く)
4. [共有状態: `Mutex` / `RwLock`](#4-共有状態-mutex--rwlock)
5. [メッセージパッシング: `mpsc`](#5-メッセージパッシング-mpsc)
6. [アトミック型と `Ordering`](#6-アトミック型と-ordering)
7. [待ち合わせと初期化: `Condvar` / `Barrier` / `OnceLock` / `LazyLock`](#7-待ち合わせと初期化-condvar--barrier--oncelock--lazylock)
8. [データ並列: `chunks` + `scope`](#8-データ並列-chunks--scope)
9. [よくあるコンパイルエラーと直し方](#9-よくあるコンパイルエラーと直し方)
10. [設計の指針とステージ2 のスケッチ](#10-設計の指針とステージ2-のスケッチ)
11. [理解度チェック](#11-理解度チェック)

---

## 0. 前提: Rust が防ぐもの、防がないもの

Rust の並行処理は "fearless concurrency"（怖くない並行処理）と呼ばれる。ただし、**怖くなくなるのはデータ競合だけ**で、並行処理のバグがすべて消えるわけではない。

| バグの種類 | 内容 | Rust で |
|---|---|---|
| **データ競合**（data race） | 複数のスレッドが同じメモリに同時にアクセスし、少なくとも 1 つが書き込みで、同期していない | **コンパイルエラー**（`unsafe` を使わない限り起きない） |
| **競合状態**（race condition） | 実行のタイミングによって結果が変わる（ロジックの問題） | 防げない |
| **デッドロック** | 互いに相手が持っているロックを待ち、止まる | 防げない |
| **リーク** | `Arc` の循環参照、join されないスレッド | 防げない（リークは安全とされている） |

データ競合は**未定義動作**で、どんな結果になっても文句を言えない種類のバグ。Rust はこれを型（`Send` / `Sync`）と借用規則（`&mut` は 1 つだけ）で締め出す。仕組みは単純で、**「共有するなら変更しない、変更するなら共有しない」という借用規則をスレッドの間にも当てはめている**だけ。共有しつつ変更したいときは `Mutex` やアトミック型のように、同期の仕組みを持つ型を通すしかない。

競合状態はデータ競合が無くても起きる。`c0_lost_update` は、アトミック型（データ競合は起きない）で「読んで、+1 して、書く」を 2 つの操作に分けた例:

```rust
let v = racy.load(Ordering::Relaxed);
racy.store(v + 1, Ordering::Relaxed);     // 間に他のスレッドが割り込むと、その +1 が消える
correct.fetch_add(1, Ordering::Relaxed);  // 読み・足し・書きを 1 つの操作で行う
```

```
load+store: 252826 (400000 より少ない: true)
fetch_add : 400000
```

4 スレッドが 10 万回ずつ足したのに、`load` + `store` では 4 割近く消えた（数は毎回変わる）。**コンパイルが通っても、操作の単位を間違えれば結果は壊れる**。この「操作の単位」をどう取るかが、Rust でも並行処理の設計の中心になる。

> JS との違い: JS（ブラウザ・Node.js）のメインスレッドは 1 本で、Worker 同士はメモリを共有しない（`SharedArrayBuffer` を使わない限り）。そのためデータ競合はほぼ起きない。Rust はメモリを共有するスレッドを普通に使い、その安全性を型で保証する。

---

## 1. `thread::spawn` と `JoinHandle`

### スレッドを立てて、結果を受け取る

```rust
let handle: thread::JoinHandle<u64> = thread::spawn(|| (1..=10).sum());
let sum = handle.join().unwrap();   // スレッドの終了を待ち、戻り値を受け取る
```

- `spawn` は OS スレッドを 1 本作り、クロージャをそこで実行する
- 戻り値は `JoinHandle<T>`。`T` はクロージャの戻り値の型
- `join()` はスレッドの終了を待ち、`Result<T, _>` を返す（`Err` になるのはスレッドが panic したとき。後述）
- **`JoinHandle` を join せずに捨てても、スレッドは止まらない**（切り離されて走り続ける）。ただし `main` が終わるとプロセスごと終わるので、途中で打ち切られる

複数のスレッドを立てるときは、まず全部 `spawn` してから、まとめて `join` する。`spawn` してすぐ `join` すると、1 本ずつ順番に走るだけになる:

```rust
let handles: Vec<_> = (1..=3).map(|n| thread::spawn(move || n * n)).collect();
let squares: Vec<u64> = handles.into_iter().map(|h| h.join().unwrap()).collect();
// [1, 4, 9]   ← join した順（= spawn した順）に並ぶ
```

`collect()` で一度 `Vec` にするのが大事。`map(spawn).map(join)` と 1 本のイテレータでつなぐと、遅延評価のせいで「1 つ spawn して join、次を spawn して join……」と逐次になる。

### `move` と `'static` が必要な理由

`spawn` のシグネチャ（抜粋）:

```rust
pub fn spawn<F, T>(f: F) -> JoinHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
```

`F: 'static` は「**クロージャが借用している値は、プログラムの終わりまで生きていなければならない**」という意味。`spawn` したスレッドは、呼び出し元の関数より長く生きるかもしれない（join されないかもしれない）。だから、呼び出し元のローカル変数を借用したまま渡すことはできない:

```rust
let names = [String::from("現金"), String::from("売上")];
let h = thread::spawn(|| names.len());
```

```
error[E0373]: closure may outlive the current function, but it borrows `names`, which is owned by the current function
    |
123 |     let h = thread::spawn(|| names.len());
    |                           ^^ ----- `names` is borrowed here
    |                           |
    |                           may outlive borrowed value `names`
    |
note: function requires argument type to outlive `'static`
help: to force the closure to take ownership of `names` (and any other referenced variables), use the `move` keyword
```

直し方は 4 通り:

| 方法 | 書き方 | 向いている場面 |
|---|---|---|
| 所有権ごと渡す | `thread::spawn(move \|\| names.len())` | スレッドに渡したら、手元ではもう使わない |
| 複製を渡す | `let c = names.clone(); spawn(move \|\| c.len())` | 小さい値で、手元でも使い続ける |
| 共有する | `let a = Arc::clone(&shared); spawn(move \|\| ...)` | 大きい値を複数のスレッドで読む |
| スコープを切る | `thread::scope(\|s\| s.spawn(\|\| names.len()))` | スレッドがこの関数の中で終わる（2 章） |

`move` で渡したあとに使うと、普通の所有権エラー（E0382）になる。

**`move` しても参照は参照のまま**（`rust-closures.md` §3）。参照を `move` しても、参照先が `'static` でなければ通らない:

```rust
let local = vec![1, 2, 3];
let r = &local;
thread::spawn(move || r.len());
```

```
error[E0597]: `local` does not live long enough
    |
143 |     let local = vec![1, 2, 3];
    |         ----- binding `local` declared here
144 |     let r = &local;
    |             ^^^^^^ borrowed value does not live long enough
146 |     thread::spawn(move || r.len());
    |     ------------------------------ argument requires that `local` is borrowed for `'static`
...
154 | }
    | - `local` dropped here while still borrowed
```

`static` 変数への参照（`&'static`）なら渡せる。

### `join` で panic を受け取る

スレッドの中で起きた panic は、**そのスレッドだけを止める**。呼び出し元には `join()` の `Err` として届く:

```rust
let h = thread::spawn(|| {
    let v: Vec<i32> = Vec::new();
    v[0]   // 範囲外アクセスで panic
});
match h.join() {
    Ok(v) => println!("値: {v}"),
    Err(payload) => { /* payload: Box<dyn Any + Send> */ }
}
```

```
thread '<unnamed>' (310) panicked at exercises/concurrency/src/main.rs:160:10:
index out of bounds: the len is 0 but the index is 0
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
スレッドが panic した: index out of bounds: the len is 0 but the index is 0
```

- 上の 3 行は panic したときに stderr に出るメッセージ、最後の 1 行は `Err` を受け取った側が表示したもの
- `payload` の中身は panic のメッセージで、`panic!("固定文字列")` なら `&'static str`、`format!` 付きや範囲外アクセスなら `String`。`downcast_ref` で両方を試す（`main.rs` の `c1_panic`）
- `join().unwrap()` と書くと、子スレッドの panic を親スレッドの panic として伝える。学習用のコードや「子が panic したら全体を止めたい」ときはこれで十分
- `Cargo.toml` で `panic = "abort"` にしていると、panic した時点でプロセスごと終わり、`join` で受け取ることはできない（`rust-error-handling-advanced.md` 参照）

### `thread::Builder` — 名前とスタックサイズ

```rust
let h = thread::Builder::new()
    .name("集計係".into())                // panic のメッセージやデバッガに出る
    .stack_size(4 * 1024 * 1024)          // 深い再帰をするなら（既定は 2 MiB）
    .spawn(|| thread::current().name().map(String::from))
    .expect("スレッドを作れなかった");     // spawn と違い、作成失敗を Result で返す
```

`thread::available_parallelism()` は、そのマシンで同時に走らせられるスレッド数の目安を返す（環境によって変わるので、サンプルでは値そのものは表示していない）。CPU を使う処理のスレッド数を決めるときに使う。

---

## 2. `thread::scope` — 借用のままスレッドに渡す

### スコープを抜ける前に必ず join される

`spawn` に `'static` が必要なのは「スレッドがいつ終わるかわからない」から。逆に、**終わるタイミングが決まっていれば借用で渡せる**。それが `thread::scope`（Rust 1.63 で安定化）:

```rust
let entries = [1_000_i64, -1_000, 300, -300];
let mut log = Vec::new();

thread::scope(|s| {
    s.spawn(|| {
        let debit: i64 = entries.iter().filter(|&&x| x > 0).sum();
        println!("借方合計: {debit}");
    });
    s.spawn(|| {
        let credit: i64 = entries.iter().filter(|&&x| x < 0).sum();
        println!("貸方合計: {credit}");
    });
    s.spawn(|| log.push("集計した"));   // &mut も 1 つのスレッドにだけなら渡せる
});                                      // ← ここで 3 つのスレッドすべてを待つ

println!("{} 件 / {log:?}", entries.len());   // スコープの後で、どちらも普通に使える
```

```
借方合計: 1300
貸方合計: -1300
スコープの後で entries も log も使える: 4 件 / ["集計した"]
```

（借方と貸方の行の順番は入れ替わることがある）

- `scope` のクロージャが返る時点で、中で `spawn` したスレッドがすべて join される。だから借用は `scope` の外の変数より先に必ず終わり、借用検査が成り立つ
- `move` も `Arc` も要らない。**スレッドがその関数の中で終わるなら、まず `scope` を考える**
- 借用規則はそのまま効く。同じ変数を 2 つのスレッドで `&mut` 借用しようとすると、普通の E0499 になる:

```
error[E0499]: cannot borrow `log` as mutable more than once at a time
    |
209 |         s.spawn(|| log.push("集計した"));
    |         --------------------------------
    |         |       |  |
    |         |       |  first borrow occurs due to use of `log` in closure
    |         |       first mutable borrow occurs here
    |         argument requires that `log` is borrowed for `'1`
...
213 |         s.spawn(|| log.push("もう一度"));
    |                 ^^ --- second borrow occurs due to use of `log` in closure
    |                 |
    |                 second mutable borrow occurs here
```

スコープの中で、自分で join しなかったスレッドが panic した場合、`scope` は全スレッドを待ったあとで panic する（panic を握りつぶさない）。自分で `join()` したスレッドの panic は、その `Err` として受け取れる。

### 重ならない `&mut` に分けて並列に書き換える

1 つの `Vec` を複数のスレッドで書き換えたいなら、**重ならない部分に分けて、それぞれの `&mut` を渡す**。`split_at_mut` や `chunks_mut` が、コンパイラに「重ならない」ことを伝える道具になる:

```rust
let mut amounts = vec![100, 200, 300, 400];
let (left, right) = amounts.split_at_mut(2);
thread::scope(|s| {
    s.spawn(|| left.iter_mut().for_each(|x| *x *= 2));
    s.spawn(|| right.iter_mut().for_each(|x| *x *= 10));
});
// [200, 400, 3000, 4000]
```

ロックもアトミック型も使っていないのに、データ競合が起きないことをコンパイラが確かめている。これが「共有するなら変更しない、変更するなら共有しない」の分かりやすい例。

### スコープから値を返す

`scope` はクロージャの戻り値をそのまま返す。スコープ内の `spawn` が返す `ScopedJoinHandle` を join すれば、各スレッドの結果も取れる:

```rust
let total = thread::scope(|s| {
    let a = s.spawn(|| amounts[..2].iter().sum::<i32>());
    let b = s.spawn(|| amounts[2..].iter().sum::<i32>());
    a.join().unwrap() + b.join().unwrap()
});
// 7600
```

8 章の `parallel_map_reduce` はこの形を一般化したもの。

---

## 3. `Send` と `Sync` をもう一段深く

### 定義をもう一度

- **`T: Send`**: `T` の値を別のスレッドに**渡して**よい（所有権を移してよい）
- **`T: Sync`**: `&T` を複数のスレッドで**同時に持って**よい
- 両者の関係: **`T: Sync` ⇔ `&T: Send`**。「共有してよい」は「共有参照を他のスレッドに渡してよい」と同じこと

どちらも auto trait（`rust-traits-advanced.md` §4）で、フィールドがすべて `Send` / `Sync` なら自動的に実装される。`spawn` の境界 `F: Send` は、「クロージャがキャプチャしたものがすべて `Send`」であることを要求する。`&x` をキャプチャしていれば `&X: Send`、つまり `X: Sync` が要る。

### 「送れない」「共有できない」の理由を型ごとに

覚えるより、**なぜ駄目なのか**を言えるようにする:

| 型 | `Send` | `Sync` | 理由 |
|---|---|---|---|
| `Rc<T>` | ✗ | ✗ | 参照カウントの増減がアトミックでない。2 つのスレッドが同時に `clone` / `drop` するとカウントが壊れる。渡すだけでも、手元に残った `Rc` と同時に触られうるので `Send` でもない |
| `Cell<T>` / `RefCell<T>` | ✓（`T: Send` なら） | ✗ | 中身を `&self` で書き換えられる。1 つのスレッドに丸ごと渡すのは問題ないが、`&Cell` を共有すると同時に書き換えられる |
| `MutexGuard<'_, T>` | ✗ | ✓（`T: Sync` なら） | OS によっては「ロックを取ったスレッドが解放しなければならない」。別のスレッドで drop されると困るので `Send` ではない |
| `*const T` / `*mut T` | ✗ | ✗ | 生ポインタは何の保証もしないので、念のため両方外してある |
| `Arc<T>` | `T: Send + Sync` なら | `T: Send + Sync` なら | カウントはアトミックだが、中身は複数のスレッドから `&T` で見られる（`Sync` が要る）し、最後に drop したスレッドで中身が drop される（`Send` が要る） |

`main.rs` の `c3_send_sync` では、`assert_send::<T>()` / `assert_sync::<T>()` という空の関数でこれを確かめている。コメントを外すと:

```
error[E0277]: `Cell<i32>` cannot be shared between threads safely
    |
254 |     assert_sync::<Cell<i32>>(); // ……共有はできない（Sync ではない）
    |                   ^^^^^^^^^ `Cell<i32>` cannot be shared between threads safely
    |
    = help: the trait `Sync` is not implemented for `Cell<i32>`
    = note: if you want to do aliasing and mutation between multiple threads, use `std::sync::RwLock` or `std::sync::atomic::AtomicI32` instead
```

```
error[E0277]: `std::sync::MutexGuard<'static, i32>` cannot be sent between threads safely
    |
257 |     assert_send::<std::sync::MutexGuard<'static, i32>>(); // ……別スレッドへは送れない
    |                   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ `std::sync::MutexGuard<'static, i32>` cannot be sent between threads safely
```

### エラーメッセージは「どこで、何が」要求されたかを辿る

実際のコードでは、`Send` でない型はクロージャの奥に埋もれている。エラーの `note:` を上から読めば、どの変数が原因かがわかる:

```rust
let rc = Rc::new(5);
thread::spawn(move || println!("{rc}"));
```

```
error[E0277]: `Rc<i32>` cannot be sent between threads safely
    |
262 |     thread::spawn(move || println!("{rc}"));
    |     ------------- -------^^^^^^^^^^^^^^^^^
    |     |             |
    |     |             `Rc<i32>` cannot be sent between threads safely
    |     |             within this `{closure@exercises/concurrency/src/main.rs:262:19: 262:26}`
    |     required by a bound introduced by this call
    |
    = help: within `{closure@...}`, the trait `Send` is not implemented for `Rc<i32>`
note: required because `rc` is used within this closure
note: required by a bound in `spawn`
```

読み方: 「`spawn` の境界（`F: Send`）が要求された → クロージャが `rc` を使っている → `Rc<i32>` が `Send` でない」。`thread::scope` で `&Cell` を渡そうとした場合も同じ形で、`= note: required for &Cell<i32> to implement Send` という 1 行が増える（`T: Sync` ⇔ `&T: Send` がそのまま出てくる）:

```
error[E0277]: `Cell<i32>` cannot be shared between threads safely
    |
280 |     thread::scope(|s| { s.spawn(|| hits.set(hits.get() + 1)); });
    |                           ----- ^^^^^^^^^^^^^^^^^^^^^^^^^^^ `Cell<i32>` cannot be shared between threads safely
    |
    = help: the trait `Sync` is not implemented for `Cell<i32>`
    = note: required for `&Cell<i32>` to implement `Send`
note: required because `hits` is used within this closure
note: required by a bound in `Scope::<'scope, 'env>::spawn`
```

`Arc<RefCell<T>>` も同じ理由で送れない（`= note: required for Arc<RefCell<i32>> to implement Send`）。`Arc` は「共有の所有」を与えるだけで、中身を同期してはくれない。

### シングルスレッド版とマルチスレッド版の対応

| シングルスレッド | マルチスレッド | 変わること |
|---|---|---|
| `Rc<T>` | `Arc<T>` | カウントの増減がアトミックになる（少し遅い） |
| `Cell<i32>` | `AtomicI32` | 読み書きが CPU のアトミック命令になる |
| `RefCell<T>` | `Mutex<T>` / `RwLock<T>` | 借用の衝突が panic ではなく「待つ」になる |
| `Rc<RefCell<T>>` | `Arc<Mutex<T>>` | 上の 2 つの組み合わせ |
| `OnceCell<T>` | `OnceLock<T>` | 初期化を 1 回だけにするために、待ち合わせが入る |

「まずシングルスレッド版で書き、スレッドに渡すときコンパイラに怒られたら右側に替える」で十分。最初から `Arc<Mutex<T>>` で書く必要はない。

---

## 4. 共有状態: `Mutex` / `RwLock`

### ロックはガードの寿命で決まる

`Mutex::lock()` は `MutexGuard` を返し、**ガードが drop されたときにロックが解放される**。だから「どこでロックが外れるか」は、ガードのスコープを見ればわかる:

```rust
// 1. 一時値: 文の終わりで drop → すぐ解放
ledger.lock().unwrap().push(n * 100);

// 2. 名前を付ける: スコープの終わりまでロックしたまま
{
    let mut guard = ledger.lock().unwrap();
    guard.sort();
    println!("並べ替えた記帳: {:?}", *guard);
}   // ここで解放

// 3. 途中で解放する
let guard = ledger.lock().unwrap();
let len = guard.len();
drop(guard);

// 4. 必要な分だけコピーして、計算はロックの外で
let snapshot: Vec<i64> = ledger.lock().unwrap().clone();
let total: i64 = snapshot.iter().sum();
```

**落とし穴: `match` の対象に書いた一時値は、`match` 全体の終わりまで生きる**。

```rust
match queue.lock().unwrap().pop_front() {   // ガードは match の終わりまで生きる
    Some(job) => run(job),                  // ← run の間ずっとロックしたまま
    None => {}
}

let job = queue.lock().unwrap().pop_front(); // ← ここで解放
if let Some(job) = job { run(job); }
```

`while let Some(job) = queue.lock().unwrap().pop_front() { ... }` も同じで、ループ本体の間ずっとロックしている（他のスレッドは仕事を取れない）。取り出しと処理は文を分ける。（2024 edition で `if let` の一時値は `else` の前に drop されるようになったが、`match` と `while let` の本体の間は変わらず生きている。）

### poisoning — panic した後の状態をどう扱うか

ロックを持ったスレッドが panic すると、その `Mutex` は **poisoned**（汚染された）状態になり、以降の `lock()` は `Err(PoisonError)` を返す。中身が「更新の途中」かもしれないことを知らせる仕組み:

```rust
let balance = Arc::new(Mutex::new(1_000_i64));
let h = { let balance = Arc::clone(&balance); thread::spawn(move || {
    let mut b = balance.lock().unwrap();
    *b -= 300;               // 半分だけ更新した状態で……
    panic!("途中で失敗");      // ……ロックを持ったまま panic
})};
let _ = h.join();

match balance.lock() {
    Ok(b) => println!("値: {}", *b),
    Err(poisoned) => {
        let b = poisoned.into_inner();   // 中身は取り出せる
        println!("PoisonError から取り出した値: {}（更新途中かもしれない）", *b);
    }
}
balance.clear_poison();                  // 確かめて直したら、毒を消せる
```

```
thread '<unnamed>' (324) panicked at exercises/concurrency/src/main.rs:338:13:
途中で失敗
poisoned: true
PoisonError から取り出した値: 700（更新途中かもしれない）
clear_poison 後: poisoned = false
```

扱い方の目安:

- **`lock().unwrap()` で十分なことが多い**。他のスレッドが panic した = もうプログラムがおかしい、として連鎖的に止める
- 中身が「途中の状態でも壊れない」（カウンタ、ログのバッファなど）なら `lock().unwrap_or_else(PoisonError::into_inner)` で無視してよい
- 仕訳のように「途中の状態 = 貸借が合わない」データなら、poisoned を検出して処理を止めるのが正しい

### `RwLock` — 読む人は何人でも、書く人は 1 人

```rust
let rates = RwLock::new(HashMap::from([("USD", 150), ("EUR", 160)]));
let r = rates.read().unwrap();      // 共有ロック。何本でも同時に取れる
rates.write().unwrap().insert(...); // 排他ロック。読んでいる人がいなくなるまで待つ
```

`RwLock` は「読むのが圧倒的に多く、1 回の読み取りが長い」ときに効く。1 回の読み書きが短いなら `Mutex` と変わらないか、むしろ遅い（`rust-smart-pointers.md` §7）。また、読む人が絶えないと書く人がずっと待たされることがある（どちらを優先するかは OS 次第）。

### デッドロック — ロックは同じ順番で取る

2 つのロックを同時に取る処理が、逆の順番で同時に走ると止まる:

```
スレッド1: A をロック → B を待つ
スレッド2: B をロック → A を待つ        ← 互いに相手を待ち、永遠に進まない
```

`lib.rs` の `Accounts::transfer` は、**常に添字の小さい口座から先にロックする**ことでこれを避けている:

```rust
let (first, second) = if from < to { (from, to) } else { (to, from) };
let mut a = self.balances[first].lock().unwrap();
let mut b = self.balances[second].lock().unwrap();
let (src, dst) = if from < to { (&mut *a, &mut *b) } else { (&mut *b, &mut *a) };
```

`c4_lock_order` では、0→1 の振替と 1→0 の振替を 1 万回ずつ同時に流しても止まらない:

```
振替後の残高: [10000, 10000] 合計 20000
残高不足: Err(Insufficient { balance: 10000, amount: 1000000 })
```

デッドロックを避ける基本:

1. **ロックは 1 つで済むなら 1 つにする**（データをまとめて 1 つの `Mutex` に入れる）。粒度を細かくすると速くなりうるが、デッドロックの危険が増える
2. 複数取るなら、**全員が同じ順番で取る**（ID 順・アドレス順など）
3. **ロックを持ったまま、他のロックを取りうる関数を呼ばない**（コールバック、trait オブジェクトのメソッドなど、中で何をするかわからないもの）
4. 同じスレッドで同じ `Mutex` を 2 回ロックしない（標準の `Mutex` は再入可能ではない）

### `snapshot` の合計は正しいとは限らない

`Accounts::snapshot` は口座を 1 つずつロックして読む。振替が走っている最中に呼ぶと、「0 番は振替前、1 番は振替後」を読んで合計がずれることがある（データ競合ではなく競合状態）。**複数の値の整合性を保ちたいなら、それらを 1 つのロックの中に入れる**か、全部のロックを同じ順番で取ってから読む。ステージ2 で「残高の合計は常にゼロ」のような不変条件を守るときに、この考え方がそのまま要る。

---

## 5. メッセージパッシング: `mpsc`

> "Do not communicate by sharing memory; instead, share memory by communicating."（Go のことわざ。Rust の公式ガイドでも引用されている）

ロックで共有する代わりに、**値をチャネルで送って所有権ごと渡す**やり方。送った値は送り手の手元から消えるので、共有がそもそも起きない。

### 複数の送り手、1 つの受け手

`mpsc` は multiple producer, single consumer の略:

```rust
let (tx, rx) = mpsc::channel::<String>();

for id in 1..=3 {
    let tx = tx.clone();                       // 送信側は clone して増やせる
    thread::spawn(move || {
        tx.send(format!("worker {id} の報告")).unwrap();
    });                                        // スレッドの終わりで tx の clone が drop される
}
drop(tx);                                      // ← 元の tx も捨てる

let reports: Vec<String> = rx.iter().collect(); // すべての Sender が drop されると終わる
```

- `rx.iter()`（または `for msg in rx`）は、**すべての `Sender` が drop されると終わる**
- **`drop(tx)` を忘れると、受信側は永遠に待つ**。`main` が持っている元の `tx` も「まだ誰かが送るかもしれない」とみなされるため。チャネルでいちばんよくはまる所
- 届く順番は、送り手が複数なら実行ごとに変わる。1 つの送り手からなら送った順に届く
- `send` が `Err` を返すのは、受け手（`Receiver`）がもう drop されているとき。`recv` が `Err` を返すのは、送り手が全部 drop されてチャネルが空のとき

### 有界チャネルと背圧

`mpsc::channel()` は容量が無制限で、`send` は決して待たない。受け手が遅いと、メモリにどんどん溜まる。`sync_channel(n)` は容量 `n` の有界チャネルで、**満杯なら `send` が待たされる**:

```rust
let (tx, rx) = mpsc::sync_channel::<u32>(2);
let producer = thread::spawn(move || {
    for n in 1..=5 {
        tx.send(n).unwrap();   // 受信側が遅いと、ここで待つ
    }
});
thread::sleep(Duration::from_millis(50));
let received: Vec<u32> = rx.iter().collect();   // [1, 2, 3, 4, 5]
```

これを**背圧**（backpressure）と呼ぶ。速い送り手が遅い受け手に合わせて自動的に減速する。ファイルを読むスレッドと集計するスレッドをつなぐような場面では、有界チャネルにしておくとメモリ使用量に上限ができる。`sync_channel(0)` は容量ゼロで、送り手と受け手が出会うまで両方待つ（ランデブー）。

待たない受信:

```rust
rx.try_recv()                              // 空なら Err(Empty)、切断なら Err(Disconnected)
rx.recv_timeout(Duration::from_secs(1))    // 時間切れなら Err(Timeout)
```

### 結果を送り返して、順番を戻す

worker に仕事を配り、結果をチャネルで集める形はよく使う。**届く順番は保証されないので、番号を付けて送り、受け側で並べ直す**:

```rust
let (tx, rx) = mpsc::channel();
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
```

```
  input[0] = "10" -> Ok(10)
  input[1] = "20" -> Ok(20)
  input[2] = "x" -> Err("invalid digit found in string")
  input[3] = "40" -> Ok(40)
```

エラーも値として送れる。worker の中で `unwrap` して panic させるより、`Result` ごと送り返して受け側で判断するほうが扱いやすい。

### チャネルと共有状態の使い分け

| 状況 | 向いているもの |
|---|---|
| 仕事を流れ作業でつなぐ（読む → 変換 → 集計） | チャネル |
| 結果を集める、イベントを通知する | チャネル |
| 多くのスレッドが同じデータを読み書きする（キャッシュ、設定、カウンタ） | `Mutex` / `RwLock` / アトミック型 |
| 1 つのデータ構造に対する、まとまった更新 | `Mutex` |

標準の `mpsc` は受け手が 1 つだけ。**複数の worker が 1 つのキューから仕事を取り合う**形（multi consumer）は、7 章の `JobQueue`（`Mutex` + `Condvar`）で作るか、外部 crate の `crossbeam-channel` を使う。

---

## 6. アトミック型と `Ordering`

### ロックの無い共有変数

`AtomicBool` / `AtomicI32` / `AtomicU64` / `AtomicUsize` / `AtomicPtr` などは、**1 回の読み書きや「読んで変えて書く」を、他のスレッドから割り込まれない 1 つの操作で行う**型。`&self` で書き換えられ、`Sync` なので、`static` に置いたり、`&` で複数のスレッドに渡したりできる:

```rust
pub struct HitCounter { hits: AtomicU64 }

impl HitCounter {
    pub const fn new() -> Self { HitCounter { hits: AtomicU64::new(0) } }
    pub fn hit(&self) -> u64 { self.hits.fetch_add(1, Ordering::Relaxed) }   // 増やす前の値を返す
    pub fn get(&self) -> u64 { self.hits.load(Ordering::Relaxed) }
}

static REQUESTS: HitCounter = HitCounter::new();   // const fn なので static に置ける
```

主な操作:

| 操作 | 内容 |
|---|---|
| `load` / `store` | 読む / 書く |
| `fetch_add` / `fetch_sub` / `fetch_and` / `fetch_or` / `fetch_max` / `fetch_min` | 読んで変えて書く。戻り値は**変える前**の値 |
| `swap` | 書いて、前の値を返す |
| `compare_exchange(current, new, ..)` | 今の値が `current` なら `new` に替える。替えられたら `Ok(前の値)`、違ったら `Err(今の値)` |
| `try_update(.., f)` | `compare_exchange` のループを包んだもの。`f` が `None` を返すと更新しない（1.100 では旧名の `fetch_update` が非推奨になっている） |

0 章の lost update は、`load` + `store` という**2 つの操作に分けた**せいで起きた。複合的な更新は `fetch_*` か `compare_exchange` で 1 つの操作にする:

```rust
max_amount.fetch_max(a, Ordering::Relaxed);   // 最大値の更新

let take = |n: u64| stock.try_update(Ordering::AcqRel, Ordering::Acquire, |cur| cur.checked_sub(n));
take(2);   // Ok(3)   ← 在庫 3 から 2 取れた（戻り値は更新前の値）
take(2);   // Err(1)  ← 在庫 1 からは取れない（今の値を返す）
```

アトミック型が扱えるのは**整数・真偽値・ポインタ 1 つ分だけ**。「2 つの値をまとめて更新する」必要が出たら、素直に `Mutex` にする。

### `Ordering` — 他のメモリ操作との前後関係

アトミック操作のたびに渡す `Ordering` は、「**このアトミック操作の前後にある、普通のメモリ操作の順番をどこまで守るか**」を指定する。CPU とコンパイラは速くするために命令の順番を入れ替えるので、他のスレッドからは「書いた順番」どおりに見えるとは限らない。

入門として押さえるのは 3 つ:

| `Ordering` | 保証 | 使いどころ |
|---|---|---|
| `Relaxed` | その変数への操作がアトミックであることだけ。他の変数との順番は保証しない | カウンタ、統計、ID の払い出し |
| `Release`（書く側）+ `Acquire`（読む側） | Release で書いた値を Acquire で読んだら、**Release より前の書き込みがすべて見える** | 「データを用意してから旗を立てる」 |
| `SeqCst` | すべての `SeqCst` 操作に、全スレッドで共通の 1 つの順番がある | 迷ったときの安全側。いちばん遅い |

`c6_publish` は Release / Acquire の典型:

```rust
// 書く側
data.store(42, Ordering::Relaxed);
ready.store(true, Ordering::Release);     // ← これより前の書き込みを「公開」する

// 読む側
while !ready.load(Ordering::Acquire) {    // ← true を見たら……
    std::hint::spin_loop();
}
data.load(Ordering::Relaxed)              // ……42 が見えることが保証される
```

`ready` を両方 `Relaxed` にすると、「`ready` は `true` なのに `data` はまだ 0」が見える可能性がある（x86 では起きにくいが、ARM では起きうる。起きにくいだけで、保証はされない）。

正直なところ、**アトミック型と `Ordering` を自分で組み合わせて同期を作るのは難しい**。ここで覚えることは次の 3 つで十分:

1. **カウンタや統計だけなら `Relaxed`**
2. **「旗を立てて、別のデータを渡す」なら Release / Acquire**
3. **それ以上の同期が欲しくなったら、`Mutex` / チャネル / `OnceLock` を使う**（中で正しい `Ordering` を使ってくれている）

もっと知りたくなったら Mara Bos『Rust Atomics and Locks』（オンラインで無料公開）が定番。

---

## 7. 待ち合わせと初期化: `Condvar` / `Barrier` / `OnceLock` / `LazyLock`

### `Condvar` — 条件が満たされるまで眠る

「キューに仕事が来るまで待つ」を `loop { if let Some(..) = queue.lock()... }` と書くと、**空の間も CPU を使い続ける**（ビジーループ）。`Condvar`（条件変数）は、条件が満たされるまでスレッドを眠らせ、誰かが `notify` したら起こす。`Mutex` と組にして使う。

`lib.rs` の `JobQueue<T>` は、複数の worker が 1 つのキューから仕事を取り合う形:

```rust
pub struct JobQueue<T> {
    state: Mutex<QueueState<T>>,   // items: VecDeque<T>, closed: bool
    ready: Condvar,
}

impl<T> JobQueue<T> {
    pub fn push(&self, item: T) {
        self.state.lock().unwrap().items.push_back(item);
        self.ready.notify_one();   // 眠っている worker を 1 つ起こす
    }

    pub fn close(&self) {
        self.state.lock().unwrap().closed = true;
        self.ready.notify_all();   // 全員起こして、終わりを知らせる
    }

    pub fn pop(&self) -> Option<T> {
        let guard = self.state.lock().unwrap();
        let mut state = self
            .ready
            .wait_while(guard, |s| s.items.is_empty() && !s.closed)   // 条件が true の間眠る
            .unwrap();
        state.items.pop_front()    // 閉じられて空なら None
    }
}
```

`wait_while` がしていること:

1. 条件を確かめる。false ならすぐ戻る
2. true なら、**ロックを外してから**眠る（眠っている間に他のスレッドが `push` できるように）
3. 起こされたら**ロックを取り直して**、もう一度条件を確かめる

3 で確かめ直すのは、**理由もなく起きることがある**（spurious wakeup）のと、起こされてからロックを取るまでの間に別の worker が仕事を取っていくことがあるから。`wait()` を素で使うなら必ず `while` ループで包む。`wait_while` はそれを済ませてくれる。

使う側:

```rust
thread::scope(|s| {
    for w in 0..3 {
        s.spawn(move || {
            while let Some(job) = queue.pop() {   // pop は文の中で完結しているので、処理中はロックしていない
                processed.lock().unwrap().push((job, w));
            }
        });
    }
    for job in 1..=6 { queue.push(job); }
    queue.close();     // これが無いと worker は永遠に待ち続け、scope も終わらない
});
// JobQueue で処理された仕事: [1, 2, 3, 4, 5, 6]（どの worker が取ったかは毎回変わる）
```

`close` の役割は、チャネルの「`Sender` を全部 drop する」と同じ。**待つ側には、待つのをやめる合図が必ず要る**。

### `Barrier` — 全員そろうまで待つ

```rust
let barrier = Barrier::new(3);
// 各スレッドで
phase1.lock().unwrap().push(id);
let leader = barrier.wait().is_leader();   // 3 人目が来るまで、全員ここで止まる
// ここに来た時点で、全員のフェーズ 1 が終わっている
```

```
Barrier 後に見えたフェーズ1 の件数: [3, 3, 3] / leader は 1 人
```

「全員がフェーズ 1 を終えてからフェーズ 2 に進む」ような、足並みを揃える処理に使う。`is_leader()` はちょうど 1 つのスレッドだけで `true` になるので、「まとめ役の処理を 1 回だけする」のに使える。

### `OnceLock` / `LazyLock` — 1 回だけ初期化する

```rust
// 最初に触ったときに 1 回だけ初期化される
static CHART_OF_ACCOUNTS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    println!("  （勘定科目表を初期化）");
    vec!["現金", "売上", "仕入"]
});

// 何を入れるかを実行時に決めたいとき
static CONFIG: OnceLock<String> = OnceLock::new();
```

3 つのスレッドが同時に `CHART_OF_ACCOUNTS` に触っても、初期化のメッセージは 1 回しか出ない。`OnceLock::set` は最初の 1 回だけ成功し、2 回目以降は渡した値を `Err` で返す:

```
  （勘定科目表を初期化）
LazyLock: ["現金", "売上", "仕入"]
OnceLock: Some("fiscal_year=2026")
2 回目の set: Err("other")
```

- 初期化の中身がコードで決まっているなら `LazyLock`、起動時の引数や設定ファイルで決まるなら `OnceLock`（`main` で `set` して、あとは `get` で読む）
- どちらも以前は `lazy_static` / `once_cell` という外部 crate が必要だったが、今は標準ライブラリにある（`OnceLock` は 1.70、`LazyLock` は 1.80 で安定化）
- 初期化した後に**書き換えたい**なら、`LazyLock<Mutex<T>>` のように中に同期の型を入れる

---

## 8. データ並列: `chunks` + `scope`

### 手作りの並列 map-reduce

「大きな配列を塊に分けて、塊ごとに別のスレッドで計算し、最後にまとめる」は、2 章の `scope` だけで書ける。`lib.rs` の `parallel_map_reduce`:

```rust
pub fn parallel_map_reduce<T, R, M, F>(xs: &[T], threads: usize, map: M, reduce: F, init: R) -> R
where
    T: Sync,                 // xs を複数のスレッドから &T で読む
    R: Send,                 // 各スレッドの結果を呼び出し元に返す
    M: Fn(&[T]) -> R + Sync, // map を複数のスレッドから同時に呼ぶ
    F: Fn(R, R) -> R,        // reduce は呼び出し元のスレッドだけで呼ぶ → Send も Sync も不要
{
    if xs.is_empty() {
        return init;
    }
    let chunk_size = xs.len().div_ceil(threads.max(1));
    let map = &map;

    thread::scope(|s| {
        let handles: Vec<_> = xs
            .chunks(chunk_size)
            .map(|chunk| s.spawn(move || map(chunk)))
            .collect();      // ← 先に全部 spawn する（1 章）
        handles.into_iter().map(|h| h.join().unwrap()).fold(init, &reduce)
    })
}
```

読みどころ:

- **境界はそれぞれ「どこで、何を、どう使うか」から決まっている**。`T: Sync` は「塊を `&[T]` で複数のスレッドに見せる」から、`M: Sync` は「`&map` を複数のスレッドに渡す」から。`reduce` は呼び出し元のスレッドでしか呼ばないので、何も要らない
- `let map = &map;` としてから `move` クロージャに渡している。`move` で `map` そのものを渡そうとすると、最初のスレッドに所有権が移ってしまう。**参照を `move` する**ことで、全スレッドが同じ `map` を借りる
- `chunks` は塊の順番を保つので、`reduce` も塊の順に呼ばれる。`map_reduce_keeps_chunk_order` テストは、文字列の連結（順番で結果が変わる）でこれを確かめている
- `div_ceil` は切り上げの割り算。`threads` が要素数より多くても、空の塊はできない

使う側:

```rust
parallel_sum(&xs, 4)   // = parallel_map_reduce(xs, 4, |c| c.iter().sum(), |a, b| a + b, 0)
```

```
parallel_sum(4 スレッド): 500000500000
逐次の sum             : 500000500000
```

`map` と `reduce` を差し替えれば、単語カウントや試算表（10 章）にもそのまま使える。

### 並列化で速くなるとは限らない

- スレッドを 1 本作るのには、数十マイクロ秒程度のコストがかかる。**1 つの塊の計算がそれより十分重くなければ、逐次のほうが速い**。100 万要素の足し算くらいだと、逐次の `sum` と大差ないか負けることもある
- `Mutex` を 1 つ用意して全スレッドがそこに書き込むと、ロックの取り合いで逐次より遅くなることがある。**スレッドごとに手元で集計し、最後に 1 回だけまとめる**（map-reduce の形）が基本
- 速くなったかどうかは**計測して確かめる**。`cargo run --release` で測ること（デバッグビルドは最適化されないので、比べても意味が無い）

### 実務では rayon

実際のコードでは、外部 crate の **rayon** を使うのが定番。イテレータの `iter()` を `par_iter()` に替えるだけで並列になり、塊の分け方やスレッドの使い回し（スレッドプール）を自動でやってくれる:

```rust
use rayon::prelude::*;
let total: i64 = xs.par_iter().sum();
let balances = entries.par_iter().fold(BTreeMap::new, add_entry).reduce(BTreeMap::new, merge);
```

このノートで手作りしたのは、rayon がしていることの骨組み（分割・`Send` / `Sync` の境界・結果のまとめ方）を理解するため。境界の付き方は rayon でも同じなので、エラーメッセージは同じように読める。

---

## 9. よくあるコンパイルエラーと直し方

| エラー | よくある原因 | 直し方 |
|---|---|---|
| E0373 `closure may outlive the current function, but it borrows ...` | `spawn` にローカル変数を借用したまま渡した | `move` を付ける / `clone` してから渡す / `thread::scope` にする |
| E0597 `... does not live long enough` + `argument requires that ... is borrowed for 'static` | 参照を `move` で `spawn` に渡した（参照先が `'static` でない） | 参照ではなく値か `Arc` を渡す / `thread::scope` にする |
| E0382 `borrow of moved value` | `move` でスレッドに渡した変数を、手元でも使った | 渡す前に `clone` / `Arc::clone` する |
| E0277 `` `Rc<T>` cannot be sent between threads safely `` | `Rc` をスレッドに渡した | `Arc` に替える |
| E0277 `` `Cell<T>` / `RefCell<T>` cannot be shared between threads safely `` | `&Cell` / `Arc<RefCell>` を複数のスレッドで使った | アトミック型 / `Mutex` / `RwLock` に替える |
| E0277 `` `MutexGuard<..>` cannot be sent between threads safely `` | ガードを別のスレッドに渡した、または future が `.await` をまたいでガードを持っている | ガードは取ったスレッドの中で使い切る。`.await` の前に drop する |
| E0499 `cannot borrow ... as mutable more than once` | `scope` で同じ変数を 2 つのスレッドから `&mut` で使った | `split_at_mut` / `chunks_mut` で分ける / `Mutex` に入れる |
| E0277 `... cannot be shared between threads safely`（自作の並列関数の中で） | 自作の並列関数で、クロージャに `Sync` 境界を付け忘れた／付けすぎた | 「複数のスレッドから同時に呼ぶか」で `Sync` の要否を決める（8 章） |

**コンパイルは通るのに動かない**ほうが厄介で、これはコンパイラが教えてくれない:

| 症状 | 原因 | 対処 |
|---|---|---|
| 永遠に終わらない（受信ループ） | 元の `Sender` を drop していない | `drop(tx)` |
| 永遠に終わらない（worker） | `Condvar` で待つ側に「終わり」の合図が無い | `close` を用意する |
| 止まる（たまに） | 複数のロックを、スレッドによって違う順番で取っている | ロックの順番を決める / 1 つにまとめる |
| 遅い | 1 つの `Mutex` に全スレッドが殺到している / ロックしたまま重い処理をしている | 手元で集計してからまとめる / ガードのスコープを狭める |
| 結果がたまにずれる | 「読んでから書く」を 2 つの操作に分けている | 1 つのロックの中で行う / `fetch_*` / `compare_exchange` |

---

## 10. 設計の指針とステージ2 のスケッチ

### 指針

1. **並列化しないのが第一候補**。仕訳・試算表アプリくらいのデータ量なら、逐次処理で一瞬で終わる。並列化は計測して遅かった所だけにする
2. **スレッドが関数の中で終わるなら `thread::scope`**。`Arc` も `'static` も要らない
3. **共有するより送る**。流れ作業はチャネルでつなぎ、各段階の状態はそのスレッドだけが持つ
4. **共有するなら、整合性を保ちたい値を 1 つのロックにまとめる**。ロックを細かくするのは、計測して取り合いが問題になってから
5. **ガードのスコープは短く**。ロックしたまま I/O・重い計算・何をするかわからない関数呼び出しをしない。`match` / `while let` の対象に `lock()` を書かない
6. **複数のロックを取るなら順番を固定する**
7. **待つ処理には必ず終わりの合図を用意する**（`Sender` の drop、`close`）
8. **アトミック型はカウンタと旗まで**。それ以上は `Mutex` / チャネル / `OnceLock`
9. **まずシングルスレッド版の型（`Rc` / `RefCell`）で書き、スレッドに渡すときに `Arc` / `Mutex` に替える**

### ステージ2（仕訳・試算表アプリ）でのスケッチ

`lib.rs` の 10 章部分は、ステージ2 で並行処理を使うとしたらどこか、の下書き。

**試算表の並列集計**: 8 章の `parallel_map_reduce` に、逐次版の `trial_balance` をそのまま `map` として渡す:

```rust
pub fn trial_balance_parallel(entries: &[Entry], threads: usize) -> BTreeMap<String, i64> {
    parallel_map_reduce(
        entries,
        threads,
        trial_balance,                     // 塊ごとに逐次版で集計（各スレッドの手元で）
        |mut acc, part| {                  // 科目ごとの小計を足し合わせる
            for (k, v) in part { *acc.entry(k).or_insert(0) += v; }
            acc
        },
        BTreeMap::new(),
    )
}
```

```
試算表（並列）: {"仕入": 300000, "売上": -1000000, "現金": 700000}
逐次と一致: true / 貸借合計: 0
```

逐次版を先に作り、**並列版は「逐次版と同じ結果になる」ことをテストで確かめる**（`trial_balance_parallel_matches_sequential`）。並列化のバグは再現しにくいので、比べる相手（逐次版）があることが大事。

**取り込みと集計を分けるパイプライン**: `import_pipeline` は、CSV の行を読んで `Entry` にするスレッドと、集計するスレッドを有界チャネルでつなぐ:

```rust
let (entry_tx, entry_rx) = mpsc::sync_channel::<Entry>(bound);
let (err_tx, err_rx) = mpsc::channel::<String>();

let parser = thread::spawn(move || {
    for line in lines {
        match Entry::parse(&line) {
            Ok(e) => entry_tx.send(e).unwrap(),
            Err(msg) => err_tx.send(msg).unwrap(),
        }
    }   // entry_tx と err_tx が drop され、受信側のループが終わる
});

let mut balances = BTreeMap::new();
for e in entry_rx {                     // 集計は呼び出し元のスレッドで
    *balances.entry(e.account).or_insert(0) += e.amount;
}
parser.join().unwrap();
```

```
取り込み結果: {"仕入": 300, "売上": -1000, "現金": 700}
  エラー: カンマがない: "壊れた行"
  エラー: 金額が読めない: "売上,abc" (invalid digit found in string)
```

- 読めない行は panic させず、エラー用のチャネルで送って最後にまとめて報告する
- `sync_channel` なので、集計が遅ければパースが待たされ、メモリに溜まりすぎない
- `parser` は `lines` を `move` で受け取る。`spawn` なので `'static` が要るため（`scope` にすれば `&[String]` で受け取れる）

ただし、**ステージ2 では最初はこれを使わない**のが妥当。仕訳が数万件程度なら、逐次で読んで集計しても体感できる差は出ない。並列化は「逐次版が完成し、テストがそろい、計測して遅い」と確認してからの選択肢として持っておく。むしろステージ2 で並行処理の知識が効くのは、Web API にしたとき（複数のリクエストが同時に来る）で、そのときは `Arc<Mutex<Ledger>>` か、P3 後半の `async` の出番になる。

---

## 11. 理解度チェック

自分の言葉で説明できるか確かめる（答えはこのノートに書いてある）。

- [ ] データ競合と競合状態の違い。Rust がコンパイル時に防ぐのはどちらか。`load` + `store` のカウンタが結果を失う理由
- [ ] `thread::spawn` のクロージャに `'static` が要るのはなぜか。E0373 の直し方を 4 通り
- [ ] 参照を `move` で `spawn` に渡すと E0597 になるのはなぜか
- [ ] `(1..=3).map(spawn).map(join)` と書くと並列にならない理由
- [ ] スレッドの中の panic はどこに届くか。`join().unwrap()` は何をしているか
- [ ] `thread::scope` で借用のまま渡せるのはなぜか
- [ ] 1 つの `Vec` をロック無しで 2 つのスレッドから書き換える方法
- [ ] `T: Sync` と `&T: Send` の関係
- [ ] `Rc` が `Send` でない理由、`Cell` が `Send` だが `Sync` でない理由、`MutexGuard` が `Sync` だが `Send` でない理由
- [ ] `Arc<T>` が `Send` になるために `T: Send + Sync` が両方要るのはなぜか
- [ ] `Mutex` のロックが解放されるタイミング。`match m.lock().unwrap().pop() { .. }` の何が危ないか
- [ ] poisoning とは何か。無視してよいデータ、無視してはいけないデータの例
- [ ] デッドロックを避けるための「ロックの順番」の考え方。`Accounts::transfer` は何の順番で取っているか
- [ ] 1 口座ずつロックする `snapshot` の合計がずれうる理由
- [ ] 受信ループが終わらないとき、最初に疑うこと
- [ ] `channel` と `sync_channel` の違い。背圧とは何か
- [ ] `Relaxed` で十分な場面と、Release / Acquire が要る場面
- [ ] `Condvar` の `wait` を `while` で包む（または `wait_while` を使う）理由
- [ ] `JobQueue` に `close` が無いと何が起きるか
- [ ] `LazyLock` と `OnceLock` の使い分け
- [ ] `parallel_map_reduce` の 4 つの境界（`T: Sync`、`R: Send`、`M: Sync`、`F` は何も無し）がそれぞれなぜ要るか
- [ ] 並列化して逆に遅くなる典型的なパターンを 2 つ
- [ ] ステージ2 で最初は並列化しないのが妥当な理由
