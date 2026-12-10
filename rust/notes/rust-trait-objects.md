# trait オブジェクトと関連型（S5 深掘り・続編）

> [`rust-traits-generics.md`](rust-traits-generics.md) の続編。§4（静的ディスパッチと `dyn Trait`）と §5（関連型）の基本はそちらにあるので、先に読むこと。
> このファイルでは「`dyn Trait` が実際に何をしているか」「`dyn` にできない trait をどう扱うか」「関連型をどう設計するか」を扱う。`dyn Trait` のライフタイムは [`rust-lifetimes.md`](rust-lifetimes.md) の §6、`Box` / `Rc` は [`rust-smart-pointers.md`](rust-smart-pointers.md) を参照。
> コードは 2024 edition 前提の抜粋（`use` や `main` は適宜省略）。対応する `exercises/` の crate はまだ無く、**サンプル・出力・エラー番号はコンパイラで未検証**。エラーになる例も含め、手元で試して確かめること。
> さらに続編の [`rust-traits-advanced.md`](rust-traits-advanced.md) では、const generics・`PhantomData`・typestate・sealed trait・RPITIT / trait の中の `async fn` を扱う。
> マトリクス（`rust-3layer-matrix.md`）の S5 には**このファイルを写さず**、自分の言葉で書くこと。

---

## 目次

