# マクロ — `macro_rules!` と手続きマクロ（S8）

> マトリクスの S8（マクロ）を扱う。これまでのノートで `println!` / `vec!` / `matches!` / `#[derive]` / `#[tokio::main]` を「そういうもの」として使ってきたが、ここで**マクロとは何か、自分で書くとどうなるか**を掘り下げる。
> 前提: [`rust-syntax-overview.md`](rust-syntax-overview.md) の S8（一覧と最小の例）、[`rust-modules-crates.md`](rust-modules-crates.md)（crate ルート・パス・`pub`）、[`rust-pattern-matching.md`](rust-pattern-matching.md)（`match` と網羅性。マクロのルールの選ばれ方と似ている）、[`rust-error-handling.md`](rust-error-handling.md)（`?` と早期 `return`）。
> サンプルコードは `exercises/macros/` にある。**マクロ定義とテストできる部品（`src/lib.rs`）** と **章ごとのデモ（`src/main.rs`）** にファイルを分けてあり、`cargo run -p macros` でそのまま動く（テストは `cargo test -p macros`）。外部 crate は使わない。
> 出力例・エラーメッセージはすべて cargo 1.100.0 での実行結果。エラーになる例はコメントアウトしてあるので、外してエラーメッセージを実際に読むこと。
> マトリクス（`rust-3layer-matrix.md`）の S8 には**このファイルを写さず**、自分の言葉で書くこと。

---

## 目次

