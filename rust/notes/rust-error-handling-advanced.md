# エラーハンドリング 応用編 — `thiserror` / `anyhow` / 終了の仕方（S4 続編）

> [`rust-error-handling.md`](rust-error-handling.md)（基礎編: `Option` / `Result` / `?` / 手書きの独自エラー型 / `panic!`）の続編。基礎編を読んだ前提で書く。
> モジュールと `lib.rs` / `main.rs` の同居は [`rust-modules-crates.md`](rust-modules-crates.md)、`Iterator` のメソッドは [`rust-iterators.md`](rust-iterators.md) を参照。
> サンプルコードは `exercises/errors-advanced/` にある。**ライブラリ側（`src/lib.rs`）** と **アプリ側（`src/main.rs`）** にファイルを分けてあり、`cargo run -p errors-advanced` でそのまま動く（テストは `cargo test -p errors-advanced`）。終わり方の例（6・7 章）は `-- fail` / `-- exit` / `-- panic` の引数で切り替える。
> 出力例はすべて cargo 1.100.0 / thiserror 2.0.21 / anyhow 1.0.105 での実行結果。エラーになる例はコメントアウトしてあるので、外してエラーメッセージを実際に読むこと。
> マトリクス（`rust-3layer-matrix.md`）の S4 には**このファイルを写さず**、自分の言葉で書くこと。

---

## 目次