0. [前提: 型を「消す」か「残す」か](#0-前提-型を消すか残すか)
1. [trait オブジェクトの中身](#1-trait-オブジェクトの中身)
2. [`dyn Trait` に付く境界: `'a` と `Send` / `Sync`](#2-dyn-trait-に付く境界-a-と-send--sync)
3. [dyn compatibility の詳細と回避策](#3-dyn-compatibility-の詳細と回避策)
4. [supertrait と upcasting](#4-supertrait-と-upcasting)
5. [`Any` によるダウンキャスト](#5-any-によるダウンキャスト)
6. [関連型の設計](#6-関連型の設計)
7. [GAT（ジェネリックな関連型）](#7-gatジェネリックな関連型)
8. [`enum` / ジェネリクス / `dyn` の使い分け](#8-enum--ジェネリクス--dyn-の使い分け)
9. [よくあるエラーと直し方](#9-よくあるエラーと直し方)
10. [設計の指針](#10-設計の指針)
11. [理解度チェック](#11-理解度チェック)

以降の例では、特に断らない限り次の trait と型を使う:

```rust
trait Shape {
    fn area(&self) -> f64;
    fn name(&self) -> &str;
}

#[derive(Debug, Clone)]
struct Circle { r: f64 }

#[derive(Debug, Clone)]
struct Rect { w: f64, h: f64 }

impl Shape for Circle {
    fn area(&self) -> f64 { std::f64::consts::PI * self.r * self.r }
    fn name(&self) -> &str { "円" }
}

impl Shape for Rect {
    fn area(&self) -> f64 { self.w * self.h }
    fn name(&self) -> &str { "長方形" }
}
```

---

## 0. 前提: 型を「消す」か「残す」か

ジェネリクスと `dyn Trait` は、どちらも「`Shape` を実装した何か」を扱う。違いは**具体的な型の情報をいつまで残すか**にある。

| | ジェネリクス `T: Shape` | `dyn Shape` |
|---|---|---|
| 具体的な型 | コンパイル後も残る（型ごとに関数が作られる） | 消える（型消去、type erasure） |
| 代わりに残るもの | — | vtable（その型の `Shape` の実装へのポインタ表） |
| 型ごとに違う情報（サイズ・関連型・関連定数） | 使える | vtable に載るもの以外は使えない |

`dyn` にまつわる制約のほとんどは「**型を消した後でも、vtable だけで呼び出せるか**」で説明できる。この章以降で迷ったら、この問いに戻る。

TypeScript の interface は実行時に型が消えても、JS のオブジェクトはプロパティ名で探索されるので困らない。Rust の `dyn` は**コンパイル時に作った表**を引くだけで、名前による探索はしない。そのため、表に載せられないものは最初から禁止される。

---

## 1. trait オブジェクトの中身

### fat pointer

`dyn Shape` そのものはサイズが決まらない型（DST）で、必ずポインタの後ろに置く。そのポインタは**データへのポインタ**と **vtable へのポインタ**の 2 つ組（fat pointer）になる。

```rust
use std::mem::size_of;

// 64bit 環境
println!("{}", size_of::<&Circle>());           // 8
println!("{}", size_of::<&dyn Shape>());        // 16
println!("{}", size_of::<Box<dyn Shape>>());    // 16
println!("{}", size_of::<Rc<dyn Shape>>());     // 16
println!("{}", size_of::<Option<Box<dyn Shape>>>());  // 16（null にならないので None に使える）
```

`&str` や `&[T]` も fat pointer で、2 つ目の値が vtable ではなく**長さ**になる。

### vtable に載っているもの

```text
Box<dyn Shape> ──┬─ data ───▶ (ヒープ) Circle { r: 1.0 }
                 └─ vtable ─▶ ┌─────────────────────────────┐
                              │ drop_in_place::<Circle>     │
                              │ size  = 8                   │
                              │ align = 8                   │
                              │ <Circle as Shape>::area     │
                              │ <Circle as Shape>::name     │
                              └─────────────────────────────┘
```

- vtable は **(具体的な型, trait) の組ごとに 1 つ**、コンパイル時に作られて静的領域に置かれる。`Box<dyn Shape>` を 1000 個作っても、`Circle` 用の vtable は 1 つ
- drop・サイズ・アラインメントが入っているので、`Box<dyn Shape>` は中身の型を知らなくても正しく drop・解放できる
- 並び順やメソッド以外の項目は**実装の詳細**で、保証されない（自分で vtable を読むコードを書いてはいけない）

vtable のサイズ情報は `size_of_val` で確認できる:

```rust
let b: Box<dyn Shape> = Box::new(Rect { w: 2.0, h: 3.0 });
println!("{}", std::mem::size_of_val(&*b));    // 16（Rect のサイズ。vtable から読む）
```

### unsizing coercion: いつ `dyn` に変わるか

具体的な型のポインタは、**型の指定がある場所で**自動的に `dyn` のポインタに変換される（unsizing coercion）。

```rust
let c = Circle { r: 1.0 };
let r: &dyn Shape = &c;                         // &Circle → &dyn Shape
let b: Box<dyn Shape> = Box::new(c.clone());    // Box<Circle> → Box<dyn Shape>
let rc: Rc<dyn Shape> = Rc::new(c);             // Rc<Circle> → Rc<dyn Shape>

fn print(s: &dyn Shape) { println!("{}", s.name()); }
print(&Rect { w: 1.0, h: 1.0 });                // 引数でも変換される
```

変換されるのは**ポインタ 1 段だけ**。コンテナの中身はまとめて変換されない:

```rust
let circles: Vec<Box<Circle>> = vec![Box::new(Circle { r: 1.0 })];
// let shapes: Vec<Box<dyn Shape>> = circles;     // error[E0308]: mismatched types

let shapes: Vec<Box<dyn Shape>> = circles
    .into_iter()
    .map(|c| c as Box<dyn Shape>)                 // 要素ごとに変換する
    .collect();
```

`Vec<Box<Circle>>` と `Vec<Box<dyn Shape>>` は要素のサイズ（8 と 16）が違うので、メモリ上でそのまま読み替えることはできない。

`vec![Box::new(Circle { .. }), Box::new(Rect { .. })]` のように型が混ざるときは、変数に型注釈を付けておくと各要素が変換される。注釈が無いと、最初の要素から `Box<Circle>` と推論されて 2 つ目でエラーになる。

---

## 2. `dyn Trait` に付く境界: `'a` と `Send` / `Sync`

`dyn Trait` は**型を消す代わりに、消した型について約束できることを境界として書く**。書けるのは次の 2 種類だけ。

| 境界 | 意味 | 例 |
|---|---|---|
| ライフタイム | 中身の型が少なくともこの間は有効 | `dyn Shape + 'a` / `dyn Shape + 'static` |
| auto trait | 中身の型が `Send` / `Sync` などを満たす | `dyn Shape + Send + Sync` |

### ライフタイム

省略時の既定（`Box<dyn Trait>` は `'static`、`&'a dyn Trait` は `'a`）と、借用を含む値を `Box<dyn Trait>` に入れる方法は [`rust-lifetimes.md` §6](rust-lifetimes.md#6-dyn-trait--impl-trait-とライフタイム) にまとめてある。要点だけ:

```rust
// 'static が要求され、借用を含む値は入らない
fn boxed_static(xs: &[i64]) -> Box<dyn Iterator<Item = i64>> { ... }

// 借用を含む値を入れるなら '_（または 'a）を明示する
fn boxed(xs: &[i64]) -> Box<dyn Iterator<Item = i64> + '_> {
    Box::new(xs.iter().copied())
}
```

### `Send` / `Sync`

型を消すと、コンパイラは中身が `Send` かどうかも分からなくなる。そのため `Box<dyn Shape>` は **`Send` ではない**（中身が `Rc` を持つ型かもしれない）。

```rust
let s: Box<dyn Shape> = Box::new(Circle { r: 1.0 });
// std::thread::spawn(move || s.area());
// error[E0277]: `dyn Shape` cannot be sent between threads safely

let s: Box<dyn Shape + Send> = Box::new(Circle { r: 1.0 });
std::thread::spawn(move || s.area());          // OK
```

- `Box<dyn Error + Send + Sync>` がよく出てくるのはこのため。スレッドをまたいでエラーを返すには、境界として書いておく必要がある
- `+ Send` を付けると、入れられる型が `Send` なものに制限される。**入れる側の制約と、使う側の保証の交換**と考える
- `Send` / `Sync` が要るかは使い方次第。最初から全部に付けると、`Rc` を持つ型が入れられなくなる

### auto trait 以外は足せない

```rust
// fn show(x: &(dyn Display + Debug)) {}
// error[E0225]: only auto traits can be used as additional traits in a trait object
```

`dyn` が持てる vtable は 1 つで、`Display` と `Debug` の 2 つの表を同時に持つ仕組みが無い。両方必要なら、**両方を supertrait に持つ trait** を作ってまとめる:

```rust
use std::fmt::{Debug, Display};

trait DebugDisplay: Debug + Display {}
impl<T: Debug + Display + ?Sized> DebugDisplay for T {}   // ブランケット実装で全部の型に

fn show(x: &dyn DebugDisplay) {
    println!("{x} / {x:?}");                     // 両方使える
}
```

`DebugDisplay` の vtable には、supertrait である `Debug` と `Display` のメソッドも含まれる（→ 4 章）。

---

## 3. dyn compatibility の詳細と回避策

基本の表（`Self` を返す・ジェネリックメソッド・関連定数は `dyn` にできない）は [`rust-traits-generics.md` §4](rust-traits-generics.md#dyn-にできない-traitdyn-compatibility) にある。ここでは「なぜ」と「どう回避するか」を扱う。

### ルールを 0 章の問いで読む

「**型を消した後、vtable だけで呼べるか**」で判断する。

| 書いたもの | vtable だけで呼べるか | 結果 |
|---|---|---|
| `fn area(&self) -> f64` | 呼べる（`self` のデータポインタを渡すだけ） | OK |
| `fn grow(&mut self, k: f64)` | 呼べる | OK |
| `fn into_name(self: Box<Self>) -> String` | 呼べる（`Box` の中身を渡す） | OK |
| `fn clone(&self) -> Self` | 戻り値のサイズが分からない | NG |
| `fn same(&self, other: &Self) -> bool` | `other` が同じ型である保証が無い | NG |
| `fn new() -> Self` | `self` が無いので、どの vtable を引くか決まらない | NG |
| `fn scale<T: Into<f64>>(&self, t: T)` | `T` ごとに無限の関数があり、表に載せきれない | NG |
| `const SIDES: u32` | vtable は関数とメタデータだけ | NG |
| `fn points(&self) -> impl Iterator<Item = f64>` | 戻り値の型が実装ごとに違い、サイズが分からない | NG |
| `async fn load(&self)` | 内部で `impl Future` を返すのと同じ | NG |
| `trait Shape: Sized` | `dyn Shape` はサイズが決まらないので、`Sized` を要求すると矛盾する | NG |

`self` の受け取り方として使えるのは `&self` / `&mut self` / `self: Box<Self>` / `self: Rc<Self>` / `self: Arc<Self>` / `self: Pin<&mut Self>` など、**ポインタ越しのもの**。`self`（値）を受け取るメソッドは、trait は `dyn` にできるが、`dyn` 越しには呼べない（中身をスタックにムーブできないため）。

### 回避策 1: そのメソッドだけ `where Self: Sized`

```rust
trait Shape {
    fn area(&self) -> f64;

    fn unit() -> Self where Self: Sized;               // dyn 越しには呼べない
    fn scaled<T: Into<f64>>(&self, k: T) -> Self where Self: Sized;
}

let s: Box<dyn Shape> = Box::new(Circle { r: 1.0 });   // trait 自体は dyn にできる
s.area();                                              // OK
// s.scaled(2);   // error: the `scaled` method cannot be invoked on a trait object
```

「具体的な型で使うときだけ便利なメソッド」は、この形で同じ trait に置ける。

### 回避策 2: ジェネリックな引数を `&dyn` で受ける

```rust
// fn draw<C: Canvas>(&self, canvas: &mut C);       // ジェネリックメソッド → NG
fn draw(&self, canvas: &mut dyn Canvas);             // dyn を受ければ OK（Canvas も dyn 可能なら）
```

呼ぶたびに間接呼び出しが 1 回増えるが、多くの場合は問題にならない。`std::io::Write` を受ける `fn write_to(&self, w: &mut dyn Write)` はよくある形。

### 回避策 3: trait を分ける

`dyn` で使う部分と、型ごとの部分を別の trait にする。代表例が `Clone`。

`Clone::clone` は `Self` を返すので、`Box<dyn Shape>` は普通には `clone()` できない。**`Box<dyn Shape>` を返す**別のメソッドを用意し、それを `Clone` の実装から呼ぶ:

```rust
trait Shape: ShapeClone {
    fn area(&self) -> f64;
}

trait ShapeClone {
    fn clone_box(&self) -> Box<dyn Shape>;           // Self ではなく Box<dyn Shape> を返す → dyn 可能
}

// Clone な Shape にはすべて自動で ShapeClone を実装する
impl<T: Shape + Clone + 'static> ShapeClone for T {
    fn clone_box(&self) -> Box<dyn Shape> {
        Box::new(self.clone())
    }
}

impl Clone for Box<dyn Shape> {
    fn clone(&self) -> Self {
        (**self).clone_box()                         // &Box<dyn Shape> → dyn Shape の clone_box
    }
}

let shapes: Vec<Box<dyn Shape>> = vec![Box::new(Circle { r: 1.0 })];
let copied = shapes.clone();                         // Vec<Box<dyn Shape>> が Clone になる
```

- `(**self)` と明示しているのは、`Box<dyn Shape>` 自身のメソッドとして解決されるのを避けるため（読み手にも意図が伝わる）
- `impl Clone for Box<dyn Shape>` は、`Clone` も `Box` も外部の型だが許される。`Box` は特別扱い（`#[fundamental]`）で、`Box<自分の型>` は自分の型とみなされる（orphan rule は [`rust-traits-generics.md` §6](rust-traits-generics.md#6-orphan-rule-と-newtype)）
- 同じことをする crate として `dyn-clone` がある。仕組みを理解したうえで使うとよい

### `dyn Trait` は `Trait` を実装している。`Box<dyn Trait>` はしていない

コンパイラは `dyn Shape` に対して `Shape` の実装を自動で用意する（vtable を引く実装）。一方、`Box<dyn Shape>` や `&dyn Shape` には自動では実装されない。

```rust
fn total<S: Shape>(shapes: &[S]) -> f64 { shapes.iter().map(|s| s.area()).sum() }

let v: Vec<Box<dyn Shape>> = vec![Box::new(Circle { r: 1.0 })];
// total(&v);   // error[E0277]: the trait bound `Box<dyn Shape>: Shape` is not satisfied
```

直し方は 2 つ:

```rust
// (a) 関数側で ?Sized を許し、&dyn Shape も T として受ける
fn describe<S: Shape + ?Sized>(s: &S) -> String {
    format!("{}: {:.2}", s.name(), s.area())
}
for s in &v {
    describe(s.as_ref());                            // &dyn Shape を渡す（S = dyn Shape）
}

// (b) Box<S> に Shape を実装する（ライブラリならこちらが親切）
impl<S: Shape + ?Sized> Shape for Box<S> {
    fn area(&self) -> f64 { (**self).area() }
    fn name(&self) -> &str { (**self).name() }
}
total(&v);                                           // OK（S = Box<dyn Shape>）
```

`?Sized` を付けない境界は暗黙に `Sized` を要求するので、`dyn Shape` は `T` になれない。標準ライブラリでも、`impl<W: Write + ?Sized> Write for &mut W` や `impl<I: Iterator + ?Sized> Iterator for Box<I>` のように、同じ形の実装が用意されている。

---

## 4. supertrait と upcasting

### supertrait

`trait Shape: Debug` は「`Shape` を実装する型は `Debug` も実装していなければならない」という意味。継承ではなく**要求**で、`Shape` の実装の中に `Debug` の実装が入るわけではない。

```rust
use std::fmt::Debug;

trait Shape: Debug {
    fn area(&self) -> f64;

    fn report(&self) -> String {
        format!("{self:?} の面積は {:.2}", self.area())    // supertrait のメソッドを使える
    }
}

// impl Shape for NoDebug { ... }  // error[E0277]: `NoDebug` doesn't implement `Debug`

let s: &dyn Shape = &Circle { r: 1.0 };
println!("{s:?}");                                       // dyn Shape でも Debug が使える
```

`dyn Shape` の vtable には `Debug::fmt` も含まれるので、`dyn Shape` 越しに `{:?}` が使える。2 章の `DebugDisplay` はこれを利用している。

### upcasting（Rust 1.86 以降）

`&dyn Sub` を、その supertrait の `&dyn Super` に変換できる。

```rust
trait Named { fn name(&self) -> &str; }
trait Shape: Named { fn area(&self) -> f64; }

fn print_name(n: &dyn Named) { println!("{}", n.name()); }

let s: Box<dyn Shape> = Box::new(Circle { r: 1.0 });
print_name(&*s);                       // &dyn Shape → &dyn Named（upcasting）
let n: Box<dyn Named> = s;             // Box でも同じ
```

1.86 より前はこの変換ができず、`fn as_named(&self) -> &dyn Named` のようなメソッドを各型に書いて回避していた。古い記事やライブラリでこの形を見かけたら、その名残と考えてよい。

逆向き（`&dyn Named` → `&dyn Shape`、`&dyn Shape` → `&Circle`）は、型を消した後には判断できないので変換できない。具体的な型に戻したいときは、次章の `Any` を使う。

---

## 5. `Any` によるダウンキャスト

### `dyn Any`

`std::any::Any` は「**実行時に型を問い合わせられる**」trait で、`'static` な型すべてに自動で実装されている。vtable に型の ID（`TypeId`）を持つので、型を消した後でも「中身は `Circle` か？」を確かめられる。

```rust
use std::any::Any;

let values: Vec<Box<dyn Any>> = vec![Box::new(42_i32), Box::new("文字列"), Box::new(Circle { r: 1.0 })];

for v in &values {
    if let Some(n) = v.downcast_ref::<i32>() {
        println!("i32: {n}");
    } else if let Some(c) = v.downcast_ref::<Circle>() {
        println!("Circle: r = {}", c.r);
    } else {
        println!("知らない型");
    }
}

// 所有権ごと取り出す: 失敗したら元の Box が Err で返る
let b: Box<dyn Any> = Box::new(Circle { r: 2.0 });
match b.downcast::<Circle>() {
    Ok(c) => println!("{}", c.r),        // c: Box<Circle>
    Err(original) => drop(original),
}
```

- `Any` は `'static` な型にしか実装されない。`&'a str` を含む構造体などは入れられない
- 判定は**型が完全に一致するか**だけ。「`Shape` を実装しているか」は聞けない

### 自分の trait からダウンキャストする

`dyn Shape` から具体的な型に戻したいときは、`Any` を supertrait にして、4 章の upcasting で `&dyn Any` に変換する（1.86 以降）:

```rust
trait Shape: Any {
    fn area(&self) -> f64;
}

let shapes: Vec<Box<dyn Shape>> = vec![Box::new(Circle { r: 1.0 }), Box::new(Rect { w: 2.0, h: 3.0 })];

for s in &shapes {
    let any: &dyn Any = &**s;                         // &dyn Shape → &dyn Any
    if let Some(rect) = any.downcast_ref::<Rect>() {
        println!("長方形: {} x {}", rect.w, rect.h);
    }
}
```

**落とし穴**: `&**s` ではなく `s`（`&Box<dyn Shape>`）を `&dyn Any` に変換すると、`Box<dyn Shape>` 自身も `'static` なので **`Box` が `Any` として**扱われ、`downcast_ref::<Rect>()` は常に `None` になる。コンパイルエラーにならないので気付きにくい。

```rust
let wrong: &dyn Any = s;                             // 中身ではなく Box<dyn Shape> 自体が Any になる
assert!(wrong.downcast_ref::<Rect>().is_none());     // 常に None
```

`Box<dyn Any>` の `type_id()` も同じで、`b.type_id()` は `Box<dyn Any>` の ID を返しうる。中身の ID が欲しいなら `(*b).type_id()` と書く。

### エラーのダウンキャスト

`dyn Error` にも `downcast_ref` がある。`Box<dyn Error>` で受けたエラーのうち、特定の種類だけ処理を変えたいときに使う（[`rust-error-handling.md`](rust-error-handling.md) 参照）。

```rust
fn handle(e: &(dyn std::error::Error + 'static)) {
    if let Some(io) = e.downcast_ref::<std::io::Error>() {
        println!("I/O エラー: {:?}", io.kind());
    } else {
        println!("その他: {e}");
    }
}
```

### ダウンキャストは最後の手段

ダウンキャストを多用するコードは、「型を消したのに、結局型で分岐している」状態になっている。

- 呼び出し側で型ごとに処理を変えたいなら、その処理を **trait のメソッドにする**
- 型の種類が決まっているなら、**`enum` にする**（→ 8 章）
- `Any` が向いているのは、プラグインの拡張データ、型ごとのキャッシュ（`HashMap<TypeId, Box<dyn Any>>`）、エラーの種類判定など、**trait を定義する側が型を知り得ない**場面

---

## 6. 関連型の設計

### 関連型と型引数の選び方（復習と補足）

[`rust-traits-generics.md` §5](rust-traits-generics.md#関連型associated-type) の表の要点は「**1 つの型に対して実装が 1 つに決まるなら関連型、複数あり得るなら型引数**」。

判断に迷ったら「この trait を使う関数の境界に、**毎回その型を書かせたいか**」で考える:

```rust
// 関連型: Item は I から決まるので、書かなくてよい
fn first<I: Iterator>(mut it: I) -> Option<I::Item> { it.next() }

// もし Iterator<T> が型引数だったら、T も関数の型引数に必要になる
// fn first<T, I: Iterator<T>>(mut it: I) -> Option<T> { it.next() }
```

### 両方を組み合わせる: `Add<Rhs = Self>`

`std::ops::Add` は**右辺の型は型引数、結果の型は関連型**になっている。

```rust
pub trait Add<Rhs = Self> {     // Rhs: 右辺は何でもよい（既定は Self）
    type Output;                // Output: 左辺と右辺が決まれば 1 つに決まる
    fn add(self, rhs: Rhs) -> Self::Output;
}
```

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
struct Money(i64);

impl Add for Money {                         // Money + Money（Rhs = Self を省略）
    type Output = Money;
    fn add(self, rhs: Money) -> Money { Money(self.0 + rhs.0) }
}

impl Mul<i64> for Money {                    // Money * i64 も別の実装として書ける
    type Output = Money;
    fn mul(self, k: i64) -> Money { Money(self.0 * k) }
}

let total = Money(100) + Money(50) * 3;      // Money(250)
```

`= Self` のような**型引数の既定値**は trait の型引数に付けられる。一方、関連型の既定値（`type Output = Self;` を trait 側に書く）は、まだ安定版では使えない。

### 関連型に境界を付ける

```rust
// (a) trait の定義で: 実装する側に要求する
trait Report {
    type Row: std::fmt::Display;               // Row は必ず Display
    fn rows(&self) -> Vec<Self::Row>;
}

fn print<R: Report>(r: &R) {
    for row in r.rows() {
        println!("{row}");                     // 境界があるので {} で表示できる
    }
}

// (b) 使う側で: その関数だけで要求する
fn print_all<I>(it: I)
where
    I: IntoIterator,
    I::Item: std::fmt::Display,
{
    for x in it { println!("{x}"); }
}

// (c) (b) の短縮形（Rust 1.79 以降）
fn print_all2(it: impl IntoIterator<Item: std::fmt::Display>) {
    for x in it { println!("{x}"); }
}

// (d) 型を固定する
fn sum_amounts(it: impl Iterator<Item = i64>) -> i64 { it.sum() }
```

`Item: Display`（境界）と `Item = i64`（固定）の違いに注意。

### 完全修飾構文

同じ名前の関連型やメソッドが複数の trait にあると、どれを指すか曖昧になる。

```rust
trait Account { type Id; fn label(&self) -> String; }
trait Printable { type Id; fn label(&self) -> String; }

fn show<T: Account + Printable>(t: &T) {
    // let id: T::Id;                     // error[E0221]: ambiguous associated type `Id` in bounds of `T`
    let _id: Option<<T as Account>::Id> = None;

    // t.label();                         // error[E0034]: multiple applicable items in scope
    println!("{}", <T as Account>::label(t));
    println!("{}", Printable::label(t));  // trait 名だけでも型が推論できれば足りる
}
```

形は `<型 as trait>::名前`。関連関数（`self` を取らない）を trait から呼ぶときも、どの型の実装かを指定するために使う: `<Circle as Default>::default()`。

### 関連定数

```rust
trait Currency {
    const CODE: &'static str;
    const DECIMALS: u32;
}

struct Jpy;
struct Usd;
impl Currency for Jpy { const CODE: &'static str = "JPY"; const DECIMALS: u32 = 0; }
impl Currency for Usd { const CODE: &'static str = "USD"; const DECIMALS: u32 = 2; }

fn format_minor<C: Currency>(minor: i64) -> String {
    let scale = 10_i64.pow(C::DECIMALS);
    format!("{} {}.{:0width$}", C::CODE, minor / scale, minor % scale, width = C::DECIMALS as usize)
}
```

関連定数は**型ごとに決まる値**なので、ジェネリクス（型が残る）では使えるが、`dyn`（型が消える）では使えない（3 章の表）。`dyn` で使いたいなら `fn code(&self) -> &'static str` のようなメソッドにする。

（この例は `DECIMALS = 0` や負の金額の表示を正しく扱っていない。関連定数の使い方を示すための例）

### `dyn` と関連型

関連型を持つ trait を `dyn` にするときは、関連型を**必ず指定する**。

```rust
// let it: Box<dyn Iterator> = ...;
// error[E0191]: the value of the associated type `Item` in `Iterator` must be specified

let it: Box<dyn Iterator<Item = u32>> = Box::new(1..=3);
```

型を消した後では、`next()` が返す値のサイズも分からなくなるため、関連型は `dyn` の型の一部として固定しておく必要がある。`Box<dyn Iterator<Item = u32>>` と `Box<dyn Iterator<Item = String>>` は別の型になる。

---

## 7. GAT（ジェネリックな関連型）

関連型にライフタイムや型の引数を付けられる（Rust 1.65 以降）。よく使われるのは、**`self` から借りた値を返すイテレータ**（lending iterator）。

### `Iterator` では書けないもの

`Iterator::next` は `fn next(&mut self) -> Option<Self::Item>` で、`Item` は `&mut self` の借用と無関係に決まる。そのため、「前回返した値を使い終わってから、次の値を返す」イテレータは書けない。たとえば、**重なり合う可変のウィンドウ**を順に返すもの:

```rust
// [1, 2, 3, 4] に対して &mut [1, 2], &mut [2, 3], &mut [3, 4] を順に返したい
// Iterator だと、全部の &mut を同時に持てることになり、重なった &mut が共存してしまう
```

（`slice::windows` は `&[T]` を返す。`windows_mut` が標準ライブラリに無いのはこのため）

### GAT で書く

```rust
trait LendingIterator {
    type Item<'a> where Self: 'a;                         // Item が借用のライフタイムを受け取る
    fn next(&mut self) -> Option<Self::Item<'_>>;         // &mut self の借用から Item を作る
}

struct WindowsMut<'s, T> {
    slice: &'s mut [T],
    start: usize,
    size: usize,
}

impl<'s, T> LendingIterator for WindowsMut<'s, T> {
    type Item<'a> = &'a mut [T] where Self: 'a;

    fn next(&mut self) -> Option<Self::Item<'_>> {
        let window = self.slice.get_mut(self.start..self.start + self.size)?;
        self.start += 1;
        Some(window)
    }
}

let mut data = [1, 2, 3, 4];
let mut it = WindowsMut { slice: &mut data, start: 0, size: 2 };
while let Some(w) = it.next() {
    w[1] += w[0];                         // 前のウィンドウの借用は、次の next() までに終わる
}
println!("{data:?}");                     // [1, 3, 6, 10]
```

- `where Self: 'a` は「`Self` が `'a` より長く生きる場合だけ `Item<'a>` を考える」という意味。これが無いとコンパイラに要求される
- `for` ループや `map` / `filter` などは `Iterator` 用なので使えない。`while let` で回す
- GAT を持つ trait は `dyn` にできない（関連型ごとに vtable を分けられないため）

GAT は難しい部類の機能で、普段のアプリのコードで自分で定義することは少ない。**`Iterator` が `self` から借りた値を返せない理由**を説明できれば十分。

---

## 8. `enum` / ジェネリクス / `dyn` の使い分け

「複数の型を同じように扱う」方法は 3 つある。

```rust
// (1) enum: 種類が決まっている
enum ShapeKind { Circle(Circle), Rect(Rect) }

impl ShapeKind {
    fn area(&self) -> f64 {
        match self {
            ShapeKind::Circle(c) => c.area(),
            ShapeKind::Rect(r) => r.area(),
        }
    }
}

// (2) ジェネリクス: 型はコンパイル時に 1 つに決まる
fn total<S: Shape>(shapes: &[S]) -> f64 { ... }

// (3) dyn: 種類が後から増える・実行時に決まる
fn total_dyn(shapes: &[Box<dyn Shape>]) -> f64 { ... }
```

| | `enum` | ジェネリクス | `dyn Trait` |
|---|---|---|---|
| 種類 | **閉じている**（定義した variant だけ） | 開いている | 開いている |
| 型の違う値を混ぜる | できる | できない | できる |
| 種類を足す | `enum` と全ての `match` を直す（漏れはコンパイラが指摘） | `impl` を足すだけ | `impl` を足すだけ |
| 操作を足す | `match` する関数を足すだけ | trait にメソッドを足し、全実装を直す | 同左 |
| ヒープ確保 | 不要 | 不要 | 多くの場合 `Box` が必要 |
| 呼び出し | `match`（インライン化されうる） | 直接呼び出し | vtable 経由 |
| 具体的な型に戻す | `match` / `if let` で自然にできる | 型がそのまま残っている | `Any` が必要（5 章） |
| 他の crate が種類を足す | できない | できる | できる |

「種類を足しやすい」と「操作を足しやすい」がちょうど逆になる（expression problem と呼ばれる）。

目安:

- **アプリの中で種類が決まっているなら `enum`**。網羅性検査が効き、ダウンキャストも要らない（[`rust-pattern-matching.md`](rust-pattern-matching.md)）
- **呼び出し側が 1 つの型を選ぶなら、ジェネリクス**
- **ライブラリの利用者が種類を足す・実行時の設定で切り替える・クロージャを保存するなら `dyn`**

JS / TS では「クラス階層 + `instanceof`」で書きがちな場面の多くは、Rust では `enum` が向いている。

---

## 9. よくあるエラーと直し方

### コンパイルエラー

| エラー | メッセージ（要約） | 原因 | 直し方 |
|---|---|---|---|
| E0038 | the trait `X` is not dyn compatible | `Self` を返す・ジェネリックメソッド・関連定数・`impl Trait` を返すメソッドなどがある | 該当メソッドに `where Self: Sized`／引数を `&dyn` に／trait を分ける（3 章） |
| E0191 | the value of the associated type `Item` in `Iterator` must be specified | `dyn` で関連型を指定していない | `dyn Iterator<Item = u32>` |
| E0225 | only auto traits can be used as additional traits in a trait object | `dyn A + B` に auto trait 以外を足した | 両方を supertrait に持つ trait を作る（2 章） |
| E0277 | the size for values of type `dyn Shape` cannot be known at compilation time | `dyn Shape` を値として置いた、または `?Sized` の無いジェネリクスに渡した | `Box` / `&` の後ろに置く／境界に `?Sized` を付ける |
| E0277 | the trait bound `Box<dyn Shape>: Shape` is not satisfied | `Box<dyn Shape>` を `S: Shape` に渡した | `as_ref()` で `&dyn Shape` にして `?Sized` で受ける／`impl Shape for Box<S>` を書く（3 章） |
| E0277 | `dyn Shape` cannot be sent between threads safely | `Box<dyn Shape>` をスレッドに渡した | `Box<dyn Shape + Send>` にする（2 章） |
| E0308 | mismatched types（`Vec<Box<Circle>>` と `Vec<Box<dyn Shape>>`） | コンテナの中身はまとめて `dyn` に変換されない | `map(\|c\| c as Box<dyn Shape>)` で要素ごとに変換（1 章） |
| （番号なし） | the `scaled` method cannot be invoked on a trait object | `where Self: Sized` のメソッドを `dyn` 越しに呼んだ | 具体的な型で呼ぶ／`dyn` でも呼べる形のメソッドを別に用意する |
| E0221 | ambiguous associated type `Id` in bounds of `T` | 複数の trait が同名の関連型を持つ | `<T as Account>::Id` |
| E0034 | multiple applicable items in scope | 複数の trait が同名のメソッドを持つ | `<T as Account>::label(t)` |
| （各種） | lifetime may not live long enough / E0310 | 借用を含む値を `Box<dyn Trait>`（`'static`）に入れた | `+ '_` / `+ 'a` を付ける（[`rust-lifetimes.md` §6](rust-lifetimes.md#6-dyn-trait--impl-trait-とライフタイム)） |

### コンパイルは通るが、期待どおりに動かない

| 症状 | 原因 | 直し方 |
|---|---|---|
| `downcast_ref` が常に `None` | `&Box<dyn Shape>` を `&dyn Any` にして、`Box` 自体を `Any` として扱った | `&**s` で中身を `&dyn Shape` にしてから変換する（5 章） |
| `type_id()` が中身の型と一致しない | `Box<dyn Any>` に対して呼び、`Box` の `TypeId` を見た | `(*b).type_id()` |
| `Vec<Box<dyn Shape>>` の処理が遅い | 要素ごとのヒープ確保と間接呼び出し | 種類が決まっているなら `enum`／型ごとに `Vec` を分ける。まず計測する |

---

## 10. 設計の指針

- **型を消すのは、消す理由があるときだけ**: `dyn` は「型の違う値を混ぜる」「実行時に選ぶ」「後から種類が増える」ための道具。それ以外はジェネリクスか `enum` で足りることが多い
- **`dyn` にする trait は小さく、`&self` のメソッドだけで**: `Self` を返す・ジェネリックなメソッドは `where Self: Sized` で分けるか、別の trait にする
- **`dyn` の境界は、使い方から決める**: スレッドに渡すなら `+ Send`、借用を含むなら `+ 'a`。最初から全部に付けない
- **ダウンキャストが増えたら、設計を見直す**: その分岐を trait のメソッドにできないか、`enum` にできないかを先に考える
- **関連型は「入力が決まれば出力の型も決まる」とき**: 決まらないなら型引数。両方を組み合わせる（`Add<Rhs>` + `Output`）こともできる
- **GAT や高度な境界は、使う側が読める範囲で**: 型レベルの工夫は、境界のエラーメッセージを読む人の負担になる

### ステージ2（仕訳・試算表アプリ）でのスケッチ

仕訳の検証ルールを `dyn` で並べる例。ルールは設定によって増減し、利用者がクロージャで足すこともできる、という想定。

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side { Debit, Credit }

#[derive(Debug)]
struct Line { account: u32, side: Side, amount: i64 }

#[derive(Debug)]
struct Entry { lines: Vec<Line> }

trait Rule {
    fn name(&self) -> &str;
    fn check(&self, entry: &Entry) -> Result<(), String>;
}

/// 借方合計と貸方合計が一致すること
struct Balanced;

impl Rule for Balanced {
    fn name(&self) -> &str { "貸借一致" }
    fn check(&self, entry: &Entry) -> Result<(), String> {
        let sum = |side: Side| entry.lines.iter().filter(|l| l.side == side).map(|l| l.amount).sum::<i64>();
        let (debit, credit) = (sum(Side::Debit), sum(Side::Credit));
        if debit == credit { Ok(()) } else { Err(format!("借方 {debit} ≠ 貸方 {credit}")) }
    }
}

/// 名前付きのクロージャもルールとして使えるようにする
struct FnRule<F> { name: &'static str, f: F }

impl<F: Fn(&Entry) -> Result<(), String>> Rule for FnRule<F> {
    fn name(&self) -> &str { self.name }
    fn check(&self, entry: &Entry) -> Result<(), String> { (self.f)(entry) }
}

fn validate(entry: &Entry, rules: &[Box<dyn Rule>]) -> Vec<String> {
    rules
        .iter()
        .filter_map(|r| r.check(entry).err().map(|e| format!("{}: {e}", r.name())))
        .collect()
}

let rules: Vec<Box<dyn Rule>> = vec![
    Box::new(Balanced),
    Box::new(FnRule {
        name: "金額が正",
        f: |e: &Entry| {
            if e.lines.iter().all(|l| l.amount > 0) { Ok(()) } else { Err("0 以下の金額がある".into()) }
        },
    }),
];

let entry = Entry {
    lines: vec![
        Line { account: 101, side: Side::Debit, amount: 1_000 },
        Line { account: 401, side: Side::Credit, amount: 900 },
    ],
};
for msg in validate(&entry, &rules) {
    println!("{msg}");      // 貸借一致: 借方 1000 ≠ 貸方 900
}
```

- `Side` は種類が決まっているので `enum`、`Rule` は増えていくので `dyn`。8 章の使い分けをそのまま当てはめている
- `impl<F: Fn(&Entry) -> Result<(), String>> Rule for F` と直接書くこともできるが、`name()` に返す名前が無いので、`FnRule` で包んで名前を持たせている
- ルールをスレッドで並列に実行するなら、`Vec<Box<dyn Rule + Send + Sync>>` にする
- 金額のオーバーフローや、`Money` 型での区別（[`rust-traits-generics.md` §8](rust-traits-generics.md#8-設計の指針)）はここでは扱っていない

---

## 11. 理解度チェック

答えを見ずに、自分の言葉で説明できるか確かめる（マトリクスの S5 を埋める前に）。

- [ ] 「型を消す」とはどういうことか。消した後に残るものは何か
- [ ] `&dyn Shape` が 16 バイトになる理由。`&str` の 2 つ目の値との違い
- [ ] vtable が (型, trait) の組ごとに 1 つで足りる理由
- [ ] `Box<dyn Shape>` が中身の型を知らなくても drop できる理由
- [ ] `Vec<Box<Circle>>` を `Vec<Box<dyn Shape>>` に代入できない理由と、直し方
- [ ] `Box<dyn Shape>` をスレッドに渡せない理由。`+ Send` を付けると何が変わるか
- [ ] `dyn Display + Debug` が書けない理由と、回避策
- [ ] `fn clone(&self) -> Self` と `fn same(&self, other: &Self) -> bool` が `dyn` 越しに呼べない理由
- [ ] `where Self: Sized` を付けたメソッドは、trait の `dyn` 化と呼び出しにそれぞれどう影響するか
- [ ] `Box<dyn Shape>` を `clone()` できるようにする方法
- [ ] `dyn Shape: Shape` は成り立つが `Box<dyn Shape>: Shape` は成り立たないこと。`?Sized` が必要になる理由
- [ ] supertrait は「継承」とどう違うか
- [ ] upcasting でできることと、できないこと（逆向きの変換）
- [ ] `&Box<dyn Shape>` を `&dyn Any` にすると、`downcast_ref` が常に失敗する理由
- [ ] ダウンキャストを使う前に検討すべきこと
- [ ] `Add<Rhs = Self>` で、`Rhs` が型引数で `Output` が関連型になっている理由
- [ ] `I::Item: Display` と `Iterator<Item = i64>` の違い
- [ ] `<T as Account>::Id` のような完全修飾構文が必要になる場面
- [ ] 関連定数が `dyn` で使えない理由
- [ ] `Box<dyn Iterator>` と書けず、`Item` の指定が必要な理由
- [ ] `Iterator` で「重なり合う `&mut` のウィンドウ」を返せない理由と、GAT で書ける理由
- [ ] 種類を足すとき・操作を足すときに、`enum` と `dyn` のどちらが楽か
- [ ] 仕訳の検証ルールを `dyn` に、貸借区分を `enum` にした理由