0. [前提: マクロは何をするものか](#0-前提-マクロは何をするものか)
1. [標準ライブラリのマクロを読む](#1-標準ライブラリのマクロを読む)
2. [`macro_rules!` の基本](#2-macro_rules-の基本)
3. [フラグメント指定子 — 何を受け取るか](#3-フラグメント指定子--何を受け取るか)
4. [繰り返し `$(...)*`](#4-繰り返し-)
5. [複数のルールと再帰](#5-複数のルールと再帰)
6. [衛生性（hygiene）](#6-衛生性hygiene)
7. [スコープとエクスポート — `#[macro_export]` と `$crate`](#7-スコープとエクスポート--macro_export-と-crate)
8. [デバッグとエラーメッセージ](#8-デバッグとエラーメッセージ)
9. [手続きマクロ — `#[derive]` の正体](#9-手続きマクロ--derive-の正体)
10. [設計の指針とステージ2 のスケッチ](#10-設計の指針とステージ2-のスケッチ)
11. [理解度チェック](#11-理解度チェック)

---

## 0. 前提: マクロは何をするものか

**マクロは「コードを書くコード」**。関数は実行時に値を受け取って値を返すが、マクロは**コンパイル時にトークン（コードの断片）を受け取ってコードを返す**。返したコードは、その場所に書いてあったのと同じように扱われ、そのあとで型検査や借用検査を受ける。

```
ソース ──→ 字句解析（トークン列） ──→ 構文解析 ──→【マクロ展開】──→ 名前解決・型検査・借用検査 ──→ 機械語
```

呼び出しの末尾の `!` は「これは関数ではなくマクロ」という印。関数と並べると違いがはっきりする。

| | 関数 `f(x)` | マクロ `m!(x)` |
|---|---|---|
| いつ動くか | 実行時 | コンパイル時（展開したら消える） |
| 受け取るもの | 型の決まった**値** | **トークン**（式・型・名前・任意の並び） |
| 引数の数 | 固定 | 自由（`println!` は 1 個でも 10 個でもよい） |
| 引数の評価 | 呼ぶ前に 1 回だけ | 展開先に書いた回数だけ（2.4 節） |
| `return` / `?` | 関数自身から抜ける | **呼び出し元の関数から**抜ける |
| 新しい名前を作る | できない | できる（関数・型・テスト関数を量産できる） |

`c0_why_macros` は関数では書けないことを 3 つ並べている:

```rust
println!("{}", 1);
println!("{} {}", 1, 2);        // 引数の数がばらばら
// error: 2 positional arguments in format string, but there is 1 argument
// println!("{} {}", 1);        // 書式と引数の数の食い違いをコンパイル時に検出する

fn parse_amount(s: &str) -> Result<i64, String> {
    let n: i64 = s.parse().map_err(|e| format!("{s:?} は数でない: {e}"))?;
    macros::ensure!(n > 0, format!("{n} は 0 以下"));   // 偽なら parse_amount から Err を返す
    Ok(n)
}
```

```
1
1 2
Ok(1200)
Err("-5 は 0 以下")
Err("\"abc\" は数でない: invalid digit found in string")
```

`ensure!` は次のように展開される。`return` がマクロの**呼び出し元**（`parse_amount`）に書いたのと同じことになるので、関数を抜けられる。

```rust
if !(n > 0) {
    return ::std::result::Result::Err(format!("{n} は 0 以下"));
}
```

**JS との比較**: JS にはコンパイル時にコードを生成する仕組みが言語に無い（Babel のプラグインや TypeScript のデコレータがいちばん近いが、どちらも言語の外のツール）。JS の `console.log` は実行時に可変長の引数を受け取るので、書式と引数の数が合わなくてもそのまま動いてしまう。Rust は可変長引数も実行時の型情報も持たない代わりに、マクロで**コンパイル時に**同じことをして、間違いを実行前に見つける。

**C との比較**: C の `#define` は**文字列（トークン）の置き換え**で、構文を知らない。Rust のマクロは「式」「型」「名前」といった**構文の単位**で受け取り、名前の衝突も起きない（2.3 節・6 章）。

Rust のマクロには 2 種類ある:

| | 宣言的マクロ `macro_rules!` | 手続きマクロ（proc macro） |
|---|---|---|
| 書き方 | パターン → 展開結果、を並べる（`match` に似ている） | Rust の関数で、トークン列を受け取りトークン列を返す |
| 置き場所 | どこでも（関数の中でもよい） | **専用の crate**（`proc-macro = true`）が必要 |
| 例 | `vec!` / `println!` の外側 / `matches!` | `#[derive(Debug)]` / `#[tokio::main]` / `#[test]` 以外の属性 |
| このノート | 1〜8 章 | 9 章（概要のみ） |

---

## 1. 標準ライブラリのマクロを読む

まず、すでに使っているマクロを用途ごとに整理する。

### 1.1 書式: `format!` 系

`format!` / `print!` / `println!` / `eprint!` / `eprintln!` / `write!` / `writeln!` / `panic!` / `assert!` のメッセージは、すべて**同じ書式の文法**を使う（中で `format_args!` を呼んでいる）。

```rust
let account = "売上";
let amount = 12_345;
println!("{account}: {amount}");                                 // 変数名を直接書ける
println!("[{amount:>8}] [{amount:<8}] [{amount:^8}] [{amount:08}]");
println!("{pair:?}");                                            // Debug
println!("{pair:#?}");                                           // 改行・インデント付きの Debug
println!("{:.2} {:x} {:#b}", 1.0 / 3.0, 255, 5);
```

```
売上: 12345
[   12345] [12345   ] [ 12345  ] [00012345]
("売上", 12345)
(
    "売上",
    12345,
)
0.33 ff 0b101
```

| 書き方 | 意味 |
|---|---|
| `{}` / `{:?}` / `{:#?}` | `Display` / `Debug` / 整形した `Debug` |
| `{x}` / `{0}` / `{name}` | 変数を直接 / 位置で / 名前付き引数（`name = ...`）で |
| `{:>8}` `{:<8}` `{:^8}` | 幅 8 で右寄せ・左寄せ・中央 |
| `{:08}` / `{:.2}` | ゼロ埋め / 小数点以下 2 桁 |
| `{:x}` `{:b}` `{:#x}` | 16 進 / 2 進 / `0x` 付き |

- **桁区切り（`1,000`）は書式に無い**。必要なら自分で書く（`lib.rs` の `Yen` の `Display`）
- `{` 自体を出したいときは `{{` と書く
- `write!` は `fmt::Write`（`String` など）や `io::Write`（ファイルなど）に書き込み、`Result` を返す。`String` に書くときは `use std::fmt::Write as _;` が要る
- `{x}` で直接書けるのは**変数名だけ**。`{x.len()}` や `{a + b}` は書けない（引数として渡す）

### 1.2 検査: `assert!` / `matches!` / `dbg!` / `todo!`

```rust
assert_eq!(lines[0], lines[1], "貸借が一致しない: {lines:?}");   // 失敗すると panic。メッセージも書式付き
debug_assert!(lines.iter().all(|&x| x > 0));                    // --release では消える
matches!(kind, Kind::Asset | Kind::Expense)                     // パターンに当てはまれば true
let total = dbg!(lines[0] + lines[1]) * 2;                      // 式と値を表示して、値をそのまま返す
```

```
matches!: 支払家賃は資産か費用か → true
dbg! が返した値 × 2 = 4000
[exercises/macros/src/main.rs:134:17] lines[0] + lines[1] = 2000     ← 標準エラー
```

`dbg!` は**式のテキストそのもの**（`lines[0] + lines[1]`）を表示できる。関数は引数の値しか受け取れないので、これはマクロでなければできない。`dbg!` は所有権ごと受け取って返すので、式の途中にそのまま挟める。消し忘れても困らないように、提出前に `grep dbg!` する習慣をつけるとよい。

| マクロ | いつ使うか | 呼ばれると |
|---|---|---|
| `todo!()` | まだ書いていない（あとで書く） | panic: `not yet implemented` |
| `unimplemented!()` | 実装するつもりがない（trait の一部のメソッドなど） | panic: `not implemented` |
| `unreachable!()` | ここには来ないはず（`match` の残りの腕など） | panic: `internal error: entered unreachable code` |

3 つとも型が `!`（never 型）なので、どんな戻り値の型の場所にも置ける。`todo!()` だけ書いた関数でもコンパイルは通るので、**骨組みを先に書いて型を確かめる**ときに使える。

### 1.3 コンパイル時の情報: `file!` / `env!` / `include_str!` など

```rust
println!("file!/line!: {}:{}", file!(), line!());
println!("module_path!: {}", module_path!());
println!("env!: {} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
println!("cfg!(debug_assertions): {}", cfg!(debug_assertions));
println!("stringify!: {}", stringify!(1 + 2 * x));
const HEADER: &str = concat!("科目", ",", "金額", ",", 2026);
let manifest = include_str!("../Cargo.toml");
```

```
file!/line!: exercises/macros/src/main.rs:154
module_path!: macros
env!: macros 0.1.0
cfg!(debug_assertions): true
stringify!: 1 + 2 * x
concat!: 科目,金額,2026
include_str!: Cargo.toml は 6 行。1 行目は "[package]"
```

| マクロ | 展開されるもの |
|---|---|
| `file!()` / `line!()` / `column!()` | 呼んだ場所のファイル名・行・列 |
| `module_path!()` | 呼んだ場所のモジュールのパス |
| `env!("X")` | **コンパイル時の**環境変数 `X`。無ければコンパイルエラー（`option_env!` なら `Option`） |
| `cfg!(...)` | 条件が成り立つかの `bool`（`#[cfg]` と違ってコードは消えない） |
| `stringify!(...)` | 中のトークンをそのまま文字列にする。**評価しない**（`x` が無くてもよい） |
| `concat!(...)` | リテラルをつなげた `&'static str`（変数は渡せない） |
| `include_str!("path")` / `include_bytes!` | ファイルの中身。パスは**このソースファイルからの相対** |

`env!("CARGO_PKG_VERSION")` は `--version` の表示によく使う。cargo はビルド時に `CARGO_PKG_*` という環境変数を渡してくれる。

---

## 2. `macro_rules!` の基本

### 2.1 いちばん小さいマクロ

```rust
macro_rules! hello {
    () => {                                     // ルール 1: 引数なし
        println!("hello!() が展開された")
    };
    ($name:expr) => {                           // ルール 2: 式を 1 つ
        println!("こんにちは、{}", $name)
    };
}
hello!();
hello!("簿記");
```

```
hello!() が展開された
こんにちは、簿記
```

| 部分 | 名前 | 役割 |
|---|---|---|
| `($name:expr)` | マッチャ（matcher） | 呼び出しの中身がこの形かを調べる。`$name` に式を捕まえる |
| `=> { ... }` | トランスクライバ（transcriber） | 展開結果。`$name` の所に捕まえたものが入る |
| `;` | ルールの区切り | 最後のルールの後ろは省略できる |

`match` と同じく**上から順に**試され、最初に当てはまったルールで展開される。当てはまるルールが 1 つも無ければコンパイルエラー（8 章）。

### 2.2 呼び出しの括弧

マクロの呼び出しは `( )` `[ ]` `{ }` のどれで囲んでもよく、意味は変わらない。

```rust
let a = square!(3);
let b = square![3];
let c = square! { 3 };
```

```
square!() / square![] / square!{} → 9 9 9
```

使い分けは慣習で決まっている:

| 括弧 | 慣習 | 例 |
|---|---|---|
| `( )` | 関数のように使うもの | `println!(...)` / `assert_eq!(...)` |
| `[ ]` | 並びを作るもの | `vec![...]` |
| `{ }` | 文・定義を並べるもの | `macro_rules! x { ... }` / `thread_local! { ... }` / `journal! { ... }` |

`vec!(1, 2)` と書くと、`cargo fmt` が `vec![1, 2]` に直し、`cargo clippy` も `nonstandard_macro_braces` で指摘する。また、文の位置で `{ }` を使うと末尾の `;` を省ける。

### 2.3 Rust のマクロは式をひとかたまりで受け取る

`lib.rs` の `square!`:

```rust
#[macro_export]
macro_rules! square {
    ($x:expr) => {
        $x * $x
    };
}
```

```
square!(7) = 49
square!(1 + 2) = 9
```

C で `#define SQ(x) x*x` と書くと、`SQ(1+2)` は文字列として `1+2*1+2` に置き換わり 5 になる。Rust の `$x:expr` は**構文木の 1 つのかたまり**として捕まえるので、展開しても `(1 + 2) * (1 + 2)` として扱われる。括弧を自分で補う必要はない。

### 2.4 ただし、引数は書いた回数だけ評価される

```rust
let mut it = [3, 4].into_iter();
let v = square!(it.next().unwrap());   // → it.next().unwrap() * it.next().unwrap()
```

```
square!(it.next()) = 12（3 * 4。3 * 3 ではない）
square_once!(it.next()) = 9
```

`$x` を 2 回書いたので、`it.next()` が 2 回呼ばれた。**マクロは値ではなく式のコードを受け取る**ので、展開先に書いた回数だけ実行される。副作用のある式（関数呼び出し・`next()`・`+= 1`）を受け取るマクロでは、最初に 1 回だけ評価して名前を付ける:

```rust
macro_rules! square_once {
    ($x:expr) => {
        match $x {
            v => v * v,      // $x はここで 1 回だけ評価される
        }
    };
}
```

`{ let v = $x; v * v }` でもよい。`match` を使うと**ブロックを作らずに 1 つの式**にできるので、`assert_eq!` など標準ライブラリのマクロもこの形を使っている（`let` は文なので、式の位置に置くには `{ }` で包む必要がある）。

### 2.5 展開結果は 1 つの構文要素でなければならない

マクロの展開結果は、呼んだ位置に合った**1 つの式・文の並び・アイテムの並び**などとして解釈される。`let` を含む複数の文を「式として」返したいときは、ブロックで包む。`btree_map!` のトランスクライバが `{{ ... }}` と二重になっているのはこのため:

```rust
macro_rules! btree_map {
    ($($k:expr => $v:expr),* $(,)?) => {{     // 外側の { } はルールの区切り、内側の { } はブロック式
        #[allow(unused_mut)]                    // 0 組のときは insert が無く、mut が要らないと警告されるため
        let mut m = ::std::collections::BTreeMap::new();
        $( m.insert($k, $v); )*
        m
    }};
}
```

---

## 3. フラグメント指定子 — 何を受け取るか

`$x:expr` の `expr` の部分を**フラグメント指定子**という。「ここにどんな構文のかたまりが来るか」を指定する。

| 指定子 | 受け取るもの | 例 |
|---|---|---|
| `expr` | 式 | `1 + 2` / `f(x)` / `if a { b } else { c }` |
| `ident` | 識別子（名前） | `total` / `Cash` / `fn`（キーワードも当てはまる。`_` は当てはまらない） |
| `ty` | 型 | `i64` / `Vec<String>` / `&'a str` |
| `literal` | リテラル（先頭の `-` も含む） | `42` / `-1` / `"円"` / `true` |
| `pat` | パターン | `Some(x)` / `1..=9` / `A \| B` |
| `path` | パス | `std::collections::HashMap` / `Account::Cash` |
| `block` | ブロック | `{ ... }` |
| `stmt` | 文（末尾の `;` は含まない） | `let x = 1` |
| `item` | アイテム | `fn f() {}` / `struct S;` |
| `meta` | 属性の中身 | `derive(Debug)` / `doc = "..."` |
| `vis` | 可視性（**空でもよい**） | `pub` / `pub(crate)` / （何も無し） |
| `lifetime` | ライフタイム | `'a` / `'static` |
| `tt` | トークン木 1 つ | `x` / `+` / `(…)` / `[…]` / `{…}`（括弧で囲んだものは丸ごと 1 つ） |

よく使うのは `expr` / `ident` / `ty` / `tt` の 4 つ。`tt` は「何でも 1 つ」で、`$($t:tt)*` と書けば「何でも好きなだけ」になる。

### 3.1 どのルールが選ばれるか

```rust
macro_rules! what {
    ($l:literal) => { "literal" };
    ($i:ident)   => { "ident" };
    ($e:expr)    => { "expr" };
    ($($t:tt)*)  => { "tt の並び" };
}
```

```
what!(42)      → literal
what!(-1)      → literal
what!("円")   → literal
what!(total)   → ident
what!(1 + 2)   → expr
what!(a b c)   → tt の並び
what!(fn main) → tt の並び
```

- `-1` は `literal` に当てはまる（`literal` は先頭の `-` を含められる）
- `total` は `ident` のルールで決まる。`total` という変数が無くてもよい。**マクロは名前解決や型検査より前に展開される**ので、名前が何を指すかはこの時点では関係ない
- `total` は `expr` としても読めるが、上にある `ident` のルールが先に当てはまるのでそちらが使われる。**具体的なルールを上に、何でも受け取るルールを下に**書く。`match` の腕の順番と同じ考え方
- `a b c` は `ident` のルールで `a` を読んだ後、余った `b c` が合わないので次のルールへ進む

### 3.2 フラグメントを組み合わせて型を作る: `newtype!`

```rust
#[macro_export]
macro_rules! newtype {
    ($(#[$m:meta])* $vis:vis $name:ident($inner:ty)) => {
        $(#[$m])*
        $vis struct $name(pub $inner);

        impl $name {
            pub fn get(&self) -> $inner { self.0 }
        }
        impl ::std::convert::From<$inner> for $name {
            fn from(v: $inner) -> Self { $name(v) }
        }
    };
}

newtype!(
    /// 金額（円）。浮動小数の誤差を避けるため整数で持つ
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
    pub Yen(i64)
);
```

```
Yen: Yen(1234567) / 1,234,567円 / get() = 1234567
Yen の比較（derive した Ord）: true
Code(510)
```

- doc コメント `/// ...` は `#[doc = "..."]` という属性として扱われるので、`$(#[$m:meta])*` で一緒に受け取れる
- `$vis:vis` は**何も書かなくても当てはまる**。`main.rs` の `newtype!(#[derive(Debug)] Code(u32))` は非公開の型になる
- 同じ形の newtype（`Yen` / `AccountCode` / `JournalId` …）をいくつも作るとき、`get` や `From` を毎回書かずに済む

### 3.3 フラグメントの後ろに置けるもの

`expr` や `ty` の後ろには、**どこで終わるかがはっきりするトークン**しか置けない。

```rust
// error: `$a:expr` is followed by `$b:expr`, which is not allowed for `expr` fragments
// macro_rules! bad { ($a:expr $b:expr) => {}; }
```

`1 - 2` は「`1` と `-2`」とも「`1 - 2`」とも読めてしまうので、Rust は `expr` の後ろに置けるものを `=>` `,` `;` に限っている。

| 指定子 | 後ろに置けるもの |
|---|---|
| `expr` / `stmt` | `=>` `,` `;` |
| `ty` / `path` | `=>` `,` `=` `\|` `;` `:` `>` `[` `{` `as` `where`、または `block` |
| `pat` | `=>` `,` `=` `if` `in`（edition 2021 以降、`\|` は置けない） |
| `ident` / `literal` / `tt` / `lifetime` など | 何でもよい |

`journal!` で `debit Cash 1_000;` のように**空白区切り**にできるのは、`debit` と `Cash` が `ident`、最後の金額だけが `expr` で、その後ろが `;` だから（10 章）。

> **edition 2024 の変更**: `expr` が `const { ... }` ブロックと `_` にも当てはまるようになった。古い挙動が欲しいときは `expr_2021` を使う。普段は気にしなくてよい。

---

## 4. 繰り返し `$(...)*`

### 4.1 書き方

| 書き方 | 意味 |
|---|---|
| `$( ... )*` | 0 回以上 |
| `$( ... )+` | 1 回以上 |
| `$( ... )?` | 0 回か 1 回 |
| `$( ... ),*` | 0 回以上、`,` 区切り（区切りは `;` などでもよい） |
| `$(,)?` | 末尾のカンマがあってもなくてもよい |

マッチャで `$(...)*` で捕まえたものは、トランスクライバでも `$(...)*` の中で使う。**捕まえた回数だけ、中身が繰り返し展開される**。

```rust
macro_rules! btree_map {
    ($($k:expr => $v:expr),* $(,)?) => {{
        let mut m = ::std::collections::BTreeMap::new();
        $( m.insert($k, $v); )*        // 捕まえた組の数だけ insert が並ぶ
        m
    }};
}

macro_rules! sum {
    ($($x:expr),* $(,)?) => {
        0 $(+ $x)*                    // 0 + 1 + 2 + 3。区切り以外のトークン（+）も繰り返しの中に書ける
    };
}
```

```
btree_map!: {"売上": 30000, "家賃": 80000, "現金": 30000}
sum!(1, 2, 3) = 6
sum!() = 0
```

`sum!()` が `0` になるのは、繰り返しが 0 回なので `0` だけが残るから。`0` を先頭に置いておくと、空のときの特別扱いが要らない（`Iterator::fold` の初期値と同じ考え方）。

### 4.2 2 つの変数を同じ繰り返しで使う

```rust
macro_rules! zip_names {
    ($($a:ident)* ; $($b:ident)*) => {
        [$( concat!(stringify!($a), "=", stringify!($b)) ),*]
    };
}
zip_names!(x y z ; p q r)
// error: meta-variable `a` repeats 3 times, but `b` repeats 2 times
// zip_names!(x y z ; p q);
```

```
zip_names!: ["x=p", "y=q", "z=r"]
```

1 つの `$(...)*` の中で `$a` と `$b` を両方使うと、2 つは**組にして**展開される（`Iterator::zip` のような動き）。回数が違うと、呼び出した時点でエラーになる。

### 4.3 入れ子の繰り返し

```rust
macro_rules! totals {
    ($( $name:literal: [$($n:expr),*] )*) => {
        [$( ($name, 0 $(+ $n)*) ),*]
    };
}
totals! { "現金": [100, 200] "売上": [] "家賃": [80] }
```

```
totals!: [("現金", 300), ("売上", 0), ("家賃", 80)]
```

外側の繰り返しで `$name` が、内側の繰り返しで `$n` が回る。トランスクライバでも、マッチャと同じ深さの `$(...)` の中で使わなければならない（`$n` を外側の繰り返しの中に直接書くとエラー）。

---

## 5. 複数のルールと再帰

### 5.1 再帰で「残り」を処理する

```rust
#[macro_export]
macro_rules! max_of {
    ($x:expr $(,)?) => { $x };                             // 1 つなら、それ（再帰の終わり）
    ($x:expr, $($rest:expr),+ $(,)?) => {                   // 2 つ以上なら
        match ($x, $crate::max_of!($($rest),+)) {          // 先頭と「残りの最大」を比べる
            (a, b) => if a >= b { a } else { b },
        }
    };
}

#[macro_export]
macro_rules! count {
    () => { 0usize };
    ($head:tt $($tail:tt)*) => { 1usize + $crate::count!($($tail)*) };
}
```

```
max_of!(3, 9, 4) = 9
max_of!("b", "a") = b
count!(現金 売上 家賃) = 3 → [0, 0, 0]
```

- `max_of!(3, 9, 4)` → `max(3, max_of!(9, 4))` → `max(3, max(9, max_of!(4)))` → `max(3, max(9, 4))`
- `count!(a b c)` は `1usize + 1usize + 1usize + 0usize` に展開される。**定数式**なので、`const N: usize = count!(...)` や配列の長さに使える
- 自分自身を呼ぶときに `$crate::max_of!` と書いているのは、別の crate から使われても正しくこのマクロを指すため（7 章）

再帰には上限（既定 128 段）がある。`count!` に 200 個渡すと:

```
error: recursion limit reached while expanding `$crate::count!`
  = help: consider increasing the recursion limit by adding a `#![recursion_limit = "256"]` attribute to your crate
```

先頭から 1 個ずつ食べていくマクロ（「tt muncher」と呼ばれる）はこの上限に当たりやすい。数が多くなる用途なら、`count!` を `<[()]>::len(&[$(replace!($t ())),*])` のような再帰しない書き方にする方法もあるが、学習中は上限を知っていれば十分。

### 5.2 同じ一覧を何か所にも書かずに済ませる: `define_accounts!`

マクロを使う理由としていちばん多いのがこれ。勘定科目の `enum` を作ると、「コード → 科目」「科目 → 名前」「科目 → 区分」の `match` が何か所にも必要になり、**科目を 1 つ足すたびに全部を直す**ことになる。

```rust
define_accounts! {
    /// このサンプルで使う勘定科目
    pub enum Account {
        Cash    = (100, "現金",     Asset),
        Bank    = (110, "普通預金", Asset),
        Payable = (200, "未払金",   Liability),
        Capital = (300, "資本金",   Equity),
        Sales   = (400, "売上",     Revenue),
        Rent    = (510, "支払家賃", Expense),
    }
}
```

マクロの中身（抜粋）:

```rust
macro_rules! define_accounts {
    (
        $(#[$m:meta])*
        $vis:vis enum $ty:ident {
            $( $variant:ident = ($code:literal, $name:literal, $kind:ident) ),* $(,)?
        }
    ) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        $vis enum $ty { $( $variant ),* }

        impl $ty {
            pub const ALL: [$ty; $crate::count!($($variant)*)] = [$( $ty::$variant ),*];
            pub fn code(self) -> u32 { match self { $( $ty::$variant => $code ),* } }
            pub fn name(self) -> &'static str { match self { $( $ty::$variant => $name ),* } }
            pub fn kind(self) -> $crate::Kind { match self { $( $ty::$variant => $crate::Kind::$kind ),* } }
            pub fn from_code(code: u32) -> Option<Self> {
                match code {
                    $( $code => Some($ty::$variant), )*    // リテラルはパターンとしても使える
                    _ => None,
                }
            }
        }
    };
}
```

```
100 Asset     Debit  現金
110 Asset     Debit  普通預金
200 Liability Credit 未払金
300 Equity    Credit 資本金
400 Revenue   Credit 売上
510 Expense   Debit  支払家賃
from_code(400) = Some(Sales)
from_code(999) = None
```

- 入力は「1 科目 = 1 行」の表になり、科目を足すときはここに 1 行足すだけ
- 生成された `match` は普通の Rust のコードなので、**網羅性の検査もそのまま効く**。同じコードを 2 回書く（`Cash = (100, ...)` と `Bank = (100, ...)`）と、`from_code` の `match` で到達しない腕になり警告が出る
- `count!` で数えた要素数を配列 `ALL` の長さに使っている
- `$kind:ident` で受け取った `Asset` を `$crate::Kind::$kind` に組み立てている。`ident` は**パスの一部**として組み立てに使える

**代わりの方法との比較**: 同じことは `[(Account, u32, &str, Kind); 6]` のような定数の表と、表を検索する関数でも書ける。表で済むなら表のほうが読みやすい。マクロが勝つのは、**`enum` の型そのもの**や `match` を作りたい（コンパイル時に網羅性を検査したい、実行時の検索をなくしたい）とき。

---

## 6. 衛生性（hygiene）

### 6.1 マクロの中の変数は外と混ざらない

```rust
macro_rules! set_total {
    ($v:expr) => {
        let total = $v;
        println!("  マクロの中の total = {total}");
    };
}
let total = 1;
set_total!(99);
println!("set_total!(99) の後の total = {total}（書き換わらない）");
```

```
  マクロの中の total = 99
set_total!(99) の後の total = 1（書き換わらない）
```

展開後のコードは `let total = 99;` を含むので、普通に考えると外の `total` を上書き（シャドーイング）しそうに見える。しかし Rust のマクロは、**マクロの定義の中で書いた名前**と**呼び出し側で書いた名前**を、綴りが同じでも別物として扱う。これを**衛生性（hygiene）**という。

逆向きも同じで、マクロの中から呼び出し側の変数を勝手に見ることはできない:

```rust
macro_rules! read_total {
    () => {
        // error[E0425]: cannot find value `total` in this scope
        // total
        0
    };
}
```

C のマクロにはこの仕組みが無いので、マクロの中の一時変数の名前が呼び出し側の変数と衝突する事故が起きる（そのため `_tmp_x_` のような変わった名前を付ける習慣がある）。

### 6.2 名前を渡せば外の変数を作れる

呼び出し側の変数を作りたい・使いたいときは、**名前を `ident` として渡す**。渡された名前は呼び出し側で書いたものなので、呼び出し側の名前として扱われる。

```rust
macro_rules! set_var {
    ($name:ident, $v:expr) => {
        let $name = $v;
    };
}
set_var!(total, 99);
println!("set_var!(total, 99) の後の total = {total}");
```

```
set_var!(total, 99) の後の total = 99
```

`twice! { n += 1; }`（2.2 節のデモ）で `n` を書き換えられるのも、`n` が呼び出し側のトークンだから。

### 6.3 衛生的なのはローカル変数とラベルだけ

`macro_rules!` の衛生性が効くのは**ローカル変数・ループのラベル・`$crate`** だけ。関数・型・モジュール・マクロの名前は外から見える。

```rust
macro_rules! make_fn {
    () => {
        fn helper() -> &'static str { "マクロが作った関数" }
    };
}
make_fn!();
println!("helper() = {}", helper());
```

```
helper() = マクロが作った関数
```

`newtype!` や `define_accounts!` が型や `impl` を作れるのはこのため。反対に、マクロの中で使う型や関数を呼ぶときに、**呼び出し側にある同じ名前のものを拾ってしまう**危険がある。例えば展開結果に `BTreeMap::new()` と書くと、呼び出し側で `BTreeMap` を `use` していないとエラーになり、呼び出し側が別の `BTreeMap` を定義していればそちらが使われる。だから `lib.rs` のマクロは:

- 標準ライブラリのものは `::std::collections::BTreeMap` / `::std::result::Result::Err` のように**先頭に `::` を付けた完全なパス**で書く（`Ok` / `Some` / `Vec` すら呼び出し側で別のものに置き換えられうる）
- 自分の crate のものは `$crate::Journal` と書く（7 章）

---

## 7. スコープとエクスポート — `#[macro_export]` と `$crate`

### 7.1 `macro_rules!` はテキストの順番で見える

関数や型はファイルのどこに書いても使えるが、`macro_rules!` で定義したマクロは**定義した位置より後ろ**でしか使えない。

```rust
// error: cannot find macro `later` in this scope
// later!();
macro_rules! later {
    () => { "定義の後なら使える" };
}
println!("later!() = {}", later!());
```

- 関数の中で定義したマクロは、その関数（ブロック）の中だけで使える
- モジュールの中で定義したマクロを、親や兄弟のモジュールで使いたいときは、`mod` 宣言に `#[macro_use]` を付ける（ファイルの上のほうで `mod` を宣言する必要がある）。今は次の `#[macro_export]` + パスで使うほうが一般的

### 7.2 crate の外に出す: `#[macro_export]`

`#[macro_export]` を付けたマクロは、**どのモジュールで定義しても crate のルートに置かれる**。他の crate からはパスで使う。

```rust
// main.rs（lib.rs から見ると別の crate）
use macros::{btree_map, journal, square, ...};   // use して使う
println!("{}", macros::square!(5));              // パスで直接呼んでもよい
```

```
macros::square!(5) = 25
```

`lib.rs` の `journal!` が内部で使う `__side!` も `#[macro_export]` している。**展開結果に含まれるマクロは、使う側の crate から呼べなければならない**から。外から使ってほしくない補助マクロは、名前を `__` で始めて `#[doc(hidden)]` を付けておくのが慣習（`tokio` や `serde` も同じことをしている）。

### 7.3 `$crate` — 「このマクロを定義した crate」

```rust
macro_rules! journal {
    (...) => {
        $crate::Journal::new(
            $date, $memo,
            ::std::vec![ $( $crate::Line::new($crate::__side!($side), $crate::Account::$account, $amount) ),+ ],
        )
    };
}
```

マクロは**使う側の crate の中で展開される**。展開結果に `Journal::new` と書いてあると、使う側の crate で `Journal` を探してしまう。`$crate` は展開時に「このマクロを定義した crate」に置き換わる特別な変数で、

- `lib.rs` の中で展開されれば `crate::Journal`
- `main.rs`（別の crate）で展開されれば `::macros::Journal`

になる。だから使う側は `Journal` や `Line` や `__side!` を `use` しなくても `journal!` を呼べる。**`#[macro_export]` するマクロの中で自分の crate のものを指すときは、必ず `$crate::` を付ける**。

| 展開結果の中で指したいもの | 書き方 |
|---|---|
| 自分の crate の型・関数・マクロ | `$crate::Journal` / `$crate::count!` |
| 標準ライブラリ | `::std::vec!` / `::std::option::Option::Some` |
| 呼び出し側の名前 | 引数として受け取る（`$name:ident`） |

---

## 8. デバッグとエラーメッセージ

### 8.1 展開結果を見る

マクロが期待どおりに展開されているかは、`stringify!` で文字列にしてみると分かる。

```rust
macro_rules! show_journal_expansion {
    ($($side:ident $account:ident $amount:expr);+) => {
        stringify!($( Line::new(Side::$side, Account::$account, $amount) ),+)
    };
}
show_journal_expansion!(Debit Cash 1_000; Credit Sales 1_000)
```

```
展開イメージ: Line :: new(Side :: Debit, Account :: Cash, 1_000), Line ::
new(Side :: Credit, Account :: Sales, 1_000)
```

トークンの間に空白が入る（`Line :: new`）が、構造は読める。

本格的に展開結果を見たいときは **`cargo expand`**（`cargo install cargo-expand` で入れる外部ツール）を使う。crate 全体のマクロを展開した Rust のコードを表示してくれるので、`#[derive]` や `#[tokio::main]` が何を生成しているかも読める。ほかに nightly の `trace_macros!(true);` で展開の過程を 1 段ずつ表示する方法もある。

### 8.2 よくあるエラー

**ルールに当てはまらない**:

```rust
// error: no rules expected `1_000`
// let _ = journal!("12-01", "書き忘れ"; Cash 1_000; credit Sales 1_000);
```

`debit` を書き忘れたので、`Cash` が `$side:ident` に当たり、次の `$account:ident` の位置に `1_000` が来て、どのルールにも当てはまらなくなった。エラーは**「マッチャのどこで食い違ったか」**を指す。指された位置の 1 つ前のトークンまでは、どの変数に当たったかを考えると原因が分かる。

**自分でエラーを出す: `compile_error!`**:

```rust
#[macro_export]
macro_rules! __side {
    (debit)  => { $crate::Side::Debit };
    (credit) => { $crate::Side::Credit };
    ($other:tt) => {
        ::std::compile_error!(::std::concat!(
            "借方は debit、貸方は credit と書く（`", ::std::stringify!($other), "` と書かれている）"
        ))
    };
}
```

```rust
// error: 借方は debit、貸方は credit と書く（`dedit` と書かれている）
// let _ = journal!("12-01", "綴り間違い"; dedit Cash 1_000; credit Sales 1_000);
```

`(debit)` のように `$` の付かないトークンをマッチャに書くと、**そのトークンそのもの**に当てはまる。最後の何でも受け取るルールで `compile_error!` を呼べば、「no rules expected」より分かりやすいメッセージを出せる。

**展開後のコードのエラー**:

```rust
// error[E0599]: no variant, associated function, or constant named `Cashh` found for enum `Account` in the current scope
// let _ = journal!("12-01", "科目名の間違い"; debit Cashh 1_000; credit Sales 1_000);
```

`Cashh` は `ident` としては正しいので、マクロの展開は成功する。展開後の `$crate::Account::Cashh` を名前解決するときにエラーになる。**マクロは形しか見ない。名前が存在するか・型が合うかは、展開後の普通のコンパイルで検査される**。

| エラー | どの段階か | 見る所 |
|---|---|---|
| `no rules expected ...` | マクロの照合 | 指されたトークンの直前までで、各 `$x` に何が当たったか |
| `... is followed by ..., which is not allowed` | マクロの**定義** | 3.3 節の表 |
| `meta-variable ... repeats N times, but ... repeats M times` | 展開 | 同じ繰り返しの中の変数の個数 |
| `recursion limit reached` | 展開 | 再帰の段数（5.1 節） |
| 普通のエラー（E0599 など） | 展開**後**のコード | `note: this error originates in the macro ...` の行 |

展開後のエラーには `note: this error originates in the macro ...` という注記が付く。これがあれば「マクロが作ったコードの中のエラー」だと分かる。

---

## 9. 手続きマクロ — `#[derive]` の正体

### 9.1 3 種類の手続きマクロ

手続きマクロは、**トークン列を受け取ってトークン列を返す Rust の関数**。`macro_rules!` のようなパターンではなく、普通の Rust のコードで何でも処理できる。

| 種類 | 呼び方 | 例 |
|---|---|---|
| derive マクロ | `#[derive(Name)]` を `struct` / `enum` に付ける | `Debug` / `Clone` / `serde::Serialize` / `thiserror::Error` |
| 属性マクロ | `#[name]` / `#[name(...)]` をアイテムに付ける | `#[tokio::main]` / `#[tokio::test]` |
| 関数風マクロ | `name!(...)` | `sqlx::query!` / `html!` |

derive マクロは**元のコードに追加する**（`impl` を足す）だけで、元の `struct` は書き換えない。属性マクロは付けた対象を**丸ごと置き換えられる**（`#[tokio::main]` は `async fn main` を普通の `fn main` に書き換える）。

### 9.2 derive が生成するもの

`c9_derive_by_hand` は、`#[derive(Debug)]` が生成するコードとほぼ同じものを手で書いて比べている:

```rust
#[derive(Debug)]
struct Derived { code: u32, name: &'static str }

struct ByHand { code: u32, name: &'static str }

impl std::fmt::Debug for ByHand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ByHand")
            .field("code", &self.code)
            .field("name", &self.name)
            .finish()
    }
}
```

```
derive: Derived { code: 100, name: "現金" }
手書き: ByHand { code: 100, name: "現金" }
derive の {:#?}:
Derived {
    code: 100,
    name: "現金",
}
```

`derive(Debug)` は「フィールドを順に `.field(...)` に渡す `impl`」を、**フィールドの名前と型を読んで**生成している。`macro_rules!` でも似たことはできるが、`struct` の任意の形（ジェネリクス・ライフタイム・`where` 句・属性付きのフィールド）を正しく読むのは非常に難しい。そこで、構文木を読める手続きマクロを使う。

### 9.3 自分で書くとき

手続きマクロはこのリポジトリでは作らない（必要になったときの手がかりだけ書いておく）:

- **専用の crate** が要る。`Cargo.toml` に `[lib] proc-macro = true` と書き、その crate は手続きマクロ以外を `pub` にできない
- 入力のトークン列を構文木に読むのに **`syn`**、出力のコードを組み立てるのに **`quote`** を使うのが定番
- 展開はコンパイラの中で**任意の Rust コードを実行する**ことになる。ビルドが遅くなる・コンパイル時にネットワークやファイルに触れる crate もある、という点は知っておく

| | `macro_rules!` | 手続きマクロ |
|---|---|---|
| 書くコスト | 小さい（同じファイルに書ける） | 大きい（crate を分け、`syn` / `quote` を学ぶ） |
| できること | トークンのパターン照合と置き換え | 何でも（型の構造を読む、外部ファイルを読む…） |
| ビルド時間 | ほぼ増えない | `syn` のビルドを含めて増える |
| 向いている用途 | 定型コードの量産、小さな DSL | `derive`、属性で関数を書き換える |

---

## 10. 設計の指針とステージ2 のスケッチ

### 10.1 指針

1. **まず関数・ジェネリクス・trait で書けないか考える**。マクロは読む人にとって「中で何が起きているか分からない」ものになりやすく、エラーメッセージも分かりにくく、エディタの補完も効きにくい。関数で書けるなら関数にする
2. マクロを使うのは、関数では**できない**ことが要るときだけ:
   - 引数の数が決まっていない（`vec!` / `btree_map!` / `max_of!`）
   - 呼び出し元から `return` したい（`ensure!` / 昔の `try!`。今は `?` がある）
   - 名前を作りたい・同じ一覧から複数の定義を作りたい（`newtype!` / `define_accounts!` / テスト関数の量産）
   - 式のテキストや呼んだ場所の情報が欲しい（`dbg!` / `assert!` / `file!`）
3. **マクロは形を整えるだけにして、検査は普通のコードに任せる**。`journal!` は貸借の一致を検査せず、`Journal::new` に任せる（10.2）。検査をマクロの中に書くと、マクロを通らずに作った値では検査されない
4. 引数は**1 回だけ評価する**（`match $x { v => ... }`）
5. 展開結果の中の名前は `$crate::` と `::std::` で書く
6. 間違った使い方には `compile_error!` で分かりやすいメッセージを出す
7. 他の crate に公開するマクロには、doc コメントと**doctest**（使い方の例がそのままテストになる）を書く。`journal!` の doc コメントの例は `cargo test` のときに実際にコンパイルされて実行される

### 10.2 仕訳を書くための小さな言語: `journal!`

```rust
let rent = 80_000;
journal! {
    "2026-12-25", "家賃（4 分の 1 は未払い）";
    debit  Rent    rent;
    credit Bank    rent / 4 * 3;
    credit Payable rent / 4;
}
```

マクロの定義:

```rust
#[macro_export]
macro_rules! journal {
    ($date:expr, $memo:expr; $( $side:ident $account:ident $amount:expr );+ $(;)?) => {
        $crate::Journal::new(
            $date,
            $memo,
            ::std::vec![
                $( $crate::Line::new($crate::__side!($side), $crate::Account::$account, $amount) ),+
            ],
        )
    };
}
```

- 1 行が `借方/貸方 科目 金額` の並びになり、帳簿の書き方に近い。`Line::new(Side::Debit, Account::Rent, rent)` を並べるより、**間違いに気づきやすい**
- 金額は `expr` なので、`rent / 4 * 3` のような計算も書ける
- `debit` / `credit` 以外の単語は `__side!` が `compile_error!` にする（8.2 節）
- 戻り値は `Result<Journal, JournalError>`。貸借の検査は `Journal::new` の中で `ensure!` を使って行う

```rust
pub fn new(date: impl Into<String>, memo: impl Into<String>, lines: Vec<Line>) -> Result<Self, JournalError> {
    ensure!(lines.iter().any(|l| l.side == Side::Debit), JournalError::NoDebit);
    ensure!(lines.iter().any(|l| l.side == Side::Credit), JournalError::NoCredit);
    for l in &lines {
        ensure!(l.amount.get() > 0, JournalError::NotPositive { account: l.account, amount: l.amount });
    }
    // ...借方・貸方の合計を出して
    ensure!(debit == credit, JournalError::Unbalanced { debit, credit });
    Ok(Journal { ... })
}
```

`c10_journal` は 4 つの仕訳を作り（最後の 1 つは打ち間違いで貸借が合わない）、通ったものだけで試算表を作る:

```
2026-12-01 元入れ
  借方 110 普通預金 500,000円
  貸方 300 資本金 500,000円
2026-12-05 現金売上
  借方 100 現金 30,000円
  貸方 400 売上 30,000円
2026-12-25 家賃（4 分の 1 は未払い）
  借方 510 支払家賃 80,000円
  貸方 110 普通預金 60,000円
  貸方 200 未払金 20,000円
仕訳エラー: 貸借が一致しない（借方 10,000円 / 貸方 1,000円）
-- 試算表 --
借方      30,000円 現金
借方     440,000円 普通預金
貸方      20,000円 未払金
貸方     500,000円 資本金
貸方      30,000円 売上
借方      80,000円 支払家賃
```

試算表が科目コードの順に並ぶのは、`define_accounts!` が `#[derive(PartialOrd, Ord)]` を付けていて、`BTreeMap<Account, Yen>` が**定義した順**に並べるから。

### 10.3 テストの量産

`lib.rs` のテストでは、テスト関数そのものをマクロで作っている:

```rust
macro_rules! code_roundtrip {
    ($( $test_name:ident: $account:ident ),* $(,)?) => {
        $(
            #[test]
            fn $test_name() {
                let a = Account::$account;
                assert_eq!(Account::from_code(a.code()), Some(a));
            }
        )*
    };
}

code_roundtrip! {
    roundtrip_cash: Cash,
    roundtrip_bank: Bank,
    // ...
}
```

ループで 1 つのテストの中で全部確かめると、失敗したときに**どの科目で失敗したか**がテスト名から分からない。マクロでテスト関数を分けておくと、`cargo test` の出力に `roundtrip_sales ... FAILED` のように出る。テストの名前は `ident` として渡している（6.2 節: マクロの中で `concat!` を使って名前を作ることは `macro_rules!` ではできない）。

### 10.4 ステージ2 で使うか

- **使う**: 勘定科目の一覧（`define_accounts!` のような形。科目マスタを外部ファイルから読むことにした時点でやめる）、テストの量産
- **様子を見る**: `journal!`。テストや初期データを書くには便利だが、アプリの本体では仕訳は画面やファイルから**実行時に**入ってくるので、マクロの出番は無い
- **使わない**: 手続きマクロを自作すること。`serde` の `#[derive(Serialize, Deserialize)]` のように、**既存の crate の derive を使う**だけで十分

---

## 11. 理解度チェック

自分の言葉で説明できるか確かめる（答えはこのノートに書いてある）。

- [ ] マクロと関数の違いを 3 つ。マクロはコンパイルのどの段階で展開されるか
- [ ] `println!` が関数ではなくマクロである理由を 2 つ
- [ ] JS の `console.log("%d %d", 1)` と Rust の `println!("{} {}", 1)` で起きることの違い
- [ ] `dbg!` が式のテキストを表示できるのはなぜか。`dbg!` が値を返すことの何が便利か
- [ ] `todo!()` だけ書いた関数がコンパイルできるのはなぜか（型の観点で）
- [ ] マッチャとトランスクライバとは何か。ルールが複数あるとき、どれが選ばれるか
- [ ] C の `#define SQ(x) x*x` と Rust の `square!` で `1 + 2` を渡したときの違いと、その理由
- [ ] `square!(it.next().unwrap())` が 12 になる理由と、1 回だけ評価させる書き方
- [ ] `expr` / `ident` / `ty` / `tt` / `literal` / `vis` がそれぞれ何を受け取るか
- [ ] `what!(total)` が `ident` のルールで決まり、`total` という変数が無くてもよいのはなぜか
- [ ] `($a:expr $b:expr)` が定義できない理由
- [ ] `$(...),*` と `$(...)+` と `$(,)?` の意味。`sum!()` が `0` になる理由
- [ ] 1 つの繰り返しの中で 2 つの変数を使うとき、何が揃っていなければならないか
- [ ] `count!` の展開結果。それが定数として使えるのはなぜか。再帰の上限に当たったらどうするか
- [ ] `define_accounts!` を使うと、科目を 1 つ足すときに何が楽になるか。同じことを定数の表で書く方法と比べて、マクロが勝つのはどんなときか
- [ ] 衛生性とは何か。`set_total!(99)` の後で外の `total` が変わらない理由と、外の変数を作りたいときの書き方
- [ ] 衛生性が効かない名前の種類。そのせいでマクロの中では `::std::...` と書く理由
- [ ] `macro_rules!` で定義したマクロを、定義より前の行で使えない理由
- [ ] `#[macro_export]` したマクロはどこに置かれるか。補助マクロの名前を `__` で始める理由
- [ ] `$crate` が必要な理由。`$crate` が `lib.rs` の中と `main.rs` の中でそれぞれ何に置き換わるか
- [ ] `no rules expected ...` が出たときの読み方。`Cashh` のエラーが「マクロのエラー」ではなく E0599 になる理由
- [ ] `compile_error!` を使うと何が良くなるか
- [ ] derive マクロ・属性マクロ・関数風マクロの違い。derive マクロが元の `struct` を書き換えないこと
- [ ] `#[derive(Debug)]` が生成するコードの形
- [ ] 手続きマクロを作るのに専用の crate が必要なこと。`syn` と `quote` の役割
- [ ] マクロを書く前に考えるべきこと。関数では**できない**ので、マクロを使う場面を 4 つ
- [ ] `journal!` が貸借の検査をせず `Journal::new` に任せる理由
- [ ] テスト関数をマクロで量産すると、ループで確かめるより何が良いか
