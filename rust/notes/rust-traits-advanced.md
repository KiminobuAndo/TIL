# trait とジェネリクス 応用編 — 型で間違いを防ぐ（S5 続々編）

> [`rust-traits-generics.md`](rust-traits-generics.md)（基礎編）と [`rust-trait-objects.md`](rust-trait-objects.md)（`dyn`・関連型・GAT）の続編。両方を読んだ前提で書く。
> HRTB（`for<'a>`）と 2024 edition の `impl Trait` の捕捉（`use<..>`）は [`rust-lifetimes.md`](rust-lifetimes.md) の §6・§7、`Rc` / `Cell` は [`rust-smart-pointers.md`](rust-smart-pointers.md) を参照。
> サンプルコードは `exercises/traits-advanced/` にある。**型の定義（`src/lib.rs`）** と **それを使う側（`src/main.rs`）** にファイルを分けてあり、`cargo run -p traits-advanced` でそのまま動く（テストは `cargo test -p traits-advanced`）。外部 crate は使わない。
> 出力例・エラーメッセージはすべて cargo 1.100.0 での実行結果。エラーになる例はコメントアウトしてあるので、外してエラーメッセージを実際に読むこと。
> マトリクス（`rust-3layer-matrix.md`）の S5 には**このファイルを写さず**、自分の言葉で書くこと。

---

## 目次

