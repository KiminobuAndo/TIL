# クロージャ（L5 深掘り）

> [`rust-syntax-overview.md`](rust-syntax-overview.md) の L5「クロージャ」を詳しく掘り下げたリファレンス。
> 所有権と借用（[`rust-ownership-borrowing.md`](rust-ownership-borrowing.md)）と trait・ジェネリクス（[`rust-traits-generics.md`](rust-traits-generics.md)）が前提。`dyn Trait` は [`rust-trait-objects.md`](rust-trait-objects.md)、クロージャとライフタイム（`for<'a>`・`thread::spawn` と `'static`）は [`rust-lifetimes.md`](rust-lifetimes.md) の §7・§8 を参照。
> コードは 2024 edition 前提の抜粋（`use` や `main` は適宜省略）。対応する `exercises/` の crate はまだ無く、**サンプル・出力・エラー番号はコンパイラで未検証**。エラーになる例も含め、手元で試して確かめること。
> マトリクス（`rust-3layer-matrix.md`）の L5 には**このファイルを写さず**、自分の言葉で書くこと。

---

## 目次

0. [前提: クロージャは「捕捉した変数を持つ構造体」](#0-前提-クロージャは捕捉した変数を持つ構造体)
1. [構文と型推論](#1-構文と型推論)
2. [捕捉の仕方: 借用・可変借用・ムーブ](#2-捕捉の仕方-借用可変借用ムーブ)
3. [`move` クロージャ](#3-move-クロージャ)
4. [`Fn` / `FnMut` / `FnOnce`](#4-fn--fnmut--fnonce)
5. [クロージャを受け取る](#5-クロージャを受け取る)
6. [クロージャを返す・保存する](#6-クロージャを返す保存する)
7. [関数ポインタ `fn` との関係](#7-関数ポインタ-fn-との関係)
8. [標準ライブラリでのよくある使い方](#8-標準ライブラリでのよくある使い方)
9. [よくあるエラーと直し方](#9-よくあるエラーと直し方)
10. [設計の指針](#10-設計の指針)
11. [理解度チェック](#11-理解度チェック)

---

## 0. 前提: クロージャは「捕捉した変数を持つ構造体」

JS の関数は、外側の変数を**参照で**覚えておき、GC がその変数を生かし続ける。Rust には GC が無いので、クロージャを作った時点で「外側の変数を**どう持つか**（借りるか・所有するか）」を決めなければならない。

コンパイラは、クロージャ 1 つごとに**名前の無い構造体**を作り、捕捉した変数をフィールドとして持たせる。呼び出しは、その構造体に対する `Fn` 系 trait の実装になる。

```rust
let factor = 3;
let mul = |x: i32| x * factor;
println!("{}", mul(2));     // 6
```

コンパイラが作るものの**概念図**（実際にこう書いてもコンパイルできない）:

```rust
struct MulClosure<'a> {
    factor: &'a i32,               // factor を不変借用で捕捉
}

impl<'a> Fn(i32) -> i32 for MulClosure<'a> {    // 疑似コード
    fn call(&self, x: i32) -> i32 {
        x * *self.factor
    }
}

let mul = MulClosure { factor: &factor };
```

この図から、クロージャのほとんどの性質が説明できる:

| 性質 | 構造体として見た理由 |
|---|---|
| クロージャごとに型が違う | 構造体がクロージャ 1 つにつき 1 つ作られる。同じ中身でも別の型 |
| 型に名前が無い | コンパイラが作った構造体なので、ソースに書けない（`impl Fn` や ジェネリクスで受ける） |
| 借用のルールがそのまま効く | フィールドに `&` / `&mut` を持つ構造体と同じ |
| 何も捕捉しなければサイズ 0 | フィールドの無い構造体 |
| `Fn` / `FnMut` / `FnOnce` の違い | `call` が `&self` / `&mut self` / `self` のどれを受け取るか（4 章） |

```rust
use std::mem::size_of_val;

let a = 1_i64;
let b = 2_i64;
let none = || 0;
let one = || a;
let two = || a + b;
let owned = move || a + b;

println!("{}", size_of_val(&none));     // 0
println!("{}", size_of_val(&one));      // 8（&i64 が 1 つ）
println!("{}", size_of_val(&two));      // 16（&i64 が 2 つ）
println!("{}", size_of_val(&owned));    // 16（i64 が 2 つ。値をコピーして持つ）
```

---

## 1. 構文と型推論

### 書き方

```rust
fn add_fn(x: i32, y: i32) -> i32 { x + y }      // 関数

let add = |x: i32, y: i32| -> i32 { x + y };   // 全部書く
let add = |x: i32, y: i32| x + y;              // 本体が 1 式なら {} と戻り値型を省略できる
let add = |x, y| x + y;                        // 引数の型も推論に任せる（使われ方から決まる）
let hello = || println!("hello");              // 引数なし
```

- 関数と違い、引数・戻り値の型は**省略できる**（使われた場所から推論される）
- 戻り値型を書くなら、本体は `{}` で囲む必要がある
- 関数は外側の変数を捕捉できない。捕捉したいならクロージャにする

```rust
let factor = 3;
// fn mul(x: i32) -> i32 { x * factor }     // error[E0434]: can't capture dynamic environment in a fn item
let mul = |x: i32| x * factor;              // OK
```

### 型は最初の使い方で 1 つに決まる

クロージャはジェネリックにならない。引数の型を省略すると、**最初に使われたときの型で固定**される。

```rust
let id = |x| x;
let n = id(1);
// let s = id("a");     // error[E0308]: mismatched types（x は i32 に決まっている）
```

どんな型でも受け取りたいなら、ジェネリックな関数にする。

### クロージャごとに型が違う

```rust
let a = |x: i32| x + 1;
let b = |x: i32| x + 1;
// let v = vec![a, b];  // error[E0308]: mismatched types
//                      //  = note: no two closures, even if identical, have the same type
```

型の違うクロージャを 1 つのコレクションに入れる方法は 6 章（`Box<dyn Fn>`）と 7 章（`fn` ポインタ）。

### 呼び出しは `f(x)`、フィールドなら `(self.f)(x)`

```rust
struct Button<F> { on_click: F }

impl<F: Fn()> Button<F> {
    fn click(&self) {
        // self.on_click();     // error[E0599]: no method named `on_click` found
        (self.on_click)();      // フィールドの値を呼ぶ
    }
}
```

`self.on_click()` は「`on_click` という**メソッド**を呼ぶ」と解釈される。フィールドに入ったクロージャを呼ぶときは括弧で囲む。

---

## 2. 捕捉の仕方: 借用・可変借用・ムーブ

`move` を付けない限り、コンパイラは**本体での使い方を満たす、いちばん弱い捕捉**を選ぶ。

| 本体での使い方 | 捕捉の仕方 | 構造体のフィールド |
|---|---|---|
| 読むだけ | 不変借用 | `&T` |
| 書き換える | 可変借用 | `&mut T` |
| 所有権を手放す（ムーブ・`drop`・値で返す） | ムーブ | `T` |

```rust
let s = String::from("hi");
let print = || println!("{s}");       // 読むだけ → &String
print();
println!("{s}");                      // OK: 不変借用どうしは共存できる

let mut count = 0;
let mut inc = || count += 1;          // 書き換える → &mut i32
inc();
inc();
println!("{count}");                  // 2（inc の最後の使用より後なので OK）

let s = String::from("bye");
let consume = || drop(s);             // 所有権を手放す → String をムーブ
consume();
// println!("{s}");                   // error[E0382]: borrow of moved value: `s`
```

### 借用のルールはクロージャが生きている間ずっと効く

クロージャは捕捉した借用をフィールドとして持つので、**クロージャを最後に使うまで**、元の変数は借用されたまま。

```rust
let mut count = 0;
let mut inc = || count += 1;
// println!("{count}");     // error[E0502]: cannot borrow `count` as immutable because it is also borrowed as mutable
inc();
println!("{count}");        // OK: inc はもう使われない
```

JS の感覚で「クロージャを作っても、外の変数は普通に使える」と考えると、ここで詰まる。

### `Copy` な値の捕捉

`move` が無い場合、`Copy` な値も**読むだけなら借用**で捕捉される（コピーはされない）。0 章の `one` が 8 バイトだったのは `&i64` を持っているから。

`Copy` な値を「所有権を手放す」ように使っても、コピーで済むので借用のまま。ムーブで捕捉させたいなら `move` を付ける（3 章）。

### フィールド単位の捕捉（2021 edition 以降）

クロージャは**変数全体ではなく、使ったフィールドだけ**を捕捉する（disjoint capture）。

```rust
struct Ledger { name: String, entries: Vec<i64> }

let mut ledger = Ledger { name: "本店".into(), entries: vec![] };

let mut push = |x| ledger.entries.push(x);   // ledger.entries だけを &mut で捕捉
println!("{}", ledger.name);                  // OK: name は捕捉されていない
push(100);
```

2018 edition までは `ledger` 全体が可変借用され、`ledger.name` を読めなかった。古い記事のエラー例と結果が違うことがあるのはこのため。

---

## 3. `move` クロージャ

`move` を付けると、本体での使い方に関係なく、**捕捉する変数をすべてムーブ**（`Copy` ならコピー）する。

```rust
let s = String::from("hi");
let print = move || println!("{s}");    // s をクロージャへムーブ
print();
print();                                // 読むだけなので何度でも呼べる（4 章）
// println!("{s}");                     // error[E0382]: borrow of moved value: `s`
```

### いつ必要か

クロージャが、**捕捉した変数のスコープより長く生きる**とき。

| 場面 | 理由 |
|---|---|
| クロージャを関数から返す | 引数やローカル変数は関数の終わりで消える（6 章） |
| `thread::spawn` に渡す | スレッドがいつ終わるか分からないので `'static` が要る（[`rust-lifetimes.md` §8](rust-lifetimes.md#8-スレッドと-static)） |
| 構造体に入れて、後で呼ぶ | 構造体が変数より長く生きることがある |

```rust
fn make_adder(n: i32) -> impl Fn(i32) -> i32 {
    // |x| x + n             // error[E0373]: closure may outlive the current function, but it borrows `n`
    move |x| x + n           // n をコピーして持つ
}

let add5 = make_adder(5);
println!("{}", add5(1));     // 6
```

### `move` しても参照は参照のまま

捕捉した変数が参照なら、ムーブされるのは**参照そのもの**。参照先を所有できるわけではない。

```rust
fn make_printer(s: &str) -> impl Fn() + '_ {
    move || println!("{s}")    // &str をムーブ。戻り値は s の借用期間に縛られる
}
```

`'static` が必要な場面（スレッドなど）では、`to_string()` などで所有する値にしてから `move` する。

### 一部だけムーブしたい: 先に clone して名前を付け直す

`move` は「全部ムーブ」なので、一部だけ借用のままにする構文は無い。ムーブしたい値の**複製をブロックの中で作り**、それを捕捉させるのが定番。

```rust
use std::rc::Rc;

let config = Rc::new(String::from("設定"));
let handlers: Vec<Box<dyn Fn()>> = (0..3)
    .map(|i| {
        let config = Rc::clone(&config);       // ここで複製し、同じ名前で覆う
        Box::new(move || println!("{i}: {config}")) as Box<dyn Fn()>
    })
    .collect();
println!("{config}");                          // 元の config はまだ使える
```

借用のままにしたい変数があるなら、`let r = &x;` を作って `r` を捕捉させてもよい（ムーブされるのは参照だけ）。

---

## 4. `Fn` / `FnMut` / `FnOnce`

### 3 つの trait

0 章の `call` が `self` をどう受け取るかで、3 つに分かれる。

| trait | 呼び出し | 呼べる回数 | 呼ぶ側に必要なもの |
|---|---|---|---|
| `FnOnce` | `call_once(self, ..)` | 1 回 | 値の所有権 |
| `FnMut` | `call_mut(&mut self, ..)` | 何度でも（同時に 1 つ） | `&mut` で触れること（`let mut` が要る） |
| `Fn` | `call(&self, ..)` | 何度でも（同時に何度でも） | `&` で触れること |

関係は `Fn: FnMut: FnOnce`（supertrait）。**`Fn` なら `FnMut` としても `FnOnce` としても使える**。

```text
FnOnce  ⊃  FnMut  ⊃  Fn
（1 回呼べる） （何度も呼べる） （共有したまま何度も呼べる）
```

### どれになるかは「本体が何をするか」で決まる

コンパイラは、本体を見て**満たせるものをすべて**実装する。

| 本体がすること | 実装される trait |
|---|---|
| 捕捉した値の所有権を手放す | `FnOnce` のみ |
| 捕捉した値を書き換える | `FnMut` + `FnOnce` |
| 捕捉した値を読むだけ（または何も捕捉しない） | `Fn` + `FnMut` + `FnOnce` |

```rust
let s = String::from("hi");

let a = || println!("{s}");     // Fn
let mut buf = Vec::new();
let mut b = |x: i32| buf.push(x);    // FnMut
let c = || s;                   // FnOnce（s を値で返す）
```

### 捕捉の仕方（2・3 章）と trait は別の軸

`move` は「**どう持つか**」、`Fn` 系は「**呼んだとき何をするか**」を決める。この 2 つを混同しやすい。

```rust
let s = String::from("hi");
let f = move || println!("{s}");   // s を所有しているが、読むだけなので Fn
f();
f();                               // 何度でも呼べる

let mut n = 0;
let mut g = move || { n += 1; n }; // n のコピーを所有し、それを書き換える → FnMut
println!("{} {}", g(), g());       // 1 2
println!("{n}");                   // 0（外側の n は変わらない）
```

| | 読むだけ | 書き換える | 所有権を手放す |
|---|---|---|---|
| `move` なし | `&T` を持つ / `Fn` | `&mut T` を持つ / `FnMut` | `T` を持つ / `FnOnce` |
| `move` あり | `T` を持つ / `Fn` | `T` を持つ / `FnMut` | `T` を持つ / `FnOnce` |

### `FnMut` を呼ぶには `let mut`

`call_mut` は `&mut self` を取るので、クロージャを入れた変数自体が `mut` でなければならない。

```rust
let mut count = 0;
let inc = || count += 1;
// inc();      // error[E0596]: cannot borrow `inc` as mutable, as it is not declared as mutable
```

`let mut inc = ...` にする。「捕捉した `count` が mut」とは別に、「クロージャの変数も mut」が要る。

### `FnOnce` は 1 回だけ

```rust
let s = String::from("hi");
let take = || s;
let a = take();
// let b = take();     // error[E0382]: use of moved value: `take`
```

---

## 5. クロージャを受け取る

### ジェネリクスで受ける（基本）

```rust
fn apply<F: Fn(i32) -> i32>(f: F, x: i32) -> i32 {
    f(x)
}

fn apply2(f: impl Fn(i32) -> i32, x: i32) -> i32 {   // 同じ意味の短い書き方
    f(x)
}

let k = 10;
println!("{}", apply(|x| x * k, 2));    // 20
println!("{}", apply(i32::abs, -3));    // 3（関数も渡せる。7 章）
```

クロージャごとに `apply` の別バージョンが作られ（単相化）、インライン化もされる。**クロージャを渡すコストは、ふつうは手で書いたループと変わらない**。

### 境界は「呼ぶ側に必要な最小限」を選ぶ

受け取る側は、**できるだけ緩い trait** を境界にする。緩いほど、渡せるクロージャが増える。

| 受け取った関数がすること | 境界 | 標準ライブラリの例 |
|---|---|---|
| 1 回だけ呼ぶ | `FnOnce` | `Option::map`、`Option::unwrap_or_else`、`HashMap` の `or_insert_with`、`thread::spawn` |
| 何度も呼ぶ（順番に） | `FnMut` | `Iterator::map` / `filter` / `for_each`、`Vec::retain`、`sort_by_key` |
| `&` 越しに呼ぶ・同時に呼ぶ | `Fn` | 構造体に保存して `&self` のメソッドから呼ぶ、複数スレッドから呼ぶ |

```rust
fn twice<F: FnMut()>(mut f: F) {   // 2 回呼ぶので FnMut。呼ぶために mut f
    f();
    f();
}

let mut log = Vec::new();
twice(|| log.push("x"));           // FnMut なクロージャを渡せる
println!("{log:?}");               // ["x", "x"]
```

境界を `Fn` にしていたら、`log.push` するクロージャは渡せない（E0525。9 章）。

### 参照を渡して使い回す

`F: Fn` なら `&F` も `Fn`、`F: FnMut` なら `&mut F` も `FnMut` を実装する。クロージャを**ムーブせずに**、何度も別の関数へ渡せる。

```rust
let mut total = 0;
let mut add = |x: i32| total += x;

for_each_twice(&mut add);          // &mut F を渡す。add 自体はムーブされない
for_each_twice(&mut add);          // もう一度渡せる
add(10);                           // add はまだ使える
drop(add);
println!("{total}");               // 16

fn for_each_twice<F: FnMut(i32)>(mut f: F) {
    f(1);
    f(2);
}
```

再帰関数にクロージャを渡すときも、`&mut F` / `&F` で渡すと、呼び出しの深さごとに型が増えずに済む。

### `&dyn Fn` で受ける

```rust
fn apply_dyn(f: &dyn Fn(i32) -> i32, x: i32) -> i32 {
    f(x)
}
```

- `apply_dyn` は 1 つだけコンパイルされる（バイナリが小さい・コンパイルが速い）
- 呼び出しは vtable 経由（[`rust-trait-objects.md` §1](rust-trait-objects.md#1-trait-オブジェクトの中身)）で、インライン化されにくい
- 受け取ったクロージャを**保存しない・返さない**なら、借用 `&dyn` で足りる。保存するなら `Box<dyn ..>`（6 章）

迷ったらジェネリクス。コンパイル時間やバイナリサイズが問題になったら `&dyn` を検討する。

---

## 6. クロージャを返す・保存する

### `impl Fn` で返す

クロージャの型には名前が無いので、返り値の型には `impl Trait` を使う。

```rust
fn make_counter() -> impl FnMut() -> u32 {
    let mut n = 0;
    move || {
        n += 1;
        n
    }
}

let mut c1 = make_counter();
let mut c2 = make_counter();
println!("{} {} {}", c1(), c1(), c2());   // 1 2 1（それぞれが自分の n を持つ）
```

- 返すクロージャがローカル変数を捕捉するなら、ほぼ必ず `move` が要る（3 章）
- 2024 edition では、`impl Trait` の戻り値は**引数のライフタイムをすべて捕捉しうる**ものとして扱われる。`fn f(xs: &[i32]) -> impl Fn() -> usize` は、`xs` を捕捉していなくても `xs` の借用期間に縛られる。縛られたくないときは `impl Fn() -> usize + use<>` のように `use<..>` で捕捉するものを明示する

### 分岐で違うクロージャを返すなら `Box<dyn Fn>`

`impl Trait` は「**1 つの**具体的な型」を隠すだけ。分岐ごとに違うクロージャを返すと型が合わない。

```rust
fn op(name: &str) -> Box<dyn Fn(i64, i64) -> i64> {
    match name {
        "add" => Box::new(|a, b| a + b),
        "sub" => Box::new(|a, b| a - b),
        _ => Box::new(|_, _| 0),
    }
}
// 戻り値を impl Fn(i64, i64) -> i64 にすると error[E0308]: `match` arms have incompatible types
```

何も捕捉しないクロージャだけなら、`fn(i64, i64) -> i64`（関数ポインタ）で返すこともできる（7 章）。

### 構造体に保存する

| 書き方 | 向いている場面 |
|---|---|
| `struct S<F: Fn()> { f: F }` | クロージャが 1 つで、種類がコンパイル時に決まる。速い |
| `struct S { f: Box<dyn Fn()> }` | 実行時に差し替える・型の違うクロージャを並べる |
| `struct S { fs: Vec<Box<dyn Fn()>> }` | コールバックの登録（イベントハンドラなど） |

```rust
struct EventBus {
    handlers: Vec<Box<dyn Fn(&str)>>,
}

impl EventBus {
    fn on(&mut self, f: impl Fn(&str) + 'static) {
        self.handlers.push(Box::new(f));
    }

    fn emit(&self, event: &str) {
        for h in &self.handlers {
            h(event);
        }
    }
}

let mut bus = EventBus { handlers: Vec::new() };
let prefix = String::from("[log]");
bus.on(move |e| println!("{prefix} {e}"));
bus.on(|e| println!("受信: {e}"));
bus.emit("保存");
```

- `emit` は `&self` から呼ぶので、保存するクロージャは `Fn`。状態を書き換えたいハンドラは、`emit(&mut self)` にして `FnMut` で保存するか、`Cell` / `RefCell`（[`rust-smart-pointers.md`](rust-smart-pointers.md)）を捕捉させる
- `Box<dyn Fn(&str)>` は `Box<dyn Fn(&str) + 'static>` の省略形。だから `on` の引数にも `'static` が要る
- スレッドから `emit` するなら `Box<dyn Fn(&str) + Send + Sync>`

### `Box<dyn FnOnce()>` も呼べる

```rust
let jobs: Vec<Box<dyn FnOnce()>> = vec![
    Box::new(|| println!("a")),
    Box::new({ let s = String::from("b"); move || drop(s) }),
];
for job in jobs {      // into_iter で所有権を取り出す
    job();             // 1 回ずつ呼ぶ
}
```

`for job in &jobs` にすると、`&Box<dyn FnOnce()>` からは所有権を取れないので呼べない（E0507）。

---

## 7. 関数ポインタ `fn` との関係

### `fn` 型

`fn(i32) -> i32`（小文字）は**関数ポインタ**という具体的な型。`Fn(i32) -> i32`（大文字）は trait。

| | `fn(i32) -> i32` | `impl Fn(i32) -> i32` / `dyn Fn(i32) -> i32` |
|---|---|---|
| 種類 | 型（ポインタ 1 つ分のサイズ） | trait |
| 環境の捕捉 | できない | できる |
| 何が入るか | 関数、**何も捕捉しない**クロージャ | 関数、すべてのクロージャ |

```rust
fn double(x: i32) -> i32 { x * 2 }

let ops: [fn(i32) -> i32; 3] = [double, |x| x + 1, i32::abs];   // 全部同じ型になる
for op in ops {
    println!("{}", op(-5));      // -10, -4, 5
}

let k = 3;
// let bad: fn(i32) -> i32 = |x| x * k;   // error[E0308]: closures can only be coerced to `fn` types if they do not capture any variables
```

関数ポインタは `Fn` / `FnMut` / `FnOnce` をすべて実装しているので、クロージャを受け取る関数にそのまま渡せる。

### 関数やメソッドをそのまま渡す

クロージャで包まなくても、関数・メソッド・タプル構造体のコンストラクタ・enum のバリアントを直接渡せる。

```rust
let words = vec!["  a ", "b  "];
let trimmed: Vec<&str> = words.iter().map(|s| s.trim()).collect();
let trimmed: Vec<&str> = words.iter().copied().map(str::trim).collect();   // 同じ意味

let nums: Vec<Option<i32>> = vec![1, 2].into_iter().map(Some).collect();  // Some は関数として使える

struct AccountId(u32);
let ids: Vec<AccountId> = vec![101, 401].into_iter().map(AccountId).collect();
```

`map(str::trim)` の例で `copied()` を挟んでいるのは、`iter()` の要素が `&&str` で、`str::trim` は `&str` を受け取るため。型が合わないときは、素直にクロージャで包むほうが読みやすい。

---

## 8. 標準ライブラリでのよくある使い方

イテレータとの組み合わせは次のノート（`rust-iterators.md` 予定）で扱う。ここでは、それ以外で頻出するものを並べる。

### 遅延評価: 必要なときだけ計算する

`_or` と `_or_else` の組は、「値を渡す」か「値を作るクロージャを渡す」かの違い。

```rust
let name: Option<String> = None;

let a = name.clone().unwrap_or(String::from("名無し"));          // String は常に作られる
let b = name.clone().unwrap_or_else(|| String::from("名無し"));  // None のときだけ作られる

let n: Result<i32, String> = "x".parse::<i32>().map_err(|e| e.to_string());
let v = n.unwrap_or_else(|e| { eprintln!("{e}"); 0 });          // エラーを見てから決める
```

- 既定値が定数やリテラルなら `unwrap_or` で十分。**作るのにコストがかかる・副作用がある**なら `_or_else`
- clippy の `or_fun_call` がこれを指摘してくれる

### `HashMap` の entry

```rust
use std::collections::HashMap;

let mut balances: HashMap<&str, i64> = HashMap::new();
*balances.entry("現金").or_insert_with(|| 0) += 1_000;   // 無ければ作る（FnOnce）
balances.entry("現金").and_modify(|v| *v -= 300);       // あれば書き換える（FnOnce）
```

`or_insert_with(|| 0)` は `or_insert(0)` や `or_default()` と同じ。クロージャが効くのは、既定値の作成が重いとき。

### 並べ替えのキー

```rust
let mut accounts = vec![("売上", 401), ("現金", 101), ("売掛金", 102)];
accounts.sort_by_key(|&(_, code)| code);                       // コード順
accounts.sort_by(|a, b| b.1.cmp(&a.1));                        // 降順
accounts.sort_by_key(|&(name, _)| std::cmp::Reverse(name));    // 名前の降順
```

`sort_by_key` のクロージャが**参照を返す**と通らない（キーが要素の借用期間を超えられない）。`String` のキーなら `sort_by(|a, b| a.0.cmp(&b.0))` を使うか、`sort_by_cached_key` で複製する。

### 条件で取り除く・探す

```rust
let mut lines = vec![100, 0, -50, 300];
lines.retain(|&x| x != 0);                       // 0 を消す（FnMut）
let first_neg = lines.iter().position(|&x| x < 0);   // Some(1)
```

### スコープ付きの後始末

クロージャを「ここで実行する処理」として渡すと、**前処理と後処理を呼ぶ側に強制**できる。

```rust
fn with_timer<T>(label: &str, f: impl FnOnce() -> T) -> T {
    let start = std::time::Instant::now();
    let result = f();
    println!("{label}: {:?}", start.elapsed());
    result
}

let sum = with_timer("集計", || (1..=1_000_000_u64).sum::<u64>());
```

`thread::scope(|s| ...)`、`RefCell` のガードを外に出さない `with_name(|name| ...)` 形式（[`rust-smart-pointers.md`](rust-smart-pointers.md)）も同じ考え方。

### 非同期クロージャ（Rust 1.85 以降）

`async || { ... }` と書ける非同期クロージャと、対応する `AsyncFn` / `AsyncFnMut` / `AsyncFnOnce` がある。考え方は `Fn` 系と同じ。詳細は非同期のノート（`rust-async.md` 予定）で扱う。

---

## 9. よくあるエラーと直し方

### コンパイルエラー

| エラー | メッセージ（要約） | 原因 | 直し方 |
|---|---|---|---|
| E0373 | closure may outlive the current function, but it borrows `x` | 借用で捕捉したクロージャを返す・スレッドに渡す | `move` を付ける（3 章）。スレッドなら `thread::scope` も検討 |
| E0382 | borrow of moved value: `s` | `move` やムーブで捕捉した変数を、後で使った | 先に `clone()` した値を捕捉させる（3 章） |
| E0382 | use of moved value: `f` | `FnOnce` なクロージャを 2 回呼んだ | 1 回にする／値を返さず `clone()` して返す |
| E0502 / E0499 | cannot borrow `x` as immutable because it is also borrowed as mutable | `FnMut` なクロージャが生きている間に、元の変数を使った | クロージャの最後の使用より後に使う／スコープを分ける（2 章） |
| E0596 | cannot borrow `f` as mutable, as it is not declared as mutable | `FnMut` なクロージャを `let` に入れて呼んだ／`f: F` を `mut` にしていない | `let mut f` / `mut f: F`（4 章） |
| E0525 | expected a closure that implements the `Fn` trait, but this closure only implements `FnMut` | 境界より強い要求のクロージャを渡した | 受け取る側の境界を緩める／クロージャで状態を書き換えない（`Cell` 等）（5 章） |
| E0308 | mismatched types（no two closures ... have the same type） | 違うクロージャを同じ型の場所に入れた | `Box<dyn Fn>`／捕捉なしなら `fn` 型（6・7 章） |
| E0308 | closures can only be coerced to `fn` types if they do not capture any variables | 捕捉するクロージャを `fn` 型に入れた | `impl Fn` / `Box<dyn Fn>` で受ける（7 章） |
| E0308 | mismatched types（`id(1)` の後に `id("a")`） | クロージャはジェネリックにならない | ジェネリックな関数にする（1 章） |
| E0599 | no method named `f` found | フィールドのクロージャを `self.f()` で呼んだ | `(self.f)()`（1 章） |
| E0434 | can't capture dynamic environment in a fn item | 関数の中の `fn` から外のローカル変数を使った | クロージャにする／引数で渡す（1 章） |
| E0507 | cannot move out of `*job` which is behind a shared reference | `&Box<dyn FnOnce()>` を呼んだ | `into_iter()` で所有権を取り出す（6 章） |
| （各種） | lifetime may not live long enough | `\|s: &str\| s` のように、参照を返すクロージャを変数に入れた | 境界のある関数へ直接渡す／通常の関数にする（[`rust-lifetimes.md` §7](rust-lifetimes.md#7-クロージャと-fora)） |

### コンパイルは通るが、期待どおりに動かない

| 症状 | 原因 | 直し方 |
|---|---|---|
| `move` したクロージャの中で数えたのに、外の変数が 0 のまま | `Copy` な値はコピーされ、クロージャは自分のコピーを書き換えている（4 章） | `move` を外す／`&mut` を捕捉させる／戻り値で受け取る |
| `unwrap_or(重い処理())` が毎回遅い | `_or` の引数は、使われなくても先に評価される | `unwrap_or_else(\|\| 重い処理())` |
| ループで作ったクロージャがすべて最後の値を見ている（JS の `var` の罠） | Rust では起きない。`move` で各回の値を捕捉するか、借用ならコンパイルエラーになる | — |

---

## 10. 設計の指針

- **受け取る側の境界は緩く**: 1 回なら `FnOnce`、順番に何度もなら `FnMut`、`&self` 越しや並列なら `Fn`
- **返す・保存するクロージャは `move` が基本**: 捕捉する値を所有させれば、ライフタイムで悩まない。共有したい値は `Rc` / `Arc` を clone して捕捉させる
- **型が 1 つなら `impl Fn`、混ざるなら `Box<dyn Fn>`**: 捕捉が不要なら `fn` ポインタがいちばん軽い
- **クロージャが長くなったら名前の付いた関数へ**: 5 行を超えたり、テストしたくなったりしたら関数に切り出す。捕捉していた値は引数にする
- **状態を持つなら構造体も検討する**: `FnMut` で状態を隠すより、`struct Counter { n: u32 }` とメソッドのほうが、テスト・デバッグ表示（`Debug`）・複数の操作を足すのが楽

### ステージ2（仕訳・試算表アプリ）でのスケッチ

3 つの trait を、それぞれ自然な場面で使う例。`Side` / `Line` は [`rust-trait-objects.md` §10](rust-trait-objects.md#10-設計の指針) と同じもの。

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side { Debit, Credit }

#[derive(Debug, Clone)]
struct Line { account: u32, side: Side, amount: i64 }

/// 伝票番号の採番: 呼ぶたびに状態が進むので FnMut
fn numberer(prefix: &str) -> impl FnMut() -> String + use<> {
    let prefix = prefix.to_string();       // 'static にするため所有する
    let mut next = 1;
    move || {
        let no = format!("{prefix}-{next:04}");
        next += 1;
        no
    }
}

/// 試算表の絞り込み: 何度も、&self 越しに呼ぶので Fn
struct Report {
    filter: Box<dyn Fn(&Line) -> bool>,
}

impl Report {
    fn total(&self, lines: &[Line], side: Side) -> i64 {
        lines
            .iter()
            .filter(|&l| l.side == side && (self.filter)(l))
            .map(|l| l.amount)
            .sum()
    }
}

/// 締め処理: 最後に 1 回だけ後処理を呼ぶので FnOnce
fn close_period(lines: Vec<Line>, on_closed: impl FnOnce(Vec<Line>)) {
    // ...締めの検証...
    on_closed(lines);      // 所有権ごと渡せる
}

let mut next_no = numberer("JV");
println!("{}", next_no());                 // JV-0001
println!("{}", next_no());                 // JV-0002

let lines = vec![
    Line { account: 101, side: Side::Debit, amount: 1_000 },
    Line { account: 401, side: Side::Credit, amount: 1_000 },
    Line { account: 102, side: Side::Debit, amount: 500 },
];

let min_code = 102;
let report = Report { filter: Box::new(move |l| l.account >= min_code) };
println!("{}", report.total(&lines, Side::Debit));    // 500

close_period(lines, |ls| println!("{} 行を締めました", ls.len()));
```

- `numberer` の `use<>` は、戻り値が引数 `prefix` の借用に縛られないことを示す（6 章の 2024 edition の注意）。`prefix` を `to_string()` して所有しているので成り立つ
- 採番は「状態を隠した `FnMut`」でも書けるが、番号の保存や巻き戻しが必要になったら `struct Numberer` に切り替える（設計の指針の最後の項目）
- `Report` は保存して `&self` から呼ぶので `Fn` で、絞り込み条件は実行時に変わるので `Box<dyn Fn>`

---

## 11. 理解度チェック

答えを見ずに、自分の言葉で説明できるか確かめる（マトリクスの L5 を埋める前に）。

- [ ] クロージャを「捕捉した変数をフィールドに持つ構造体」と見ると、何が説明できるか
- [ ] 同じ中身のクロージャ 2 つを `vec![a, b]` に入れられない理由
- [ ] `let id = |x| x;` の後で `id(1)` と `id("a")` を両方呼べない理由
- [ ] フィールドのクロージャを `self.f()` で呼べない理由と、正しい呼び方
- [ ] `move` が無いとき、捕捉の仕方（`&` / `&mut` / ムーブ）がどう決まるか
- [ ] `FnMut` なクロージャが生きている間、元の変数を読めない理由
- [ ] 2021 edition のフィールド単位の捕捉で、何が書けるようになったか
- [ ] `move` を付けても `Fn` になるクロージャの例。「捕捉の仕方」と「`Fn` 系」が別の軸である理由
- [ ] `move` で `Copy` な値を捕捉して書き換えると、外の変数が変わらない理由
- [ ] `move` しても、参照を捕捉した場合は参照先を所有できない理由
- [ ] `Fn: FnMut: FnOnce` の向き。`Fn` なクロージャが `FnOnce` を要求する関数に渡せる理由
- [ ] `FnMut` を呼ぶのに `let mut` が要る理由
- [ ] `Option::map` が `FnOnce`、`Iterator::map` が `FnMut` を要求する理由
- [ ] 受け取る側の境界を「緩く」する理由
- [ ] `&mut F` を渡すとクロージャを使い回せる理由
- [ ] クロージャを返すときに `move` がほぼ必須になる理由
- [ ] 分岐で違うクロージャを返すとき、`impl Fn` ではなく `Box<dyn Fn>` が要る理由
- [ ] `fn(i32) -> i32` と `Fn(i32) -> i32` の違い。クロージャが `fn` 型になれる条件
- [ ] `unwrap_or` と `unwrap_or_else` の使い分け
- [ ] `for job in &jobs` で `Box<dyn FnOnce()>` を呼べない理由
- [ ] 状態を持つ `FnMut` クロージャを、構造体に置き換えたほうがよい場面