0. [前提: ライブラリのエラーとアプリのエラー](#0-前提-ライブラリのエラーとアプリのエラー)
1. [`Error` trait をもう一度](#1-error-trait-をもう一度)
2. [`thiserror` — ライブラリ側のエラー型を作る](#2-thiserror--ライブラリ側のエラー型を作る)
3. [`anyhow` — アプリ側でまとめて文脈を足す](#3-anyhow--アプリ側でまとめて文脈を足す)
4. [lib と app の境界をどう引くか](#4-lib-と-app-の境界をどう引くか)
5. [繰り返し処理とエラー](#5-繰り返し処理とエラー)
6. [`main` の終わり方と終了コード](#6-main-の終わり方と終了コード)
7. [`panic` の仕組み](#7-panic-の仕組み)
8. [テストとエラー](#8-テストとエラー)
9. [よくあるコンパイルエラーと直し方](#9-よくあるコンパイルエラーと直し方)
10. [設計の指針とステージ2 のスケッチ](#10-設計の指針とステージ2-のスケッチ)
11. [理解度チェック](#11-理解度チェック)

---

## 0. 前提: ライブラリのエラーとアプリのエラー

基礎編の 7 章で「ライブラリ的なコードは具体的なエラー型、アプリの上の方は `Box<dyn Error>`」と書いた。この続編はその 1 行を詳しく掘り下げる。

エラーを**受け取った側が何をするか**で、求められる性質が変わる。

| | ライブラリのエラー | アプリのエラー |
|---|---|---|
| 受け取る人 | 別のコード（呼び出し元） | 人間（利用者・開発者） |
| 受け取った側がすること | 種類で分岐する（再試行・既定値・別の処理） | 表示して終わる / ログに残す |
| 必要な性質 | **種類が型でわかる**（`match` できる） | **文脈が十分**（何をしていて失敗したか） |
| 典型的な型 | 独自の `enum` | `anyhow::Error`（≒ `Box<dyn Error + Send + Sync>`） |
| 作るのに使う crate | `thiserror` | `anyhow` |

サンプル crate はこの区別をファイル構成でそのまま表している。

```
exercises/errors-advanced/
├── Cargo.toml     # [dependencies] thiserror = "2.0.21", anyhow = "1.0.105"
└── src/
    ├── lib.rs     # ライブラリ側: 仕訳の型・パース・検証。thiserror の具体的なエラー型を返す
    └── main.rs    # アプリ側: anyhow で文脈を足し、最上位で 1 回だけ表示する
```

`main.rs` からは `errors_advanced::parse_journal` のように**別の crate として**ライブラリを使う（package 名の `-` は crate 名では `_` になる）。この「別の crate」という点が 4 章の `#[non_exhaustive]` で効いてくる。

依存の追加はコンテナ内で行う。

```bash
cargo add thiserror anyhow -p errors-advanced
```

---

## 1. `Error` trait をもう一度

`thiserror` も `anyhow` も、標準ライブラリの `std::error::Error` trait の上に作られている。まずこれを正確に押さえる。

```rust
pub trait Error: Debug + Display {
    fn source(&self) -> Option<&(dyn Error + 'static)> { None } // 原因（1 つ下のエラー）
    // 他は非推奨か不安定なメソッド
}
```

`Error` を実装するには `Debug` と `Display` の実装が先に必要。中身として自分で書くのは実質 `source()` だけ。

### `Display` と `Debug` は読み手が違う

```rust
let err = parse_line("借,現金,12x").unwrap_err();
println!("Display: {err}");
println!("Debug  : {err:?}");
// Display: 金額が読めない: "12x"
// Debug  : Amount { raw: "12x", source: ParseIntError { kind: InvalidDigit } }
```

| | 読み手 | 書き方 |
|---|---|---|
| `Display`（`{}`） | 利用者 | 1 文。小文字始まり・句点なしが Rust の慣習（日本語なら短い 1 文）。**原因の文言は含めない** |
| `Debug`（`{:?}`） | 開発者 | `#[derive(Debug)]` で十分。中身がすべて見える |

### `source()` で原因の連鎖をたどる

基礎編の `print_chain` をそのまま使う。

```rust
fn print_chain(e: &dyn Error) {
    println!("error: {e}");
    let mut cur = e.source();
    while let Some(cause) = cur {
        println!("  caused by: {cause}");
        cur = cause.source();
    }
}

let err = parse_journal("借,現金,1000\n貸,売上,12x").unwrap_err();
print_chain(&err);
// error: 2 行目を読めない
//   caused by: 金額が読めない: "12x"
//   caused by: invalid digit found in string
```

エラーは**層ごとに 1 つずつ情報を足した連結リスト**になっている。各層の `Display` は自分の層の情報だけを言い、下の層の文言は `source()` に任せる。`Display` に原因の文言まで入れると、連鎖を表示したときに同じ文が 2 回出る（基礎編 4 章のチェック項目の理由がこれ）。

### `Send + Sync + 'static` が要る理由

```rust
/// エラー型が Send + Sync + 'static を満たすかをコンパイル時に確かめる
fn assert_error<T: Error + Send + Sync + 'static>() {}

assert_error::<ParseLineError>();
assert_error::<JournalError>();
assert_error::<LedgerError>();
```

呼んでも何も起きない関数だが、条件を満たさない型を渡すと**コンパイルエラー**になる。型の性質をテストする定番の書き方。

| 境界 | 必要な理由 |
|---|---|
| `Send` | エラーを別スレッドに渡せる（`thread::spawn` の戻り値、async のタスク） |
| `Sync` | `&エラー` を複数スレッドから見られる |
| `'static` | 借用を含まない。`downcast_ref`（下記）が使える条件で、関数から長く持ち出せる |

`anyhow::Error` に入れられるのはこの 3 つを満たす型だけ。エラー型のフィールドに `Rc` や `&str`（借用）を入れると満たさなくなるので、所有した `String` にしておく。

### `downcast_ref` — 消した型を取り戻す

```rust
let boxed: Box<dyn Error> = Box::new(parse_line("右,現金,1").unwrap_err());
boxed.downcast_ref::<ParseLineError>() // Some(Side("右"))
boxed.downcast_ref::<JournalError>()   // None
```

`Box<dyn Error>` は中身の型を忘れているが、実行時の型情報（`TypeId`）は残っている。`downcast_ref::<T>()` は「中身が `T` なら `Some(&T)`」を返す。これが使えるのは `'static` な型だけ。

**JS との違い**: JS の `catch (e)` で `e instanceof CalcError` と調べるのに近い。ただし Rust では `downcast` は**最後の手段**で、型で分岐したいなら最初から `enum` を返すべき（4 章）。

---

## 2. `thiserror` — ライブラリ側のエラー型を作る

`thiserror` は `#[derive(Error)]` と属性から `Display` / `Error` / `From` の実装を生成する。生成されるのは**基礎編 4 章で手書きしたのと同じコード**なので、実行時のコストは無く、公開 API にも `thiserror` の型は出てこない（使う側は `thiserror` を知らなくてよい）。

### 基本: `#[error("...")]` で `Display` を書く

```rust
use std::num::ParseIntError;
use thiserror::Error;

/// 1 行をパースするときの失敗
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ParseLineError {
    // {0} はタプルバリアントの 0 番目のフィールド
    #[error("列が {0} 個しかない（借貸,科目,金額 の 3 個が必要）")]
    Columns(usize),

    // {0:?} のように書式指定も使える
    #[error("借貸の欄が不正: {0:?}（\"借\" か \"貸\"）")]
    Side(String),

    // 名前付きフィールドは {raw} で参照する。
    // #[source] を付けたフィールドが source() の戻り値になる（Display には含めない）
    #[error("金額が読めない: {raw:?}")]
    Amount {
        raw: String,
        #[source]
        source: ParseIntError,
    },
}
```

```
"借,現金"     → 列が 2 個しかない（借貸,科目,金額 の 3 個が必要）
"右,現金,1"   → 借貸の欄が不正: "右"（"借" か "貸"）
"借,現金,-5"  → 金額が読めない: "-5"
```

`#[error("...")]` の中は `format!` と同じ書式。フィールドは `{0}` / `{name}` で参照する。

### 属性の一覧

| 書き方 | 生成されるもの | 使いどころ |
|---|---|---|
| `#[error("...")]` | `Display` | すべてのバリアント（または struct）に必須 |
| `#[source] field` | `source()` がこのフィールドを返す | 原因を持つが、`?` での自動変換はさせたくないとき |
| `#[from] field` | `From<フィールドの型>` + `source()` | 下位のエラーを `?` でそのまま包みたいとき。`#[source]` を兼ねる |
| `#[error(transparent)]` | `Display` も `source()` も中身に丸投げ | 自分では何も言うことがないラッパー |

フィールド名が `source` なら `#[source]` は省略できる（上の例では明示のために付けている）。

### `#[from]` と `#[source]` の使い分け

ライブラリ全体のエラーをまとめる型:

```rust
/// このライブラリの公開関数が返すエラーの総まとめ
#[derive(Debug, Error)]
pub enum LedgerError {
    // 文脈（何行目か）を足して包む。#[from] ではないので ? で自動変換はされない
    #[error("{line_no} 行目を読めない")]
    Parse {
        line_no: usize,
        #[source]
        source: ParseLineError,
    },

    // transparent: 自分は何も言わず、Display も source() も中身にそのまま委ねる
    #[error(transparent)]
    Journal(#[from] JournalError),

    // #[from]: From<io::Error> を生成する（? で自動変換される）。#[from] は #[source] も兼ねる
    #[error("ファイルを読めない")]
    Io(#[from] std::io::Error),
}
```

`Parse` に `#[from]` を付けないのは、**行番号という文脈を必ず足させたい**から。`#[from]` があると `parse_line(s)?` と書くだけで変換が通ってしまい、行番号を付け忘れる。`#[from]` を付けなければ `?` は型エラーになるので、`map_err` で包むことをコンパイラが強制してくれる。

```rust
pub fn parse_journal(text: &str) -> Result<Journal, LedgerError> {
    let lines = text
        .lines()
        .enumerate()
        .filter(|(_, s)| !s.trim().is_empty() && !s.trim_start().starts_with('#'))
        .map(|(i, s)| {
            parse_line(s).map_err(|source| LedgerError::Parse { line_no: i + 1, source })
        })
        .collect::<Result<Vec<_>, _>>()?; // 1 つでも Err があればその Err
    Ok(Journal::new(lines)?) // JournalError → LedgerError（#[from] による変換）
}

pub fn read_journal(path: impl AsRef<Path>) -> Result<Journal, LedgerError> {
    let text = fs::read_to_string(path)?; // io::Error → LedgerError::Io
    parse_journal(&text)
}
```

逆に `#[from]` を付けてよいのは、**包むときに足す情報が無い**ものに限る。`#[from]` が付けられるのは、その型を持つバリアント 1 つだけ（同じ `io::Error` を「読み込み失敗」と「書き込み失敗」に分けたいなら、どちらも `#[source]` にして `map_err` で包む）。

### `transparent` の振る舞い

```rust
let e = parse_journal("借,現金,1000\n貸,売上,900").unwrap_err();
println!("{e}");                 // 貸借が一致しない（借方 1000 / 貸方 900）
println!("{}", e.source().is_some()); // false

let e = read_journal("no-such-file.csv").unwrap_err();
println!("{e}");                 // ファイルを読めない
println!("{}", e.source().unwrap()); // No such file or directory (os error 2)
```

`transparent` の `Journal` は、`LedgerError` という層が**存在しないかのように**見える（`Display` は中身の文言、`source()` は中身の `source()` = `None`）。一方 `Io` は「ファイルを読めない」という層を 1 つ足し、OS の文言は `source()` に回っている。

### 手書きとの対応

基礎編 4 章の `CalcError` で手書きしたものとの対応:

| 手書き（基礎編） | `thiserror` |
|---|---|
| `impl fmt::Display for E { fn fmt(..) { match self { .. => write!(f, "...") } } }` | 各バリアントに `#[error("...")]` |
| `impl Error for E { fn source(&self) -> .. { match self { E::Parse(e) => Some(e), _ => None } } }` | `#[source]` または `#[from]` |
| `impl From<ParseIntError> for E { fn from(e) -> Self { E::Parse(e) } }` | `#[from]` |

まず基礎編の手書きで仕組みを理解し、定型コードが面倒になったら `thiserror` に置き換える、という順で使う。

---

## 3. `anyhow` — アプリ側でまとめて文脈を足す

`anyhow::Error` は「`Error + Send + Sync + 'static` なら何でも入る箱」。基礎編の `Box<dyn Error>` を強化したもので、次の 3 点が加わる。

- **文脈（context）を足せる**: 下のエラーを `source` にして、上に 1 文を積む
- **表示の書式が揃っている**: `{}` / `{:#}` / `{:?}` で連鎖の見せ方を選べる
- **便利なマクロ**: `bail!` / `ensure!` / `anyhow!`

`anyhow::Result<T>` は `Result<T, anyhow::Error>` の別名。

### `context` / `with_context` — ライブラリが知らない文脈を足す

ライブラリの `parse_journal` は「何行目か」は知っているが、「どの仕訳を取り込もうとしていたか」は知らない。それを知っているのはアプリ側なので、アプリ側で足す。

```rust
use anyhow::Context; // context() / with_context() を Result に生やす trait

/// どの仕訳か（id）という、ライブラリが知らない文脈を足す
fn import_one(id: u32, text: &str) -> anyhow::Result<Journal> {
    let j = parse_journal(text).with_context(|| format!("仕訳 #{id} を取り込めない"))?;
    Ok(j)
}

let err = import_one(7, "借,現金,1000\n貸,売上,12x").unwrap_err();
print_chain(&*err); // &*err の理由は 9 章 (b)
// error: 仕訳 #7 を取り込めない
//   caused by: 2 行目を読めない
//   caused by: 金額が読めない: "12x"
//   caused by: invalid digit found in string
```

層ごとに 1 文ずつ情報が積まれている。上から読むと「何をしようとして → どこで → なぜ」失敗したかがわかる。

| | 引数 | 使いどころ |
|---|---|---|
| `.context("固定の文")` | 表示できる値そのもの | 文言が固定のとき |
| `.with_context(\|\| format!(..))` | 文言を作るクロージャ | `format!` するとき。**失敗したときだけ**文字列を作るので無駄がない（`unwrap_or` と `unwrap_or_else` の関係と同じ） |

`Context` trait は `Option` にも実装されているので、`opt.context("見つからない")?` で `None` をエラーにできる。

`chain()` で連鎖をイテレータとして取り出すこともできる（先頭は自分自身）。

```rust
let causes: Vec<String> = err.chain().map(|c| c.to_string()).collect();
// ["仕訳 #7 を取り込めない", "2 行目を読めない", "金額が読めない: \"12x\"", "invalid digit found in string"]
```

### 3 つの表示書式

同じエラーを書式だけ変えて表示する。

```rust
println!("{err}");
println!("{err:#}");
println!("{err:?}");
```

```
--- {} ---
仕訳 #7 を取り込めない
--- {:#} ---
仕訳 #7 を取り込めない: 2 行目を読めない: 金額が読めない: "12x": invalid digit found in string
--- {:?} ---
仕訳 #7 を取り込めない

Caused by:
    0: 2 行目を読めない
    1: 金額が読めない: "12x"
    2: invalid digit found in string
```

| 書式 | 出るもの | 使いどころ |
|---|---|---|
| `{}` | 一番外側の 1 文だけ | 利用者に短く見せる |
| `{:#}` | 連鎖を `: ` でつないだ 1 行 | ログの 1 行、CLI のエラー表示 |
| `{:?}` | 連鎖を縦に並べた複数行（+ バックトレース。7 章） | `main` が `Err` を返したとき自動でこれが出る（6 章） |

`{}` だけだと原因が消える。CLI でエラーを表示するなら `{:#}` が基本。

### `bail!` / `ensure!` / `anyhow!`

```rust
use anyhow::{anyhow, bail, ensure};

fn check_amount(amount: i64) -> anyhow::Result<u64> {
    // ensure!: 条件が偽なら Err を返して抜ける（assert! の Result 版）
    ensure!(amount != 0, "金額が 0");
    if amount < 0 {
        // bail!: その場で Err を返して抜ける（return Err(anyhow!(...)) の略）
        bail!("金額が負: {amount}");
    }
    Ok(amount as u64)
}
// check_amount(100) = Ok(100)
// check_amount(0)   = Err(金額が 0)
// check_amount(-5)  = Err(金額が負: -5)

// anyhow!: その場で anyhow::Error を作る（Option を Result にするときなど）
let r = accounts.iter().position(|&a| a == "仕入")
    .ok_or_else(|| anyhow!("科目が見つからない: 仕入"));
// Err("科目が見つからない: 仕入")
```

| マクロ | 展開されるもの |
|---|---|
| `anyhow!("...{x}")` | `anyhow::Error` の値（文字列 1 つだけのエラー） |
| `bail!("...")` | `return Err(anyhow!("..."))` |
| `ensure!(cond, "...")` | `if !cond { bail!("...") }` |

文字列だけのエラーは種類で分岐できない。アプリの中でも、呼び出し元が分岐したい失敗はちゃんと型を作る（4 章）。

### `downcast_ref` — 文脈を足しても中の型に戻せる

```rust
let err = import_one(7, "借,現金,1000\n貸,売上,900").unwrap_err();
// context を足しても、中の具体的な型に戻せる
match err.downcast_ref::<LedgerError>() {
    Some(LedgerError::Journal(JournalError::Unbalanced { debit, credit })) => {
        println!("貸借差額 = {}", debit.abs_diff(*credit)); // 貸借差額 = 100
    }
    Some(other) => println!("その他の LedgerError: {other}"),
    None => println!("LedgerError ではない"),
}
```

`with_context` で包んだあとでも、`downcast_ref` は包まれた元の型（ここでは `LedgerError`）にも、足した文脈の型（ここでは `String`）にも当たる。`anyhow` に入れたら型情報が完全に消えるわけではない。

### `anyhow::Error` と `Box<dyn Error>` の違い

| | `Box<dyn Error>` | `anyhow::Error` |
|---|---|---|
| 大きさ | ポインタ 2 つ分（fat pointer） | ポインタ 1 つ分 |
| `Send + Sync` | 付かない（付けるなら `Box<dyn Error + Send + Sync>`） | 常に付く |
| 文脈の付与 | 自分で包む型を書く | `context` / `with_context` |
| `std::error::Error` の実装 | している | **していない**（9 章 (b)） |
| 依存 | 不要 | `anyhow` crate |

小さな課題なら `Box<dyn Error>` で十分。文脈を足したくなったら `anyhow` に乗り換える。

**JS との違い**: JS では `new Error("仕訳 #7 を取り込めない", { cause: e })` で原因を持たせられ、`anyhow` の `context` とほぼ同じ形になる。ただし JS は `cause` を付けるかどうかが自由で、付けずに投げ直すと元の原因が失われる。Rust は `?` で上に渡す限り原因が自動で残り、捨てるには明示的に `map_err(|_| ..)` と書く必要がある。

---

## 4. lib と app の境界をどう引くか

### 層ごとの役割

```
main.rs（アプリ）
  main() ─ report(): 最上位で 1 回だけ表示、終了コードを決める      ← anyhow::Error
    run() / import_all(): 失敗したら飛ばすか中断するかを決める      ← anyhow::Error
      import_one(): 「どの仕訳か」の文脈を足す（with_context）      ← anyhow::Error
─────────────────────────── crate の境界 ───────────────────────────
lib.rs（ライブラリ）
  parse_journal() / read_journal(): 「何行目か」を足す              ← LedgerError
    parse_line() / Journal::new(): 何がおかしいかを判定する          ← ParseLineError / JournalError
```

- **ライブラリは自分の知っている文脈だけを足し、具体的な型で返す**。表示もログも出さない
- **アプリはライブラリの型を `?` で `anyhow::Error` に変換しながら上に渡し**、自分の知っている文脈（id、ファイル名、操作の名前）を足す
- **表示は 1 か所**。どこかで `eprintln!` したら、そのエラーはそこで処理済み（上に返さない）

### エラー `enum` の粒度

| 指針 | 理由 |
|---|---|
| **呼び出し元が別の行動を取る単位**でバリアントを分ける | 分岐されないバリアントは表示のためだけの区別なので、文言で足りる |
| 関数ごと・処理ごとに `enum` を分ける（`ParseLineError` と `JournalError` を分けた） | 1 つの巨大な `enum` にすると、`parse_line` が「貸借不一致」を返し得るように見えてしまう |
| まとめる型（`LedgerError`）は公開関数の境界に 1 つ | 呼び出し元が `?` 1 つで扱える |
| フィールドには所有した値（`String` など）を入れる | `'static` を満たすため（1 章） |

### `#[non_exhaustive]` — 将来バリアントを足せるようにする

```rust
// lib.rs
#[derive(Debug, Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum JournalError {
    #[error("明細が 1 行も無い")]
    Empty,
    #[error("金額が 0 の明細がある（{account}）")]
    ZeroAmount { account: String },
    #[error("貸借が一致しない（借方 {debit} / 貸方 {credit}）")]
    Unbalanced { debit: u64, credit: u64 },
    #[error("合計金額が u64 の範囲を超えた")]
    Overflow,
}
```

```rust
// main.rs（別の crate）
fn advice(e: &JournalError) -> &'static str {
    // JournalError は #[non_exhaustive] なので、別の crate からの match には _ が必須
    match e {
        JournalError::Empty => "明細を 1 行以上書いてください",
        JournalError::ZeroAmount { .. } => "0 円の明細を消してください",
        JournalError::Unbalanced { .. } => "借方と貸方の合計を揃えてください",
        _ => "入力を見直してください",
    }
    // _ の腕を消すと:
    // error[E0004]: non-exhaustive patterns: `&_` not covered
}
```

```
明細が 1 行も無い → 明細を 1 行以上書いてください
金額が 0 の明細がある（現金） → 0 円の明細を消してください
貸借が一致しない（借方 1 / 貸方 2） → 借方と貸方の合計を揃えてください
```

`#[non_exhaustive]` が付いた `enum` は、**定義した crate の外**では網羅的な `match` ができない。ライブラリが将来 `JournalError::Closed`（締め済みの期間）を足しても、使う側のコードはコンパイルが通り続ける（`_` に落ちる）。

- 同じ crate の中（`lib.rs` の中）では `_` 無しで網羅できる。効くのは crate の外だけ
- トレードオフ: 使う側は**新しいバリアントが増えたことにコンパイラで気付けない**。網羅性検査という Rust の長所を一部手放すので、公開して他人に使ってもらう crate に付けるもの
- 構造体にも付けられる（外から `Struct { .. }` リテラルで作れなくなる）

---

## 5. 繰り返し処理とエラー

`Iterator` の中で失敗が起きるとき、「最初の失敗で止める」か「全部見て失敗を集める」かを選ぶ。

```rust
const ROWS: [&str; 4] = ["借,現金,1000", "借,現金,x", "右,売上,1000", "貸,売上,1000"];
```

### `collect::<Result<Vec<_>, _>>` — 最初の `Err` で止まる

```rust
let r: Result<Vec<Line>, ParseLineError> = ROWS.iter().map(|s| parse_line(s)).collect();
// collect → 金額が読めない: "x"
```

2 行目で止まり、3 行目（`右`）は見ない。基礎編 2 章の `collect` と同じ。設定ファイルのように「1 か所でも壊れていたら全体を使わない」ときに向く。

### `partition` — 全部見て成功と失敗に分ける

```rust
let (oks, errs): (Vec<_>, Vec<_>) = ROWS
    .iter()
    .enumerate()
    .map(|(i, s)| parse_line(s).map_err(|e| (i + 1, e)))
    .partition(Result::is_ok);
let oks: Vec<Line> = oks.into_iter().map(Result::unwrap).collect();
let errs: Vec<(usize, ParseLineError)> = errs.into_iter().map(Result::unwrap_err).collect();
// partition → 成功 2 行 / 失敗 2 行
//   2 行目: 金額が読めない: "x"
//   3 行目: 借貸の欄が不正: "右"（"借" か "貸"）
```

入力チェックで**全部のエラーを一度に見せたい**ときはこちら（1 つ直して再実行したら次のエラーが出る、を繰り返させない）。`partition` の結果はまだ `Result` に包まれているので、`unwrap` で剥がす（`is_ok` で分けた直後なので失敗しない）。

### `try_fold` — 畳み込みの途中で失敗する

```rust
// 文字列の金額を足し合わせる。パース失敗かオーバーフローで止まる
let sum = |xs: &[&str]| -> anyhow::Result<u64> {
    xs.iter().try_fold(0u64, |acc, s| {
        let n: u64 = s.parse().with_context(|| format!("{s:?} は数値でない"))?;
        acc.checked_add(n).context("合計が溢れた")
    })
};
// try_fold(1,2,3) = Some(6)
// try_fold(1,x,3) = "x" は数値でない: invalid digit found in string
```

`fold` のクロージャが `Result`（または `Option`）を返し、`Err` になった時点で打ち切る。ライブラリ側の `Journal::new` も、借方・貸方の合計を `try_fold` + `checked_add` で計算して、オーバーフローを `JournalError::Overflow` にしている。

```rust
let (debit, credit) = lines
    .iter()
    .try_fold((0u64, 0u64), |(d, c), l| match l.side {
        Side::Debit => Some((d.checked_add(l.amount)?, c)),
        Side::Credit => Some((d, c.checked_add(l.amount)?)),
    })
    .ok_or(JournalError::Overflow)?;
```

金額の足し算で `+` を使うと、debug ビルドでは panic、release ビルドでは黙って桁あふれ（wrap）する。お金を扱うなら `checked_add` で `Option` にする。

### `transpose` — `Option<Result>` と `Result<Option>` を入れ替える

「省略してもよい欄。書いてあるならパースする（失敗し得る）」は、`Option` と `Result` が重なる典型。

```rust
let parse_opt = |s: &str| -> Result<Option<u64>, ParseIntError> {
    // Option<Result<u64, _>> → transpose → Result<Option<u64>, _>
    (!s.is_empty()).then(|| s.parse::<u64>()).transpose()
};
// ""   → Ok(None)
// "42" → Ok(Some(42))
// "4x" → Err("invalid digit found in string")
```

`Option<Result<T, E>>` のままでは `?` で `Err` だけを上に返せない。`transpose` で外側を `Result` にすると `?` が使える。`Result<Option<T>, E>` → `Option<Result<T, E>>` の向きにも使える。

| 場面 | 使うもの |
|---|---|
| 1 つでも失敗したら全体が失敗 | `collect::<Result<Vec<_>, _>>()` |
| 全部見て、失敗を一覧にしたい | `partition(Result::is_ok)`（または `for` で 2 つの `Vec` に振り分け） |
| 失敗を捨てて成功だけ使う | `filter_map(Result::ok)`（**捨てた理由がわからなくなる**ので、ログを残すか慎重に） |
| 畳み込みの途中で失敗し得る | `try_fold` |
| 省略可能 + 失敗し得る | `Option<Result>` ⇔ `Result<Option>` を `transpose` |

---

## 6. `main` の終わり方と終了コード

### `main` が返せる型: `Termination`

`main` の戻り値は `()` だけでなく、`std::process::Termination` trait を実装した型なら何でもよい。

| `main` の戻り値 | 正常時 | 失敗時 |
|---|---|---|
| `()` | 終了コード 0 | （失敗を表せない） |
| `Result<(), E>`（`E: Debug`） | 0 | `Error: {e:?}` を stderr に出して **1** |
| `ExitCode` | 返した値 | 返した値 |
| `Result<ExitCode, E>` | 返した値 | 上と同じく 1 |

`fn main() -> anyhow::Result<()>` と書くと、失敗時は `Error: ` に続けて **`{:?}` の書式**（3 章の縦に並ぶ形）で表示される。手軽だが、終了コードは常に 1 で、表示の形も選べない。

### `ExitCode` で終了コードを選ぶ

サンプル crate の `main`:

```rust
fn main() -> ExitCode {
    // 引数でモードを切り替える。普段は全章のデモを流して正常終了する
    match std::env::args().nth(1).as_deref() {
        Some("fail") => report(fail_demo()),
        Some("exit") => exit_demo(),
        Some("panic") => panic_demo(),
        _ => report(run()),
    }
}

/// 最上位でエラーを 1 回だけ表示し、終了コードを決める
fn report(result: anyhow::Result<()>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // {:#} で原因の連鎖を 1 行にまとめて表示
            eprintln!("error: {e:#}");
            // 入力が悪い（利用者が直せる）なら 2、それ以外は 1
            if e.downcast_ref::<LedgerError>().is_some() {
                ExitCode::from(2)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}
```

```bash
$ cargo run -q -p errors-advanced -- fail; echo "exit=$?"
error: 仕訳 #3 を取り込めない: 貸借が一致しない（借方 1000 / 貸方 900）
exit=2
```

`run()` 以下は普通に `?` で書き、**`main` の中の 1 か所だけが**表示と終了コードを決める。この「`main` は薄く、`run() -> Result` に本体を書く」形が CLI の定番。

- `ExitCode::SUCCESS` = 0、`ExitCode::FAILURE` = 1（Linux の場合）
- `ExitCode::from(n: u8)` で任意の値。シェルスクリプトから `$?` で失敗の種類を判別できるようにする
- 慣習: 0 = 成功、1 = 一般的な失敗、2 = 使い方の誤り（引数・入力）。`grep` は「見つからない」を 1、エラーを 2 にしている

### `process::exit` は drop を走らせない

```rust
struct Guard(&'static str);

impl Drop for Guard {
    fn drop(&mut self) {
        println!("drop: {}", self.0);
    }
}

fn exit_demo() -> ExitCode {
    let _g = Guard("後片付け");
    if std::env::args().nth(2).as_deref() == Some("code") {
        // ExitCode を返す: _g はちゃんと drop される
        return ExitCode::from(3);
    }
    // process::exit: その場でプロセスを終える。_g の drop は走らない
    std::process::exit(3);
}
```

```bash
$ cargo run -q -p errors-advanced -- exit; echo "exit=$?"
exit=3
$ cargo run -q -p errors-advanced -- exit code; echo "exit=$?"
drop: 後片付け
exit=3
```

`std::process::exit` はその場でプロセスを終了し、**スタック上の値の `drop` を実行しない**。`BufWriter` に溜めたまま書き出していないデータ、一時ファイルの削除、ロックの解放などが行われずに終わる。終了コードを指定したいだけなら、`main` から `ExitCode` を返す。

**JS との違い**: Node.js の `process.exit(code)` も、未完了の非同期処理（書き込み中のストリームなど）を待たずに終わる点で同じ注意が要る。Node では `process.exitCode = 2` を設定して自然に終わらせるのが推奨で、Rust で `ExitCode` を返すのがこれにあたる。

---

## 7. `panic` の仕組み

基礎編 5 章で「`panic!` はスレッドを停止させる（スタックを巻き戻しながら各値を drop する）」と書いた。その中身。

### panic が起きたときの流れ

```
panic!("...") / unwrap() の失敗 / 配列の範囲外アクセス / 整数のオーバーフロー（debug）
  ↓
① panic hook が呼ばれる（既定: "thread 'main' panicked at src/main.rs:10:5:\n..." を stderr に出す）
  ↓
② unwind（巻き戻し）: 関数を 1 つずつ抜けながら、各値の drop を実行する
  ↓
③ スレッドの先頭まで戻る
   - main スレッドなら → プロセスが終了コード 101 で終わる
   - 別スレッドなら → そのスレッドだけ終わり、join() が Err を返す
```

### panic hook を差し替える

```rust
fn panic_demo() -> ExitCode {
    // panic 時の表示を差し替える（終了コードは 101 のまま）
    panic::set_hook(Box::new(|info| {
        let msg = info.payload().downcast_ref::<&str>().copied()
            .unwrap_or("(文字列でない payload)");
        let loc = info.location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_default();
        eprintln!("内部エラーが起きました。お手数ですが報告してください。");
        eprintln!("  原因: {msg}");
        eprintln!("  場所: {loc}");
    }));
    let _g = Guard("panic でも unwind 中に drop される");
    panic!("試算表の貸借が一致しない（ここに来たらバグ）");
}
```

```bash
$ cargo run -q -p errors-advanced -- panic; echo "exit=$?"
内部エラーが起きました。お手数ですが報告してください。
  原因: 試算表の貸借が一致しない（ここに来たらバグ）
  場所: exercises/errors-advanced/src/main.rs:358
drop: panic でも unwind 中に drop される
exit=101
```

- hook が**先**（①）、drop が**後**（②）に走っているのが出力の順番からわかる
- hook は表示を変えるだけで、panic を止めはしない（終了コードは 101 のまま）
- payload は `Box<dyn Any + Send>`。`panic!("固定の文字列")` なら `&str`、`panic!("{x}")` のように書式を使うと `String` になる
- 使いどころ: 利用者向けに「バグなので報告してほしい」と表示する、ログファイルに書き出す、など

### `catch_unwind` — 例外処理ではない

```rust
// 既定の hook は stderr に "thread 'main' panicked at ..." を出すので、一時的に黙らせる
let prev = panic::take_hook();
panic::set_hook(Box::new(|_| {}));

let r = panic::catch_unwind(|| {
    let v: Vec<u64> = Vec::new();
    v[0] // 範囲外アクセス → panic
});

panic::set_hook(prev); // 元に戻す
// catch_unwind: Err(index out of bounds: the len is 0 but the index is 0)
```

`catch_unwind` は②の巻き戻しを途中で受け止め、`Result` に変える。JS の `try-catch` に似て見えるが、**エラー処理に使うものではない**。

- `panic = "abort"`（下記）でビルドされると巻き戻し自体が起きないので、受け止められない
- 受け止めたあとの状態が正しい保証は無い（途中まで変更されたデータが残っている）
- 用途は「スレッドプールが 1 つのタスクの panic で全体を止めないようにする」「C など別言語との境界で panic を外に漏らさない」といった基盤コードに限られる

回復させたい失敗は、最初から `Result` で返す。

### unwind と abort

`Cargo.toml` で panic の戦略を選べる。

```toml
[profile.release]
panic = "abort"
```

| | `unwind`（既定） | `abort` |
|---|---|---|
| panic 時の動作 | 巻き戻して drop を実行 | hook を呼んだらその場でプロセスを終了 |
| drop | 走る | 走らない |
| `catch_unwind` | 使える | 効かない |
| バイナリサイズ | 巻き戻し用の情報の分だけ大きい | 小さい |
| 用途 | 通常のアプリ | 組込み、サイズを詰めたい CLI |

### バックトレース

panic 時に「どの関数の呼び出しを経て panic したか」を見るには環境変数を設定する。

```bash
RUST_BACKTRACE=1 cargo run      # 要点だけ
RUST_BACKTRACE=full cargo run   # 全フレーム
```

コードから取ることもできる。

```rust
use std::backtrace::Backtrace;

// capture() は RUST_BACKTRACE / RUST_LIB_BACKTRACE が設定されているときだけ実際に取得する
let bt = Backtrace::capture();
println!("{:?}", bt.status()); // Disabled（環境変数が無いとき）

// force_capture() は環境変数に関係なく取得する（重いので普段は使わない）
let bt = Backtrace::force_capture();
println!("{:?}", bt.status()); // Captured
```

`anyhow::Error` は作られた時点で `Backtrace::capture()` を呼んでいる。`RUST_BACKTRACE=1`（または `RUST_LIB_BACKTRACE=1`）を設定して実行すると、`{:?}` 表示の末尾に `Stack backtrace:` が付く。設定していなければ取得しないので、普段のコストはほぼ無い。

---

## 8. テストとエラー

テストは `src/lib.rs` の `#[cfg(test)] mod tests` にある（`cargo test -p errors-advanced`）。

### テスト関数が `Result` を返す

```rust
// テスト関数も Result を返せる。? が使え、Err で終わるとテスト失敗
#[test]
fn parses_balanced_journal() -> Result<(), LedgerError> {
    let j = parse_journal("借,現金,1000\n貸,売上,1000")?;
    assert_eq!(j.total(), 1000);
    assert_eq!(j.lines().len(), 2);
    Ok(())
}
```

前準備で失敗し得る処理が続くとき、`unwrap()` を並べるより読みやすい。失敗するとエラーの `Debug` 表示が出る（どの行で失敗したかは出ないので、失敗箇所を知りたいなら `expect("...")` の方がよい）。

### エラーの種類を検査する: `matches!`

```rust
#[test]
fn unbalanced_is_rejected() {
    let err = parse_journal("借,現金,1000\n貸,売上,900").unwrap_err();
    assert!(matches!(
        err,
        LedgerError::Journal(JournalError::Unbalanced { debit: 1000, credit: 900 })
    ));
}
```

`matches!(値, パターン)` は「パターンに当てはまれば `true`」を返すマクロ。`LedgerError` は中に `io::Error`（`PartialEq` を実装しない）を持つので `assert_eq!` が使えないが、`matches!` ならパターンで比べられる。`{ .. }` でフィールドを無視することもできる。

`PartialEq` を derive できる型（`ParseLineError`）なら `assert_eq!` で丸ごと比べられる。

```rust
#[test]
fn bad_side() {
    assert_eq!(parse_line("右,現金,1"), Err(ParseLineError::Side("右".to_string())));
}
```

### 文言のテスト

```rust
// 文言のテストは to_string() で。source の文言は含まれないことも確かめる
#[test]
fn display_does_not_include_source() {
    let err = parse_journal("借,現金,1000\n貸,売上,abc").unwrap_err();
    assert_eq!(err.to_string(), "2 行目を読めない");
    let src = err.source().unwrap();
    assert_eq!(src.to_string(), "金額が読めない: \"abc\"");
    assert_eq!(src.source().unwrap().to_string(), "invalid digit found in string");
}
```

文言は変わりやすいので、テストの中心は**種類**（`matches!`）にし、文言のテストは「層ごとに 1 文」という約束を守れているかの確認程度にとどめる。

```
running 6 tests
......
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

---

## 9. よくあるコンパイルエラーと直し方

`src/main.rs` の 9 章の部分にコメントアウトして置いてある。外して `cargo build -p errors-advanced` すると、以下のエラーが出る。

### (a) `?` の変換先に `From` が無い

```rust
fn total_of(s: &str) -> Result<u64, JournalError> {
    let n = s.parse::<u64>()?; // error[E0277]: `?` couldn't convert the error to `JournalError`
    Ok(n)
}
```

`?` は `From::from` で戻り値のエラー型に変換する（基礎編 3 章）。`ParseIntError` → `JournalError` の `From` が無いのでエラー。

直し方:
- 変換先に `#[from] ParseIntError` を持つバリアントを足す（足す情報が無いとき）
- `map_err(|e| ...)` で包む（文脈を足したいとき）
- 戻り値を `anyhow::Result<u64>` にする（アプリ側なら）

> 補足: `let n: u64 = s.parse()?;` と書くと、型推論の都合で `error[E0271]: type mismatch resolving ...` という別のエラーになる。原因は同じ。

### (b) `anyhow::Error` は `std::error::Error` を実装しない

```rust
fn show(e: anyhow::Error) {
    print_chain(&e); // error[E0277]: the trait bound `anyhow::Error: std::error::Error` is not satisfied
}
```

`anyhow::Error` 自身は `Error` trait を**実装していない**（実装すると「何でも `anyhow::Error` に変換できる」`From` の実装と衝突するため）。代わりに `Deref<Target = dyn Error + Send + Sync>` を実装している。

直し方:
- `print_chain(&*e)` または `print_chain(e.as_ref())` で中の `dyn Error` を渡す
- 連鎖が見たいだけなら `e.chain()` を使う

同じ理由で、`thiserror` の `#[from] anyhow::Error` や、`E: std::error::Error` を要求するジェネリック関数に `anyhow::Error` を渡すこともできない。**ライブラリの公開 API に `anyhow::Error` を出さない**のはこのため（使う側が `Error` trait として扱えない）。

### (c) `Box<dyn Error>` は `Send` でない

```rust
fn spawn_parse() {
    let h = std::thread::spawn(|| -> Result<u64, Box<dyn Error>> { Ok("1".parse()?) });
    // error[E0277]: `dyn std::error::Error` cannot be sent between threads safely
    let _ = h.join();
}
```

スレッドの戻り値は別スレッドに送られるので `Send` が要る。`Box<dyn Error>` には `Send` が付いていない。

直し方:
- `Box<dyn Error + Send + Sync>` と書く
- `anyhow::Error` を使う（常に `Send + Sync`）

### (d) `#[non_exhaustive]` な `enum` を外の crate で網羅しようとした

```
error[E0004]: non-exhaustive patterns: `&_` not covered
```

4 章の `advice` から `_ =>` の腕を消すと出る。直し方は `_ =>` を足すこと。

### その他

| エラー | 原因 | 直し方 |
|---|---|---|
| `error: missing #[error("...")] display attribute` | `#[derive(Error)]` のバリアントに `#[error("...")]` の付け忘れ | 全バリアントに付ける |
| `error[E0119]: conflicting implementations of trait From<std::io::Error> for type ...` | 同じ型に `#[from]` を 2 回付けた | 片方を `#[source]` にして `map_err` で包む |
| `no method named context found` | `use anyhow::Context;` を忘れた | trait をスコープに入れる（[`rust-modules-crates.md`](rust-modules-crates.md) 5 章） |
| `` `?` couldn't convert the error to `anyhow::Error` `` | エラー型が `Send + Sync + 'static` でない、または `Error` を実装していない | フィールドを所有型にする / `Rc` を `Arc` にする / `Error` を実装する |

---

## 10. 設計の指針とステージ2 のスケッチ

### 指針

- **ライブラリは `thiserror`、アプリは `anyhow`**: 呼び出し元が分岐する層は型を返し、表示して終わる層は文脈を足して上に渡す
- **公開 API に `anyhow::Error` を出さない**: 使う側が `match` も `Error` trait としての利用もできなくなる（9 章 (b)）
- **`Display` は自分の層の 1 文だけ**: 原因は `source()` に任せる。表示側が `{:#}` で連鎖をつなぐ
- **文脈は知っている層で足す**: 行番号はパーサ、仕訳 id は取り込み処理、ファイル名は読み込み処理。下の層に上の文脈を渡して作らせない
- **文脈を必ず足させたいなら `#[from]` を付けない**: `?` が型エラーになり、`map_err` で包むことを強制できる
- **表示は 1 か所、`main` は薄く**: `run() -> anyhow::Result<()>` に本体を書き、`main` で表示と `ExitCode` を決める
- **`process::exit` を使わない**: drop が走らない。`ExitCode` を返す
- **`panic` は「ここに来たらバグ」だけ**: 回復させたい失敗に `catch_unwind` を使わない
- **お金の足し算は `checked_add`**: オーバーフローを `Result` / `Option` で扱う

### ステージ2（仕訳・試算表アプリ）でのスケッチ

サンプル crate の `lib.rs` がそのまま雛形になる。アプリ側で「複数の仕訳を取り込み、壊れたものは理由を表示して飛ばす」処理:

```rust
/// 仕訳を 1 つずつ取り込み、失敗したものは理由を表示して飛ばす。
/// 全部失敗したときだけ Err にする
fn import_all(inputs: &[(u32, &str)]) -> anyhow::Result<Vec<Journal>> {
    let mut ok = Vec::new();
    for &(id, text) in inputs {
        match import_one(id, text) {
            Ok(j) => ok.push(j),
            Err(e) => eprintln!("skip: {e:#}"), // 飛ばすと決めた層で 1 回だけ表示
        }
    }
    ensure!(!ok.is_empty(), "取り込める仕訳が 1 つも無かった");
    Ok(ok)
}

let inputs = [
    (1, "借,現金,1000\n貸,売上,1000"),
    (2, "借,現金,500\n貸,売上,400"),
    (3, "# 仕入\n借,仕入,300\n貸,現金,300"),
];
let journals = import_all(&inputs)?;
```

```
skip: 仕訳 #2 を取り込めない: 貸借が一致しない（借方 500 / 貸方 400）
取り込み 2 件 / 借方合計 1300
```

ここで「飛ばす」と決めたので、`import_all` はエラーを表示して**上に返さない**。表示と伝播のどちらか一方だけ、が「1 か所で処理する」の意味。

実際のアプリでは、さらに次の層が増える想定。

| 層 | 足す文脈 | エラー型 |
|---|---|---|
| CSV の 1 行 | 何がおかしいか | `ParseLineError`（`thiserror`） |
| 仕訳 1 件 | 何行目か / 貸借不一致 | `LedgerError` / `JournalError`（`thiserror`、`#[non_exhaustive]`） |
| ファイル | どのファイルか | `anyhow` の `with_context(\|\| format!("{path} を読めない"))` |
| コマンド | どのコマンドを実行中か | `anyhow` の `context("試算表を作れない")` |
| `main` | — | `{:#}` で表示し、入力不正なら `ExitCode::from(2)` |

---

## 11. 理解度チェック

答えを見ずに、自分の言葉で説明できるか確かめる（マトリクスの S4 を埋める前に）。

- [ ] ライブラリのエラーとアプリのエラーで、求められる性質がどう違うか
- [ ] `Display` に原因の文言を含めると、`{:#}` で表示したときに何が起きるか
- [ ] エラー型に `Send + Sync + 'static` が求められる場面を 2 つ
- [ ] `#[from]` と `#[source]` の違い。`LedgerError::Parse` に `#[from]` を付けなかった理由
- [ ] `#[error(transparent)]` を付けたバリアントの `Display` と `source()` は何を返すか
- [ ] `context` と `with_context` の使い分け
- [ ] `anyhow::Error` を `{}` / `{:#}` / `{:?}` で表示したときの違い。CLI のエラー表示にはどれを使うか
- [ ] `anyhow::Error` が `std::error::Error` を実装していないことで困る場面と、その回避方法
- [ ] ライブラリの公開関数の戻り値に `anyhow::Result` を使うべきでない理由
- [ ] `#[non_exhaustive]` を付けると、同じ crate と別の crate でそれぞれ何が変わるか
- [ ] 入力の全エラーを一度に表示したいとき、`collect` ではなく何を使うか
- [ ] `Option<Result<T, E>>` を `?` で扱うにはどうするか
- [ ] `fn main() -> anyhow::Result<()>` と `fn main() -> ExitCode` の違い
- [ ] `process::exit(1)` を避けるべき理由を、`BufWriter` を例に説明する
- [ ] panic hook と drop はどちらが先に走るか。`panic = "abort"` だとどうなるか
- [ ] `catch_unwind` を JS の `try-catch` の代わりに使ってはいけない理由
- [ ] テストでエラーの種類を確かめるとき、`assert_eq!` ではなく `matches!` を使うのはどんなときか