0. [前提: 間違った使い方をコンパイルできなくする](#0-前提-間違った使い方をコンパイルできなくする)
1. [const generics — 値を型引数にする](#1-const-generics--値を型引数にする)
2. [`PhantomData` — 使わない型引数](#2-phantomdata--使わない型引数)
3. [typestate — 状態を型で表す](#3-typestate--状態を型で表す)
4. [marker trait と auto trait](#4-marker-trait-と-auto-trait)
5. [coherence — 実装が重ならないことの保証](#5-coherence--実装が重ならないことの保証)
6. [sealed trait と extension trait](#6-sealed-trait-と-extension-trait)
7. [trait の中の `impl Trait` と `async fn`](#7-trait-の中の-impl-trait-と-async-fn)
8. [ジェネリックな API の受け口](#8-ジェネリックな-api-の受け口)
9. [よくあるコンパイルエラーと直し方](#9-よくあるコンパイルエラーと直し方)
10. [設計の指針とステージ2 のスケッチ](#10-設計の指針とステージ2-のスケッチ)
11. [理解度チェック](#11-理解度チェック)

---

## 0. 前提: 間違った使い方をコンパイルできなくする

基礎編では trait を「振る舞いの約束」、ジェネリクスを「型を後から決める仕組み」として扱った。この応用編では、同じ道具を**間違いを防ぐ**ために使う。

| 防ぎたい間違い | 実行時に確かめる書き方 | 型で防ぐ書き方（この章） |
|---|---|---|
| 2×3 行列と 2×3 行列を掛ける | `assert_eq!(a.cols, b.rows)` | `Matrix<R, C>` の大きさを型に入れる（1 章） |
| 仕訳の ID を勘定科目の ID として渡す | 渡された ID を検索して見つからなければエラー | `Id<Account>` と `Id<Journal>` を別の型にする（2 章） |
| 貸借一致を確かめる前に記帳する | `post()` の中で検査して `Err` | `post()` を `Balanced` 状態にしか生やさない（3 章） |
| 円とドルを足す | 通貨コードを比べて `Err` | `Money<Jpy>` と `Money<Usd>` を別の型にする（6 章） |
| 通貨の種類を外から勝手に増やす | 文書で禁止する | sealed trait（6 章） |

型で防ぐと、間違いは**コンパイルエラー**になり、テストを書かなくても起こり得なくなる。代わりに型が複雑になるので、10 章で「どこまでやるか」の目安を書く。

この章のサンプルは「別の crate から使う」ことで違いが出るものが多い（sealed trait、coherence、非公開フィールド）。そのため型は `src/lib.rs` に置き、`src/main.rs` からは `traits_advanced::...` として使っている。

```
exercises/traits-advanced/
├── Cargo.toml     # 依存なし
└── src/
    ├── lib.rs     # Matrix / Id / JournalBuilder / Money / JournalSource / AccountCode と、そのテスト
    └── main.rs    # 各章のデモ（c1_matrix, c2_typed_id, ...）とコメントアウトしたエラー例
```

---

## 1. const generics — 値を型引数にする

### 型引数に「値」を渡す

`<T>` は型を受け取る型引数。`<const N: usize>` は**値**を受け取る型引数。配列 `[T; N]` の長さ `N` がまさにこれで、`[i64; 3]` と `[i64; 4]` は別の型になる。

```rust
/// R 行 C 列の整数行列。大きさが型に入っている
pub struct Matrix<const R: usize, const C: usize> {
    pub data: [[i64; C]; R],
}

impl<const R: usize, const C: usize> Matrix<R, C> {
    /// 転置すると R と C が入れ替わる
    pub fn transpose(&self) -> Matrix<C, R> { /* ... */ }

    /// (R×C) × (C×K) = (R×K)。内側の大きさ C が合わないとコンパイルエラー
    pub fn mul<const K: usize>(&self, rhs: &Matrix<C, K>) -> Matrix<R, K> { /* ... */ }
}
```

```rust
let a = Matrix::new([[1, 2, 3], [4, 5, 6]]); // Matrix<2, 3>（大きさは推論される）
let b = a.transpose();                        // Matrix<3, 2>
let c = a.mul(&b);                            // Matrix<2, 2>
// a.mul(&a); // error[E0308]: mismatched types
```

```
a        = [[1, 2, 3], [4, 5, 6]]
aᵀ       = [[1, 4], [2, 5], [3, 6]]
a × aᵀ   = [[14, 32], [32, 77]]
```

`a.mul(&a)` のエラーは次のように出る。行列の大きさの検査が、普通の型の不一致として報告される。

```
error[E0308]: mismatched types
   = note: expected reference `&Matrix<3, _>`
              found reference `&Matrix<2, 3>`
```

### 関数の const 引数と推論

```rust
fn sum_array<const N: usize>(xs: [i64; N]) -> i64 { xs.iter().sum() }
fn zeros<const N: usize>() -> [i64; N] { [0; N] }

sum_array([1, 2, 3]);     // N = 3 が配列から推論される
sum_array([1, 2, 3, 4]);  // N = 4。別の関数として単相化される
zeros::<3>();             // 引数から推論できないので ::<3> で指定する
```

標準ライブラリにも const generics を使った API がある。長さが型に入るので、結果を `[T; N]` として受け取れる。

```rust
let xs = [10, 20, 30, 40, 50];
if let Some((head, rest)) = xs.split_first_chunk::<2>() {
    // head: &[i64; 2]（長さが型でわかる）、rest: &[i64]
}
let [first, .., last] = xs; // 配列は長さが型でわかるので、このパターンは必ずマッチする（`let` に書ける）
```

```
split_first_chunk::<2> = [10, 20] / [30, 40, 50]
first = 10, last = 50
```

### 制限

| できること | できないこと（安定版で） |
|---|---|
| 整数型・`bool`・`char` を const 引数にする | `String` や自作の `struct` を const 引数にする |
| `N` をそのまま型の中で使う（`[T; N]`、`Matrix<C, R>`） | `N` を**計算**して型に使う（`[T; N + 1]`） |
| `{ 3 }` のような具体的な定数式を渡す | 型引数の値に応じた条件分岐（`where N > 0`） |

`N + 1` のように型引数を計算に使うと、次のエラーになる（`generic_const_exprs` という不安定機能が必要）。

```rust
// fn push<const N: usize>(xs: [i64; N], x: i64) -> [i64; N + 1] { todo!() }
```

```
error: generic parameters may not be used in const operations
   = help: const parameters may only be used as standalone arguments here, i.e. `N`
```

**使いどころ**: 長さが設計上決まっているもの（行列・座標・固定長のバッファ・ハッシュ値の `[u8; 32]`）。長さが入力で変わるなら `Vec` を使う。

---

## 2. `PhantomData` — 使わない型引数

### 型引数は必ずどこかで使う

ID を「何の ID か」で区別したい。中身はどれも `u32` だが、型引数 `T` で区別する。

```rust
// struct BadId<T> { raw: u32 }
```

```
error[E0392]: type parameter `T` is never used
    = help: consider removing `T`, referring to it in a field, or using a marker such as `PhantomData`
```

使っていない型引数はエラーになる。コンパイラは型引数の使われ方から、変性（[`rust-lifetimes.md`](rust-lifetimes.md) の §5）や auto trait（4 章）、drop の扱いを決めるので、「使い方がわからない」型引数は許されない。

`std::marker::PhantomData<X>` は**サイズ 0** のフィールドで、「`X` を使っている」ことだけをコンパイラに伝える。

```rust
use std::marker::PhantomData;

pub struct Id<T> {
    raw: u32,
    _marker: PhantomData<fn() -> T>,
}
```

```rust
let cash: Id<Account> = Id::new(1);
let journal_id: Id<Journal> = Id::new(1);
find_account(&accounts, cash);          // OK
// find_account(&accounts, journal_id); // error[E0308]: mismatched types
```

```
cash       = Id<Account>(1)
journal_id = Id<Journal>(1)
find_account(cash)      = Some("現金")
size_of::<Id<Account>>  = 4 （u32 と同じ）
```

中身は同じ `1` でも、`Id<Account>` が欲しいところに `Id<Journal>` は渡せない。しかも `size_of` は `u32` と同じで、実行時のコストは無い。

### `PhantomData<T>` と `PhantomData<fn() -> T>` の違い

`PhantomData` の中に何を書くかで、「`T` をどう使っているか」の申告が変わる。

| 書き方 | 意味 | `Send` / `Sync` | 典型的な用途 |
|---|---|---|---|
| `PhantomData<T>` | `T` を**所有している** | `T` に従う | `T` の値を生ポインタ越しに持つコンテナ |
| `PhantomData<&'a T>` | `T` を借用している | `&T` に従う | 借用を持つイテレータなど |
| `PhantomData<fn() -> T>` | `T` を**作る**だけで、持たない | 常に `Send + Sync` | ID・単位・状態などのタグ |

ID は `T` の値を持たないので、`fn() -> T` が実態に合う。`T` が `Send` でなくても ID は自由にスレッド間で渡せる。

```rust
const fn assert_send<T: Send>() {}
const fn assert_sync<T: Sync>() {}

struct Owns<T>(PhantomData<T>);

const _: () = {
    assert_send::<Id<Rc<i32>>>(); // fn() -> T なので Rc でも Send
    assert_sync::<Id<Rc<i32>>>();
    assert_send::<Owns<i32>>();
};
// const _: () = assert_send::<Owns<Rc<i32>>>();
```

```
error[E0277]: `Rc<i32>` cannot be sent between threads safely
    = help: within `Owns<Rc<i32>>`, the trait `Send` is not implemented for `Rc<i32>`
note: required because it appears within the type `PhantomData<Rc<i32>>`
note: required because it appears within the type `Owns<Rc<i32>>`
```

`const _: () = { ... };` は「コンパイルが通れば成り立っている」ことを確かめる書き方。テストを実行しなくても、`cargo build` の時点で検査される。

### derive は型引数に境界を付ける

`Id<T>` の `Clone` / `Copy` / `PartialEq` / `Debug` は、derive せずに手で書いている。derive すると困るからである。

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
struct DerivedId<T> {
    raw: u32,
    _marker: PhantomData<fn() -> T>,
}
```

derive は**型引数すべてに同じ trait の境界を付ける**。上の derive は次のように展開される。

```rust
impl<T: Clone> Clone for DerivedId<T> { ... }
impl<T: Copy> Copy for DerivedId<T> {}
impl<T: PartialEq> PartialEq for DerivedId<T> { ... }
```

`Account` は `Copy` でも `PartialEq` でもないので、`DerivedId<Account>` はどちらも実装しない。中身は `u32` だけなのに。

```rust
let d: DerivedId<Account> = DerivedId { raw: 1, _marker: PhantomData };
let moved = d;
// println!("{d:?}");               // error[E0382]: borrow of moved value: `d`
// println!("{}", moved == moved);  // error[E0369]: binary operation `==` cannot be applied to type `DerivedId<Account>`
```

コンパイラもこの事情を知っていて、ヒントで教えてくれる。

```
error[E0382]: borrow of moved value: `d`
note: if all bounds were met, you could clone the value
    = help: consider manually implementing `Clone` to avoid undesired bounds
```

境界の無い実装を手で書けば解決する。

```rust
impl<T> Clone for Id<T> {
    fn clone(&self) -> Self { *self }
}
impl<T> Copy for Id<T> {}
impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool { self.raw == other.raw }
}
```

> **実際にはまった例**: `Money<C: Currency>`（6 章）も最初は `#[derive(Clone, Copy, PartialEq, Eq)]` にしていた。`Jpy` / `Usd` 自身は `Copy` なので `Money<Jpy>` は `Copy` になる。ところが、`C: Currency` しかわからない**ジェネリックな関数の中**では、`Money<C>` を `Copy` として扱えなかった。
>
> ```rust
> fn sum_all<C: Currency>(xs: &[Money<C>]) -> Money<C> {
>     xs.iter().fold(Money::from_minor(0), |acc, &x| acc + x)
>     // error[E0507]: cannot move out of a shared reference
>     //   ... because `x` has type `Money<C>`, which does not implement the `Copy` trait
> }
> ```
>
> 直し方は 2 通りある。(a) `Id<T>` と同じく手で実装する（サンプルはこちら）。(b) `trait Currency: Copy + Eq + ...` のように supertrait で `C` 自身に `Copy` を要求する。**型引数が値として存在しない（`PhantomData` の中にしかいない）なら (a)** が素直。

---

## 3. typestate — 状態を型で表す

### 状態ごとに呼べるメソッドを変える

仕訳は「明細を足す → 貸借一致を確かめる → 記帳する」の順で作る。順番を守らせるために、**状態を型引数**にする。

```rust
pub struct Draft;     // 下書き（サイズ 0）
pub struct Balanced;  // 貸借一致を確認済み（サイズ 0）

pub struct JournalBuilder<S> {
    memo: String,
    lines: Vec<Line>,
    _state: PhantomData<S>,
}
```

`impl` ブロックを状態ごとに分けると、状態によって**生えるメソッド**が変わる。

```rust
// どの状態でも使える
impl<S> JournalBuilder<S> {
    pub fn memo(&self) -> &str { ... }
    pub fn totals(&self) -> (u64, u64) { ... }
}

// 下書きのときだけ
impl JournalBuilder<Draft> {
    pub fn new(memo: impl Into<String>) -> Self { ... }
    pub fn debit(self, account: impl Into<String>, amount: u64) -> Self { ... }
    pub fn credit(self, account: impl Into<String>, amount: u64) -> Self { ... }
    pub fn balance(self) -> Result<JournalBuilder<Balanced>, Unbalanced> { ... }
}

// 貸借一致を確認したあとだけ
impl JournalBuilder<Balanced> {
    pub fn post(self, id: Id<Journal>) -> Journal { ... }
}
```

```rust
let draft = JournalBuilder::new("現金売上")
    .debit("現金", 1000)
    .credit("売上", 1000);
// draft.post(Id::new(1));   // error[E0599]: no method named `post` found for struct `JournalBuilder<Draft>`

let balanced = draft.balance().expect("一致しているはず");
// balanced.debit("現金", 1); // error[E0599]: no method named `debit` found for struct `JournalBuilder<Balanced>`
let journal = balanced.post(Id::new(1));
```

コンパイラは「別の状態にはあるよ」と教えてくれる。

```
error[E0599]: no method named `post` found for struct `JournalBuilder<Draft>` in the current scope
    = note: the method was found for `JournalBuilder<Balanced>`
```

### 状態遷移は `self` を消費する

`debit` / `balance` / `post` はすべて `&mut self` ではなく **`self` を受け取る**。古い状態の値はムーブされて使えなくなるので、「`balance()` したあとに下書きに明細を足す」ことが起こり得ない。

状態を変えるときは、中身を新しい型に移し替える。`PhantomData` はサイズ 0 なので、実際に動くのは `String` と `Vec` のポインタだけ。

```rust
impl<S> JournalBuilder<S> {
    fn into_state<T>(self) -> JournalBuilder<T> {
        JournalBuilder { memo: self.memo, lines: self.lines, _state: PhantomData }
    }
}
```

```
size_of: Draft = 0, JournalBuilder<Draft> = 48, JournalBuilder<Balanced> = 48
```

### 失敗したら元の状態を返す

`balance()` が失敗したとき、下書きを捨ててしまうと呼び出し側はやり直せない。エラーの中に**元の状態の値**を入れて返す。

```rust
pub struct Unbalanced {
    pub debit: u64,
    pub credit: u64,
    pub draft: JournalBuilder<Draft>,
}
```

```rust
match JournalBuilder::new("端数あり").debit("現金", 1000).credit("売上", 980).balance() {
    Ok(_) => unreachable!(),
    Err(e) => {
        println!("エラー: {e}");
        let fixed = e.draft.credit("雑収入", 20).balance(); // 下書きを直して再挑戦
    }
}
```

```
エラー: 貸借が一致しない（借方 1000 / 貸方 980）
直した結果: Ok
```

標準ライブラリにも同じ形がある。`String::from_utf8` の `FromUtf8Error::into_bytes()` は、変換に失敗した `Vec<u8>` を返してくれる。

### typestate が効く条件

| 条件 | 理由 |
|---|---|
| 状態の数が少ない（2〜4 個） | 状態ごとに `impl` を書くので、多いと読めなくなる |
| 状態遷移がコードの流れで決まる | 「ユーザーの入力によって状態が変わる」ならコンパイル時には決まらない |
| 状態を `Vec` などにまとめて入れる必要が無い | `JournalBuilder<Draft>` と `<Balanced>` は別の型なので、同じ `Vec` に入らない |

3 つめを満たさないとき（状態の違う値を一緒に扱いたいとき）は、状態を `enum` のフィールドにする普通の書き方が合う。ステージ2 では「仕訳をファイルから読む」場面がまさにそれで、読んだ時点ではどの状態かわからない。10 章で使い分けを書く。

---

## 4. marker trait と auto trait

### marker trait — メソッドの無い trait

メソッドを 1 つも持たず、「この型はこういう性質を持つ」ことだけを表す trait を **marker trait** という。

| trait | 意味 | 実装の仕方 |
|---|---|---|
| `Sized` | コンパイル時にサイズが決まっている | 自動（`str`・`[T]`・`dyn Trait` 以外のほぼ全部） |
| `Copy` | ビット単位のコピーで複製してよい | `#[derive(Clone, Copy)]` で明示 |
| `Send` | 値の所有権を別スレッドに移してよい | **自動**（auto trait） |
| `Sync` | `&T` を複数スレッドで共有してよい | **自動**（auto trait） |
| `Unpin` | pin した後もムーブしてよい | **自動**（auto trait。async の自前実装で出てくる） |
| `Eq` | `PartialEq` が反射律も満たす（`NaN` が無い） | `#[derive(PartialEq, Eq)]` で明示 |

`Eq` はメソッドを持たないが、「`a == a` が必ず `true`」という**約束**を表す。`HashMap` のキーに `Eq` が要るのはこのため。marker trait は、コンパイラには検査できない約束を型に書き込む道具でもある。

### `Sized` と `?Sized`

型引数には**暗黙に `T: Sized` が付く**。`?Sized` と書くとこれを外せる（「`Sized` でなくてもよい」）。

```rust
fn show<T: fmt::Display + ?Sized>(x: &T) -> String { format!("[{x}]") }
fn show_sized<T: fmt::Display>(x: &T) -> String { format!("[{x}]") }

let s: &str = "現金";
show(s);           // T = str
show_sized(&s);    // T = &str（&str は Sized）
// show_sized(s);  // error[E0277]: the size for values of type `str` cannot be known at compilation time

let d: &dyn fmt::Display = &42;
show(d);           // T = dyn Display
```

```
error[E0277]: the size for values of type `str` cannot be known at compilation time
    = help: the trait `Sized` is not implemented for `str`
note: required by an implicit `Sized` bound in `show_sized`
```

`?Sized` な `T` は必ず**ポインタ越し**（`&T`、`Box<T>`）で扱う。サイズの決まらない値は、引数として値渡しできないから。ポインタのほうは「データの場所 + 長さ（または vtable）」を持つ fat pointer になる。

```
size_of: &String = 8, &str = 16, &[i64] = 16, &dyn Display = 16
```

**使いどころ**: 参照しか受け取らない関数で、`str` や `[T]` も受け付けたいとき。標準ライブラリでは `Box<T: ?Sized>`、`Rc<T: ?Sized>`、`AsRef<T: ?Sized>`、`Borrow<T: ?Sized>`（8 章）などに付いている。

### auto trait — 中身から自動で決まる

`Send` / `Sync` / `Unpin` は **auto trait** で、「フィールドがすべて `Send` なら、その型も `Send`」というように**中身から自動で実装される**。自分で `impl Send for ...` を書くことは普通ない（書くなら `unsafe impl`）。

```rust
// Journal は String と Vec しか持たないので、自動的に Send
let handle = thread::spawn(move || journal.lines().len());

// Rc を含むと、自動的に Send でなくなる
struct Counter { hits: Rc<Cell<u32>> }
// thread::spawn(move || counter.hits.get());
```

```
error[E0277]: `Rc<Cell<u32>>` cannot be sent between threads safely
note: required because `counter.hits` is used within this closure
note: required by a bound in `spawn`
```

auto trait は便利な反面、**フィールドを 1 つ足しただけで、公開している型が `Send` でなくなる**ことがある。ライブラリを作るときは、2 章の `const _: () = assert_send::<T>();` を置いておくと、うっかり壊したときに気づける。

auto trait は `async` で特に効いてくる（7 章）。`async` ブロックが返す future は、`.await` をまたいで持っている変数から `Send` かどうかが決まる。

---

## 5. coherence — 実装が重ならないことの保証

### 1 つの型に 1 つの実装

Rust では、ある型にある trait の実装が**プログラム全体で高々 1 つ**であることが保証される。これを coherence（一貫性）という。基礎編 §6 の orphan rule は、そのためのルールの 1 つ（「trait か型のどちらかは自分の crate のものでないと実装できない」）。

もう 1 つのルールが**実装の重なり禁止**。ブランケット実装で問題になる。

```rust
trait Describe {
    fn describe(&self) -> String;
}

/// Display を実装する型すべてに Describe を与える
impl<T: fmt::Display> Describe for T {
    fn describe(&self) -> String { format!("「{self}」") }
}
```

```
42.describe()            = 「42」
"現金".describe()         = 「現金」
Money::<Jpy>.describe()  = 「JPY 1200」
```

### 自分の型には書ける、他の crate の型には書けない

ブランケット実装に加えて、`Display` を実装していない型に個別の実装を書きたい。

```rust
struct Memo(String); // この crate の型。Display を実装していない

impl Describe for Memo { // OK
    fn describe(&self) -> String { format!("メモ: {}", self.0) }
}
```

`Memo` はこの crate の型なので、`Display` を実装していないことをコンパイラが**確実に知っている**。だから重ならない。

ところが、`Display` を実装していない**他の crate の型**だと同じことが書けない。

```rust
// impl Describe for Vec<i32> { ... }
// impl Describe for Account { ... }   // traits_advanced（lib.rs）も別の crate
```

```
error[E0119]: conflicting implementations of trait `Describe` for type `Vec<i32>`
    = note: upstream crates may add a new impl of trait `std::fmt::Display` for type `std::vec::Vec<i32>` in future versions
```

`Vec<i32>` は今は `Display` を実装していない。しかし標準ライブラリが**将来**実装するかもしれず、そうなるとブランケット実装と重なる。他の crate のバージョンアップでこちらのコードが壊れないように、「将来重なり得るもの」は今の時点で禁止される。

同じ理由で、境界の違うブランケット実装は 2 つ書けない。

```rust
// impl<T: fmt::Debug> Describe for T { ... } // error[E0119]: conflicting implementations of trait `Describe`
```

`Display` と `Debug` の両方を実装する型（`i32` など）で重なるから。

### specialization は無い

他の言語なら「より具体的な実装を優先する」で解決するところだが、Rust の安定版には **specialization（特殊化）が無い**（不安定機能のまま）。回避策は次のどれか。

| 回避策 | 方法 | 代償 |
|---|---|---|
| ブランケット実装をやめる | 型ごとに `impl` を書く（マクロで量産してもよい） | 新しい型ごとに書く必要がある |
| newtype で包む | `struct Wrapper(Vec<i32>)` に実装する（基礎編 §6） | 使う側で包む・ほどく手間 |
| trait を分ける | `DescribeDisplay` と `DescribeCustom` のように別の trait にする | 使う側がどちらかを選ぶ |

**指針**: 公開する trait にブランケット実装を付けると、後から個別の実装を足せなくなる。付けるのは「本当に全部同じでよい」ときに限る（標準ライブラリの `impl<T: Display> ToString for T` が典型）。

---

## 6. sealed trait と extension trait

### sealed trait — 外の crate に実装させない

通貨を trait で表し、`Money<C: Currency>` で通貨ごとに別の型にする（2 章の `Id<T>` と同じ発想）。

```rust
// lib.rs
mod sealed {
    pub trait Sealed {}
}

pub trait Currency: sealed::Sealed {
    const CODE: &'static str;
    const MINOR_UNITS: u32; // 補助単位の桁数（円 0、ドル 2）
}

pub struct Jpy;
pub struct Usd;
impl sealed::Sealed for Jpy {}
impl sealed::Sealed for Usd {}
impl Currency for Jpy { const CODE: &'static str = "JPY"; const MINOR_UNITS: u32 = 0; }
impl Currency for Usd { const CODE: &'static str = "USD"; const MINOR_UNITS: u32 = 2; }
```

仕組みは次の 3 点の組み合わせ。

1. `Currency` は supertrait として `sealed::Sealed` を要求する
2. `Sealed` 自体は `pub` だが、それを入れた `mod sealed` は**非公開**
3. だから外の crate からは `Sealed` を名前で指せず、実装できない。よって `Currency` も実装できない

```rust
// main.rs（別の crate）
struct Eur;
// impl traits_advanced::Currency for Eur { const CODE: &'static str = "EUR"; const MINOR_UNITS: u32 = 2; }
// impl traits_advanced::sealed::Sealed for Eur {}
```

```
error[E0277]: the trait bound `Eur: traits_advanced::sealed::Sealed` is not satisfied
    = note: `Currency` is a "sealed trait", because to implement it you also need to implement
            `traits_advanced::sealed::Sealed`, which is not accessible; this is usually done to
            force you to use one of the provided types that already implement it

error[E0603]: module `sealed` is private
```

コンパイラが「sealed trait」という言葉で説明してくれるほど、定番の書き方になっている。

外の crate から**使う**のは自由。境界として書ける。

```rust
fn sum_all<C: traits_advanced::Currency>(xs: &[Money<C>]) -> Money<C> {
    xs.iter().fold(Money::from_minor(0), |acc, &x| acc + x)
}
```

```
yen = JPY 2000
usd = USD 20.00
```

`Money<Jpy> + Money<Usd>` は、`Add` を「同じ `C` どうし」でしか実装していないので型エラーになる。

```
error[E0308]: mismatched types
    = note: expected struct `Money<Jpy>`
               found struct `Money<Usd>`
```

**sealed にする理由**:

| 理由 | 説明 |
|---|---|
| 実装の種類を crate 側で把握したい | 通貨ごとの丸め・表示を crate が全部知っている前提で書ける |
| 後からメソッドを足しても互換性が壊れない | 外に実装が無いので、必須メソッドを足しても誰も困らない |
| 不変条件を守る | `MINOR_UNITS = 99` のような壊れた実装を作らせない |

標準ライブラリでも、たとえば `std::slice::SliceIndex` が sealed になっている。

### extension trait — 既存の型にメソッドを足す

orphan rule のもとでも、**自分の trait** なら他の crate の型に実装できる。これを使って既存の型にメソッドを足す書き方を extension trait という。名前は `XxxExt` にする慣習がある。

```rust
pub trait LinesExt {
    fn total(&self, side: Side) -> u64;
}

impl LinesExt for [Line] {
    fn total(&self, side: Side) -> u64 {
        self.iter().filter(|l| l.side == side).map(|l| l.amount).sum()
    }
}
```

```rust
use traits_advanced::LinesExt; // use したときだけメソッドが見える
journal.lines().total(Side::Debit);
```

ブランケット実装と組み合わせると、「条件を満たす型すべて」にメソッドを足せる。

```rust
pub trait AmountsExt: Iterator<Item = u64> {
    fn checked_total(mut self) -> Option<u64>
    where
        Self: Sized,
    {
        self.try_fold(0u64, |acc, x| acc.checked_add(x))
    }
}

impl<I: Iterator<Item = u64>> AmountsExt for I {}
```

```
借方合計 = 330, 貸方合計 = 330
checked_total(明細)     = Some(660)
checked_total(あふれる) = None
```

ポイントは次のとおり。

- メソッドは**デフォルト実装だけ**で書き、`impl ... for I {}` は空にする。こうすると実装は 1 か所で済む
- `where Self: Sized` は、`self` を値で受け取るために要る（`Iterator` 自体は `dyn Iterator` にもなるので `Sized` とは限らない。[`rust-trait-objects.md`](rust-trait-objects.md) §3）
- `itertools` crate の `Itertools` trait がこの形の代表例

**注意**: extension trait のメソッドは `use` しないと見えない。「メソッドが無い」というエラー（E0599）が出たら、ヘルプに `use` の提案が出ていないか見る。

---

## 7. trait の中の `impl Trait` と `async fn`

### RPITIT — trait のメソッドが `impl Trait` を返す

Rust 1.75 から、trait のメソッドの戻り値に `impl Trait` を書ける（Return Position Impl Trait In Traits、略して RPITIT）。

```rust
trait Ledger {
    /// 実装ごとに違うイテレータ型を、名前を付けずに返せる
    fn entries(&self) -> impl Iterator<Item = &Journal>;

    /// AFIT: trait の中の async fn
    async fn import(&mut self, src: &impl JournalSource) -> Result<usize, String>;
}

impl Ledger for MemoryLedger {
    fn entries(&self) -> impl Iterator<Item = &Journal> {
        self.journals.iter() // 実際の型は std::slice::Iter<'_, Journal>
    }

    async fn import(&mut self, src: &impl JournalSource) -> Result<usize, String> {
        let fetched = src.fetch().await.map_err(|e| format!("{}: {e}", src.name()))?;
        let n = fetched.len();
        self.journals.extend(fetched);
        Ok(n)
    }
}
```

以前は関連型（`type Entries<'a>: Iterator<Item = &'a Journal> where Self: 'a;`。GAT が必要）で書くしかなかった。RPITIT はその関連型を**コンパイラが裏で作ってくれる**もの、と考えてよい。

`async fn` も同じ。`async fn import(...) -> R` は `fn import(...) -> impl Future<Output = R>` の糖衣構文なので、RPITIT が書けるようになったのと同時に trait の中で使えるようになった（Async Fn In Traits、略して AFIT）。

### 代償 1: `dyn` にできない

戻り値の型が実装ごとに違うので、vtable に載せられない。

```rust
// fn boxed(_: Box<dyn Ledger>) {}
```

```
error[E0038]: the trait `Ledger` is not dyn compatible
note: for a trait to be dyn compatible it needs to allow building a vtable
    = help: consider moving `import` to another trait
    = help: consider moving `entries` to another trait
```

`dyn` で使いたいなら、`Box<dyn Iterator<...>>` / `Pin<Box<dyn Future<...>>>` を返す形にする（[`rust-trait-objects.md`](rust-trait-objects.md) §3 の回避策と同じ）。

### 代償 2: `Send` かどうかを指定できない

trait に `async fn` と書くと、戻り値の future が `Send` かどうかは**実装しだい**になる。ジェネリックなコードからは判断できない。

```rust
fn require_send<T: Send>(t: T) -> T { t }

// fn import_in_background<L: Ledger>(ledger: &mut L, src: &Fixture) {
//     require_send(ledger.import(src));
// }
```

```
error[E0277]: `impl Future<Output = Result<usize, String>>` cannot be sent between threads safely
    = help: the trait `Send` is not implemented for `impl Future<Output = Result<usize, String>>`
```

一方、具体的な型 `MemoryLedger` で呼ぶと通る。具体的な型なら、コンパイラは future の中身を見て `Send` かどうかを判断できる（auto trait は `impl Trait` の向こう側まで漏れる）。

```rust
let imported = block_on(require_send(ledger.import(&source))); // OK
```

tokio の `spawn` のようなマルチスレッドの実行環境は、future に `Send` を要求する。そのため**公開する trait** で `async fn` を書くと、コンパイラが警告を出す。

```rust
pub trait AsyncSource {
    async fn fetch(&self) -> u32;
}
```

```
warning: use of `async fn` in public traits is discouraged as auto trait bounds cannot be specified
    = note: you can suppress this lint if you plan to use the trait only in your own code, or do not care about auto traits like `Send` on the `Future`
    = note: `#[warn(async_fn_in_trait)]` on by default
```

公開 trait では、`async fn` を脱糖した形で書いて `+ Send` を付ける。

```rust
// lib.rs（公開 trait）
pub trait JournalSource {
    fn name(&self) -> &str;
    fn fetch(&self) -> impl Future<Output = Result<Vec<Journal>, String>> + Send;
}
```

`+ Send` を約束しているので、ジェネリックなままでも `Send` とわかる。

```rust
fn fetch_in_background<S: JournalSource + Sync>(src: &S) {
    let fut = require_send(src.fetch()); // OK
    let _ = block_on(fut);
}
```

実装する側は `async fn` で書いてよい。戻り値の future が `Send` でなければ、実装側でコンパイルエラーになる。

```rust
impl JournalSource for Fixture {
    fn name(&self) -> &str { &self.name }

    async fn fetch(&self) -> Result<Vec<Journal>, String> {
        Ok(self.journals.clone())
    }
}
```

| 書く場所 | 書き方 |
|---|---|
| 自分の crate の中だけで使う trait | `async fn` でよい（`Ledger`） |
| 公開する trait | `fn ... -> impl Future<Output = T> + Send`（`JournalSource`） |
| 公開 trait の実装 | `async fn` でよい |

> clippy は `fn ... -> impl Future { async { ... } }` という実装を見つけると、`manual_async_fn` で「`async fn` で書ける」と指摘する。サンプルの `Offline` は脱糖した形を見せるためにあえて書き、`#[allow(clippy::manual_async_fn)]` を付けている。

### 外部ランタイム無しで future を動かす

`async` を試すのに tokio は必須ではない。`std::task::Waker::noop()`（Rust 1.85 以降）を使えば、最小の executor を数行で書ける。

```rust
use std::pin::pin;
use std::task::{Context, Poll, Waker};

pub fn block_on<F: Future>(fut: F) -> F::Output {
    let mut fut = pin!(fut);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v;
        }
        std::thread::yield_now();
    }
}
```

```
import(fixture) = Ok(2)
import(offline) = Err("offline: 接続できない")
entries         = ["売上", "仕入"]
fetch_in_background: OK
```

これは**学習用**である。`Waker::noop()` は起こされても何もしないので、本物の I/O を待つ future では `Pending` のたびに busy loop になる。実際のアプリでは tokio などのランタイムを使う。非同期の詳細は別のノート（`rust-async.md` 予定）で扱う。

---

## 8. ジェネリックな API の受け口

関数の引数の型を少しジェネリックにすると、呼び出し側が楽になる。よく使う 4 つを並べる。

| 引数の型 | 受け取れるもの | 中で使う |
|---|---|---|
| `impl IntoIterator<Item = T>` | 配列・`Vec`・スライスの参照・`Iterator` | `.into_iter()` |
| `impl AsRef<str>` | `&str`・`String`・`&String` | `.as_ref()` で `&str` を借りる |
| `impl Into<String>` | `&str`・`String`・`char` など | `.into()` で `String` を**所有**する |
| `K: Borrow<Q>` | `HashMap<String, _>` を `&str` で引く | 標準ライブラリ側が使う |

### `IntoIterator` — 集まりなら何でも

```rust
pub fn total(amounts: impl IntoIterator<Item = u64>) -> u64 {
    amounts.into_iter().sum()
}

total([1, 2, 3]);                  // 配列
total(vec![10, 20]);               // Vec
total((1..=4).map(|x| x * 10));    // Iterator
```

引数を `&[u64]` にすると、`Iterator` を渡すために一度 `collect` しなければならない。`Vec<u64>` にすると、配列を渡すために `to_vec()` が要る。`IntoIterator` ならどちらも不要。

試算表の関数も同じ形にしている。`&[Journal; 2]` も `&Vec<Journal>` も `IntoIterator<Item = &Journal>` を実装しているので、そのまま渡せる。

```rust
pub fn trial_balance<'a>(
    journals: impl IntoIterator<Item = &'a Journal>,
) -> BTreeMap<AccountCode, i64> { ... }

let tb = trial_balance(&journals);
```

### `AsRef<str>` と `Into<String>` — 借りるか、もらうか

```rust
pub fn normalize(name: impl AsRef<str>) -> String { ... }       // 中で読むだけ → AsRef
pub fn new(memo: impl Into<String>) -> JournalBuilder<Draft> { ... } // 中に保存する → Into
```

- 読むだけなら `AsRef<str>`。`String` を渡されても所有権は使わない
- フィールドに保存するなら `Into<String>`。`String` を渡されれば**そのまま移す**のでコピーが起きず、`&str` を渡されたときだけ確保する

単に `&str` / `String` と書くのに比べて、呼び出し側で `.to_string()` や `&` を書く回数が減る。

### 単相化のコストを抑える: 内側の関数

ジェネリックな関数は、型ごとに別々の関数として単相化される（基礎編 §2）。`normalize` に `&str` / `String` / `&String` を渡すと、関数本体が 3 つ作られる。本体が大きいとバイナリが膨らみ、コンパイルも遅くなる。

標準ライブラリがよく使う対策は、**ジェネリックな薄い外側**と**非ジェネリックな内側**に分けること。

```rust
pub fn normalize(name: impl AsRef<str>) -> String {
    fn inner(name: &str) -> String {
        name.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    inner(name.as_ref())
}
```

単相化されるのは `inner(name.as_ref())` の 1 行だけで、本体は 1 つで済む。`std::fs::read_to_string<P: AsRef<Path>>` も中はこの形になっている。

```
normalize(&str)          = "売上 高"
normalize(&String)       = "現金 及び 預金"
normalize(String)        = "現金 及び 預金"
```

### `Borrow` — `HashMap<String, _>` を `&str` で引ける理由

`HashMap<String, i64>` は `map.get("現金")` と `&str` で引ける。`get` のシグネチャはこうなっている。

```rust
impl<K, V> HashMap<K, V> {
    pub fn get<Q: ?Sized>(&self, k: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq;
}
```

`String: Borrow<str>` なので `Q = str` として `&str` で引ける。4 章の `?Sized` もここで効いている（`str` は `Sized` でない）。

自作のキー型でも、`Borrow<str>` を実装すれば同じことができる。

```rust
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AccountCode(String);

impl Borrow<str> for AccountCode {
    fn borrow(&self) -> &str { &self.0 }
}
```

```rust
let mut by_code: HashMap<AccountCode, i64> = HashMap::new();
by_code.insert(AccountCode::new("現金"), 600);
by_code.get("現金"); // Some(600)
```

`Borrow` の impl を消すと、`get` は `&AccountCode` しか受け取らなくなる。

```
error[E0308]: mismatched types
    = note: expected reference `&AccountCode`
               found reference `&str`
```

**`Borrow` の約束**: `Borrow<Q>` を実装するなら、`Hash` / `Eq` / `Ord` の結果が `Q` 側と**一致していなければならない**。`HashMap` は「`AccountCode` のハッシュ値」と「`str` のハッシュ値」が同じだと信じて検索するからである。`AccountCode` は中の `String` をそのまま derive しているので一致する。大文字小文字を無視する比較などを独自に実装した型には、`Borrow<str>` を実装してはいけない（検索が黙って失敗する）。`AsRef` にはこの約束が無い、というのが 2 つの違い。

---

## 9. よくあるコンパイルエラーと直し方

| エラー | 状況 | 直し方 |
|---|---|---|
| E0392 type parameter `T` is never used | 型引数をフィールドで使っていない | `PhantomData<fn() -> T>` などを足す（2 章） |
| E0382 / E0369（`PhantomData` を持つ型で） | derive が `T: Copy` / `T: PartialEq` を要求している | `Clone` / `Copy` / `PartialEq` を境界なしで手書きする（2 章） |
| E0507 cannot move out of a shared reference（ジェネリックな関数の中で） | 上と同じ。具体的な型では `Copy` だが、`C: Currency` だけでは `Copy` とわからない | 手書きの impl にする、または supertrait で `C: Copy` を要求する（2 章） |
| `generic parameters may not be used in const operations` | `[T; N + 1]` のように型引数を計算に使った | 安定版では書けない。`Vec` を使うか、長さを別の型引数にする（1 章） |
| E0599 no method named `post` found for `JournalBuilder<Draft>` | typestate で、その状態に無いメソッドを呼んだ | note の `the method was found for ...` を見て、状態遷移のメソッドを先に呼ぶ（3 章） |
| E0277 the size for values of type `str` cannot be known | 暗黙の `T: Sized` | 参照で受け取る関数なら `T: ?Sized` を付ける（4 章） |
| E0277 `Rc<...>` cannot be sent between threads safely | auto trait の `Send` が中身から外れた | `Arc` / `Mutex` にする、またはスレッドに渡さない（4 章） |
| E0119 conflicting implementations ... upstream crates may add | ブランケット実装と、他の crate の型への個別実装が将来重なり得る | ブランケット実装をやめる / newtype / trait を分ける（5 章） |
| E0277 the trait bound `X: ...::Sealed` is not satisfied | sealed trait を外から実装しようとした | 仕様。用意された型を使う（6 章） |
| E0599（extension trait のメソッドが無い） | trait を `use` していない | `use crate::XxxExt;`（6 章） |
| E0038 the trait is not dyn compatible（RPITIT / AFIT） | `impl Trait` を返すメソッドがある | `Box<dyn ...>` を返す形の trait を別に用意する（7 章） |
| E0277 `impl Future<...>` cannot be sent between threads safely | trait の `async fn` の future が `Send` とわからない | 公開 trait は `-> impl Future<Output = T> + Send` で書く（7 章） |
| warning: use of `async fn` in public traits is discouraged | 公開 trait に `async fn` を書いた | 同上。自分の crate だけで使うなら `#[allow(async_fn_in_trait)]` でもよい |
| E0308 expected `&AccountCode`, found `&str` | `HashMap` のキー型が `Borrow<str>` を実装していない | `impl Borrow<str>` を足す（`Hash` / `Eq` が一致する場合だけ）（8 章） |

---

## 10. 設計の指針とステージ2 のスケッチ

### 指針

1. **まず `enum` と実行時検査で書く。型で防ぐのは、間違いが実際に起きた・起きそうな所だけにする**。typestate や `PhantomData` は型を複雑にし、エラーメッセージも読みにくくする
2. **「混ぜると壊れる、同じ表現の値」には newtype か `PhantomData` のタグを付ける**。ID・通貨・単位が典型。中身が同じ `u32` / `i64` だからこそ混ざる
3. **`PhantomData` を持つ型は derive を疑う**。`Clone` / `Copy` / `PartialEq` / `Debug` は境界なしで手書きするのが基本
4. **状態遷移の順番を守らせたい、かつ状態が少ないなら typestate**。失敗したときは元の状態の値をエラーに入れて返す
5. **公開する trait は「実装させたいか」で sealed にするか決める**。sealed なら後からメソッドを足しても互換性が壊れない
6. **公開 trait のブランケット実装は慎重に**。後から個別の実装を足せなくなる
7. **公開 trait に `async fn` を書かない**。`-> impl Future<Output = T> + Send` にする
8. **引数は `impl IntoIterator` / `impl AsRef<str>` / `impl Into<String>` で広く受け、本体は非ジェネリックな内側の関数に任せる**

### ステージ2（仕訳・試算表アプリ）でのスケッチ

どこに何を使うかの見当。**全部入れるのではなく**、必要になったものから足す。

| 場面 | 使うもの | 理由 |
|---|---|---|
| 勘定科目 ID・仕訳 ID | `Id<T>`（`PhantomData<fn() -> T>`） | 混同すると黙って別の科目に記帳される |
| 金額 | まずは `i64` の newtype（円のみ）。多通貨になったら `Money<C>` | 多通貨はステージ2 の範囲外。過剰な設計を避ける |
| 仕訳の作成（コードから組み立てる場合） | `JournalBuilder<Draft / Balanced>` | 「貸借一致してから記帳」をコンパイル時に守らせる |
| 仕訳の読み込み（CSV から） | typestate は**使わない**。`Journal::new(lines) -> Result<Journal, _>` | 読んだ時点では状態がわからない。コンストラクタで検査する（[`rust-error-handling-advanced.md`](rust-error-handling-advanced.md) §10） |
| 入力元（CSV / JSON / テスト用） | `JournalSource` のような trait | 実装を差し替えてテストできる。同期 I/O で足りるうちは `async` にしない |
| 試算表の集計 | `impl IntoIterator<Item = &Journal>` を受ける関数 | `Vec` でもフィルタした `Iterator` でも渡せる |
| 勘定科目コードのマップ | `AccountCode` + `Borrow<str>` | 文字列のまま引ける |

```rust
// 試算表のイメージ（サンプルの trial_balance と同じ形）
let tb = trial_balance(&journals);
for (code, balance) in &tb {
    println!("  {code:<4} {balance:>6}");
}
assert_eq!(tb.values().sum::<i64>(), 0); // 貸借一致なら合計は 0
```

```
試算表:
  仕入      400
  売上    -1000
  現金      600
  合計        0
  tb.get("現金") = Some(600)
```

---

## 11. 理解度チェック

答えを見ずに、自分の言葉で説明できるか確かめる（マトリクスの S5 を埋める前に）。

- [ ] `Matrix<2, 3>` と `Matrix<3, 2>` の掛け算が型エラーになる仕組み
- [ ] `fn push<const N: usize>(xs: [i64; N]) -> [i64; N + 1]` が安定版で書けない理由
- [ ] 使わない型引数がエラー（E0392）になるのはなぜか。`PhantomData` は何を伝えるか
- [ ] `PhantomData<T>` と `PhantomData<fn() -> T>` で、`Send` / `Sync` がどう変わるか
- [ ] `#[derive(Clone, Copy)]` を `PhantomData` を持つ型に付けると何が起きるか。直し方を 2 通り
- [ ] typestate で、状態遷移のメソッドが `&mut self` ではなく `self` を受け取る理由
- [ ] `balance()` が失敗したとき、エラーに下書きを入れて返すのはなぜか
- [ ] typestate を使うべきでない場面を 1 つ（ステージ2 の例で）
- [ ] 型引数に暗黙に付く境界は何か。`?Sized` を付けると何が受け取れるようになり、何ができなくなるか
- [ ] auto trait とは何か。フィールドを 1 つ足しただけで公開型が `Send` でなくなる例
- [ ] `impl<T: Display> Describe for T` があるとき、自分の型には `Describe` を個別に実装できて、`Vec<i32>` にはできない理由
- [ ] specialization が無い Rust で、ブランケット実装と個別の実装を両立させる方法
- [ ] sealed trait の 3 つの部品。外の crate ができること・できないこと
- [ ] extension trait のメソッドが「見つからない」と言われたときに最初に確認すること
- [ ] RPITIT / AFIT を使った trait が `dyn` にできない理由
- [ ] 公開 trait に `async fn` を書くと警告されるのはなぜか。どう書き換えるか
- [ ] `impl AsRef<str>` と `impl Into<String>` の使い分け
- [ ] ジェネリックな関数の中に非ジェネリックな `inner` 関数を置く理由
- [ ] `HashMap<String, V>` を `&str` で引ける仕組み。`Borrow` を実装するときに守るべき約束
