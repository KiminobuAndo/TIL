# モジュールとクレート（L7 深掘り）

> [`rust-syntax-overview.md`](rust-syntax-overview.md) の [L7「名前空間・モジュール」](rust-syntax-overview.md#l7-名前空間モジュール) を詳しく掘り下げたリファレンス。
> trait・ジェネリクス（[`rust-traits-generics.md`](rust-traits-generics.md)）が前提。orphan rule も同じファイルを参照。`Result` を返す公開 API の作り方は [`rust-error-handling.md`](rust-error-handling.md)、trait object を公開 API に出す話は [`rust-trait-objects.md`](rust-trait-objects.md) を参照。
> コードは 2024 edition 前提の抜粋。ファイルの境目は `// src/foo.rs` のようなコメントで示す。対応する `exercises/` の crate はまだ無く、**サンプル・出力・エラー番号はコンパイラで未検証**。エラーになる例も含め、手元で試して確かめること。
> マトリクス（`rust-3layer-matrix.md`）の L7 には**このファイルを写さず**、自分の言葉で書くこと。

---

## 目次

0. [前提: package / crate / module の 3 階層](#0-前提-package--crate--module-の-3-階層)
1. [`mod` とモジュールツリー](#1-mod-とモジュールツリー)
2. [ファイルに分ける](#2-ファイルに分ける)
3. [可視性: `pub` とその仲間](#3-可視性-pub-とその仲間)
4. [パス: `crate::` / `self::` / `super::`](#4-パス-crate--self--super)
5. [`use`: 名前を取り込む](#5-use-名前を取り込む)
6. [prelude: `use` しなくても使える名前](#6-prelude-use-しなくても使える名前)
7. [バイナリ crate とライブラリ crate](#7-バイナリ-crate-とライブラリ-crate)
8. [外部 crate と `Cargo.toml`](#8-外部-crate-と-cargotoml)
9. [workspace: 複数の package をまとめる](#9-workspace-複数の-package-をまとめる)
10. [テストとモジュール](#10-テストとモジュール)
11. [よくあるエラーと直し方](#11-よくあるエラーと直し方)
12. [設計の指針](#12-設計の指針)
13. [理解度チェック](#13-理解度チェック)

---

## 0. 前提: package / crate / module の 3 階層

Rust のコードは 3 段の入れ物に入っている。

| 階層 | 何か | 決めるもの | JS で近いもの |
|---|---|---|---|
| **package** | `Cargo.toml` 1 つ | 名前・版・依存する crate | npm package（`package.json` 1 つ） |
| **crate** | コンパイルの単位。1 回の `rustc` で 1 つできる | 実行ファイルかライブラリか | バンドル 1 つ（エントリポイント 1 つ） |
| **module** | crate の中の名前空間 | 名前の置き場所と、外から見えるかどうか | ES module（ただしファイルとは 1 対 1 でない） |

```
package（Cargo.toml）
├── ライブラリ crate（src/lib.rs が根）    … 0 か 1 個
└── バイナリ crate（src/main.rs が根）     … 0 個以上
    └── module ツリー（mod で枝分かれ）
```

JS との一番大きな違いは 2 つ。

- **ファイルを置いただけではモジュールにならない**。JS は `import` した瞬間にそのファイルがモジュールになるが、Rust は親が `mod foo;` と**宣言**したときに初めてツリーに入る。宣言されていない `.rs` ファイルはコンパイルされない
- **何も書かなければ非公開**。JS は `export` したものだけ見えるのと似ているが、Rust は**関数・型・フィールドの 1 つずつ**に `pub` を付ける。さらに「同じ crate の中なら見える」（`pub(crate)`）のような中間の段階がある

---

## 1. `mod` とモジュールツリー

### crate root から枝分かれする

crate のコンパイルは 1 つのファイル（**crate root**）から始まる。バイナリ crate なら `src/main.rs`、ライブラリ crate なら `src/lib.rs`。そこに書いた `mod` が枝になる。

```rust
// src/main.rs（crate root）
mod ledger {
    pub mod account {
        pub fn name(code: u32) -> &'static str {
            match code {
                101 => "現金",
                401 => "売上",
                _ => "不明",
            }
        }
    }

    mod internal {           // pub が無い: ledger の外からは見えない
        pub fn helper() {}
    }
}

fn main() {
    println!("{}", ledger::account::name(101)); // 現金
}
```

このときのツリー:

```
crate                    ← src/main.rs そのもの
└── ledger
    ├── account
    │   └── name
    └── internal
        └── helper
```

- 一番上は常に `crate` という名前のモジュール。パスの `crate::` はここを指す（4 章）
- モジュールの中には関数・型・trait・定数・`impl`・別のモジュールを置ける
- `impl` ブロックはどのモジュールに書いても型に付く。型と同じモジュールに書く必要は無い（ただし同じ crate の中であること。orphan rule）

### モジュールは「名前空間」であって「オブジェクト」ではない

JS の `import * as account from "./account.js"` はモジュールを**値**として取り出せるが、Rust のモジュールは値ではない。変数に入れる・関数に渡す・実行時に列挙することはできない。名前を整理するための、コンパイル時だけの仕組み。

---

## 2. ファイルに分ける

### `mod foo;` は「foo の中身は別ファイル」の意味

`{ ... }` の代わりに `;` で終えると、コンパイラはファイルを探しに行く。

```rust
// src/main.rs
mod account;   // src/account.rs を読む

fn main() {
    println!("{}", account::name(101));
}
```

```rust
// src/account.rs   ← ここに mod account { } は書かない。ファイル全体が中身
pub fn name(code: u32) -> &'static str {
    match code {
        101 => "現金",
        _ => "不明",
    }
}
```

**`mod` を書くのは親のファイルで、1 回だけ**。JS のように「使う側がそれぞれ `import` する」のではない。他のモジュールから `account` を使うときは `use crate::account;` と**パスで指す**（5 章）。`mod account;` を 2 か所に書くと、同じファイルが 2 つの別モジュールとしてコンパイルされてしまう。

### 入れ子のモジュール: 2 通りの置き方

`account` の下にさらに `code` を作りたいとき、ファイルの置き方は 2 通りある。

```
# 方式 A（2018 edition 以降の推奨）      # 方式 B（2015 edition からの書き方）
src/                                       src/
├── main.rs        mod account;            ├── main.rs        mod account;
├── account.rs     mod code;               └── account/
└── account/                                   ├── mod.rs     mod code;
    └── code.rs                                └── code.rs
```

| | 方式 A: `account.rs` + `account/` | 方式 B: `account/mod.rs` |
|---|---|---|
| 親モジュールの中身 | `src/account.rs` | `src/account/mod.rs` |
| エディタのタブ | ファイル名で区別できる | `mod.rs` が何枚も並ぶ |
| ディレクトリを移すとき | ファイルとディレクトリの 2 つを動かす | ディレクトリ 1 つで済む |

- どちらでも動く。**1 つの crate の中ではどちらかに揃える**
- 両方あると E0761（file for module found at both）
- どちらも無いと E0583（file not found for module）。エラーには探したパスが 2 つとも出るので、置き場所の確認に使える
- `#[path = "x.rs"] mod foo;` で場所を指定することもできるが、ふつうは使わない

### ファイル名 = モジュール名

- ファイル名はそのままモジュール名（識別子）になる。`trial-balance.rs` は識別子にならないので `trial_balance.rs` にする（snake_case）
- `mod` の宣言順はコンパイル結果に影響しない。ただし `rustfmt` は並べ替えないので、読みやすい順に書く

---

## 3. 可視性: `pub` とその仲間

### 規則は 1 行

> 非公開（`pub` 無し）の名前は、**それを定義したモジュールと、その子孫**から見える。

逆に言うと、**親・兄弟からは見えない**。

```rust
mod a {
    fn secret() {}            // 非公開

    pub mod child {
        pub fn f() {
            super::secret();  // OK: 子孫からは親の非公開が見える
        }
    }
}

mod b {
    pub fn g() {
        crate::a::secret();   // E0603: function `secret` is private（兄弟からは見えない）
    }
}
```

子は親の中身を見られるが、親は子の非公開を見られない。「内側に行くほど詳しく知っている」と覚える。

### `pub` の段階

| 書き方 | どこから見えるか | 使いどころ |
|---|---|---|
| （無し） | 自モジュールと子孫 | 既定。迷ったらまずこれ |
| `pub(self)` | 無しと同じ | 書くことはほぼ無い |
| `pub(super)` | 親モジュールとその子孫 | 親だけに見せたい補助関数 |
| `pub(in crate::a)` | 指定した祖先モジュールとその子孫 | 範囲を細かく絞りたいとき（祖先のパスしか書けない） |
| `pub(crate)` | crate 全体 | crate の中では共有するが、外部には公開しない |
| `pub` | どこからでも（たどり着ければ） | 公開 API |

「たどり着ければ」が要点。`pub fn` でも、途中のモジュールが非公開なら外からはパスがつながらない。

```rust
// src/lib.rs
mod internal {                // 非公開モジュール
    pub fn helper() {}        // pub でも…
}
// 外部の crate からは ledger::internal::helper にたどり着けない
```

外部に見えるかどうかは「**root から途中のすべてが `pub` か**」で決まる。途中が非公開でも、後で `pub use` で別の場所から見せることはできる（5 章）。

### 構造体: フィールドごとに決まる

**構造体を `pub` にしても、フィールドは非公開のまま**。

```rust
pub mod journal {
    pub struct Entry {
        pub memo: String,      // 外から読み書きできる
        lines: Vec<Line>,      // 外からは見えない
    }

    pub struct Line {
        pub account: u32,
        pub amount: i64,
    }

    impl Entry {
        /// 外からはこれを通してしか作れない
        pub fn new(memo: String, lines: Vec<Line>) -> Result<Entry, String> {
            if lines.is_empty() {
                return Err("明細が空".into());
            }
            Ok(Entry { memo, lines })
        }

        pub fn lines(&self) -> &[Line] {
            &self.lines
        }
    }
}

use journal::{Entry, Line};

let e = Entry::new("売上".into(), vec![Line { account: 401, amount: 1000 }])?;
println!("{}", e.memo);           // OK
println!("{}", e.lines().len());  // OK: メソッド経由
// e.lines.push(...);             // E0616: field `lines` of struct `Entry` is private
// Entry { memo: ..., lines: ... } // E0451: field `lines` of struct `Entry` is private
```

非公開フィールドが 1 つでもあると、**外からは構造体リテラルで作れない**。これを使って「必ず `new` を通す＝検査を通った値しか存在しない」ことを型で保証できる。JS の `#private` フィールドに近いが、境界はクラスではなく**モジュール**である点が違う（同じモジュールの中なら、別の型の `impl` からでも触れる）。

タプル構造体も同じ。`pub struct AccountCode(u32);` は外から `AccountCode(101)` と書けない。`pub struct AccountCode(pub u32);` にすると書ける。

### enum: バリアントは全部公開

`pub enum` にすると、**バリアントとその中身はすべて公開**になる。バリアントごとに `pub` を付けることはできない。中身を隠したいなら、enum を非公開の構造体で包む。

```rust
pub enum Side { Debit, Credit }   // Side::Debit は外から使える
```

### メソッドと関連関数

`impl` の中の `fn` も個別に `pub` を付ける。型が `pub` でも、メソッドは付けなければ非公開（E0624: method is private）。trait の実装（`impl Display for Entry`）のメソッドには `pub` を付けない。trait と型の両方が見えれば使える。

### 公開 API に非公開の型が出てくる

```rust
struct Raw;                 // 非公開
pub fn parse() -> Raw { Raw }   // 警告: type `Raw` is more private than the item `parse`
```

外から `parse()` は呼べるが、戻り値の型に名前を付けられない。今の Rust では警告（`private_interfaces`。古い版ではエラー E0446）。公開する関数のシグネチャに出てくる型は公開する、と決めておく。

---

## 4. パス: `crate::` / `self::` / `super::`

モジュールツリーの中の名前は、ファイルパスのようにたどって指す。

| 書き出し | 意味 | ファイルパスでいうと |
|---|---|---|
| `crate::` | 自 crate の root から | `/`（絶対パス） |
| `self::` | 今いるモジュールから | `./` |
| `super::` | 親モジュールから | `../` |
| `std::` / `serde::` など | 外部 crate（依存先・標準ライブラリ）の root から | 別ドライブの絶対パス |
| （名前だけ） | 今のスコープにある名前から | `./`（`self::` と同じ扱い） |

```rust
// src/journal.rs   （crate::journal）
use crate::account::AccountCode;   // 絶対パス: root から
use super::account::AccountCode;   // 相対パス: 親（= crate root）から。上と同じものを指す
```

### どちらを使うか

- **離れたモジュールは `crate::`**。ファイルを別の階層に移しても、指している先が動かなければ直さなくてよい
- **すぐ上の親は `super::`**。特にテストモジュール（`use super::*;`、10 章）と、親子で一緒に動く小さなモジュール
- `super::super::` が出てきたら `crate::` に書き換える

### `crate::` と crate 名

自分の crate を自分の中から `ledger::` と名前で指すことは**できない**。中からは `crate::`、外（別の crate、`tests/`、同じ package のバイナリ）からは `ledger::`。

package 名に `-` があると、コード上では `_` に変わる。`ledger-core` という package は `use ledger_core::...` で指す。

---

## 5. `use`: 名前を取り込む

`use` は「長いパスに短い名前を付ける」だけ。**ファイルを読み込む働きは無い**（それは `mod` の仕事）。

```rust
use std::collections::BTreeMap;

let mut tb: BTreeMap<u32, i64> = BTreeMap::new();
// use しなければ std::collections::BTreeMap::new() と毎回書く
```

### まとめて書く・別名を付ける

```rust
use std::collections::{BTreeMap, HashMap};
use std::io::{self, Write};          // self で std::io 自体も取り込む → io::Result と書ける
use std::fmt::Result;
use std::io::Result as IoResult;     // 名前が衝突するので別名（E0252 を避ける）
```

### `use` はそのモジュールの中だけで効く

**`use` は子モジュールに引き継がれない**。`main.rs` の先頭で `use std::collections::HashMap;` しても、`mod account;` の中（`account.rs`）では使えない。JS の `import` がファイルごとなのと同じで、**ファイル（モジュール）ごとに必要な `use` を書く**。

```rust
// src/main.rs
use std::collections::HashMap;
mod account;
```

```rust
// src/account.rs
fn f() -> HashMap<u32, String> { todo!() }  // E0412: cannot find type `HashMap` in this scope
```

同じ理由で、インラインの `mod tests { }` の中でも親の `use` は効かない。`use super::*;` は親で**定義された**名前に加えて、親が `use` した名前も取り込むので、テストではこれで足りることが多い（10 章）。

### 慣習: 何を取り込むか

| 対象 | 慣習 | 例 |
|---|---|---|
| 関数 | **親モジュールまで**取り込み、呼ぶときに 1 段付ける | `use std::mem;` → `mem::swap(&mut a, &mut b)` |
| 型（struct / enum / trait） | **型そのもの**を取り込む | `use std::collections::HashMap;` → `HashMap::new()` |
| 名前が衝突する型 | 親モジュールまで、または `as` | `fmt::Result` と `io::Result` |
| enum のバリアント | 取り込まず `Side::Debit` と書く。`match` が長いときだけ関数内で `use Side::*;` | |

関数を親まで止めるのは、呼んでいる場所で「どこの関数か」が見えるようにするため。`swap(...)` だけだと自作か標準かわからない。

### trait はスコープに入れないとメソッドが呼べない

```rust
let mut out = Vec::new();
out.write_all(b"hello")?;   // E0599: no method named `write_all` found
                             //  help: trait `Write` which provides `write_all` is implemented but not in scope
use std::io::Write;          // これを足すと呼べる
```

trait のメソッドは、その trait が `use` されている（または prelude にある）ときだけ呼べる。どの trait のメソッドか曖昧にならないようにするため。コンパイラが `help:` で入れるべき `use` を教えてくれる。名前を使わず、メソッドを呼ぶためだけなら `use std::io::Write as _;` と書ける。

### glob（`*`）

```rust
use crate::journal::*;   // journal の公開されている名前をすべて
```

- どこから来た名前か読み手にわからなくなるので、ふだんは使わない
- 例外は 3 つ: テストの `use super::*;`、ライブラリが用意した prelude モジュール（`use ledger::prelude::*;`）、長い `match` の中の `use Side::*;`
- 2 つの glob から同じ名前が来て、その名前を使うと E0659（ambiguous）。明示した `use` は glob より優先される

### `pub use`: 再エクスポート

`use` に `pub` を付けると、取り込んだ名前を**自分のモジュールの名前として外に見せる**。

```rust
// src/lib.rs
mod account;         // モジュール自体は非公開のまま
mod journal;

pub use account::AccountCode;
pub use journal::{Entry, Line, Side};
```

```rust
// 使う側（別の crate）
use ledger::{AccountCode, Entry};   // ledger::journal::Entry と書かなくてよい
```

- **内部のファイル構成と、公開する名前の構成を切り離せる**。ファイルを分け直しても、使う側の `use` は壊れない
- JS の `export { Entry } from "./journal.js";`（バレルファイル `index.js`）と同じ役割
- 標準ライブラリもこれを多用している。`std::collections::HashMap` の実体は `std::collections::hash::map` の中にある
- 非公開の名前は `pub use` できない（E0364 / E0365）

---

## 6. prelude: `use` しなくても使える名前

`Vec` / `String` / `Option` / `Some` / `Result` / `Ok` / `Box` / `Clone` / `Iterator` などを `use` せずに使えるのは、すべてのモジュールに **prelude** が自動で取り込まれているから。中身は `std::prelude::rust_2024` のような edition ごとのモジュールにある。

| edition | prelude に足されたもの |
|---|---|
| 2015 / 2018 | `Vec` / `String` / `Box` / `Option` / `Result` / `Clone` / `Copy` / `Iterator` / `ToString` / `Drop` など |
| 2021 | `TryFrom` / `TryInto` / `FromIterator` |
| 2024 | `Future` / `IntoFuture` |

- prelude に無いもの（`HashMap` / `BTreeMap` / `Rc` / `RefCell` / `fmt` / `io::Write` など）は `use` が要る
- edition を上げると、自作の trait と prelude の trait でメソッド名が衝突することがある（2021 で `try_into` が増えたときなど）。`cargo fix --edition` が直してくれる
- 外部 crate も「`use foo::prelude::*;` すればよく使う名前がそろう」という prelude モジュールを用意していることが多い

---

## 7. バイナリ crate とライブラリ crate

### 置き場所で決まる

| ファイル | できる crate | crate 名 |
|---|---|---|
| `src/main.rs` | バイナリ | package 名 |
| `src/lib.rs` | ライブラリ | package 名（`-` は `_`） |
| `src/bin/foo.rs` または `src/bin/foo/main.rs` | バイナリ（追加分） | `foo` |
| `examples/foo.rs` | 例（`cargo run --example foo`） | `foo` |
| `tests/foo.rs` | 統合テスト（10 章） | `foo` |

- 1 つの package にライブラリ crate は**最大 1 つ**、バイナリ crate はいくつでも
- `cargo new foo` はバイナリ、`cargo new --lib foo` はライブラリの雛形を作る

### `main.rs` と `lib.rs` を同居させる

**ロジックを `lib.rs` 側に置き、`main.rs` は薄くする**のが定石。

```
ledger/
├── Cargo.toml        [package] name = "ledger"
└── src/
    ├── lib.rs        pub mod journal; ...   ← ロジック
    ├── journal.rs
    └── main.rs       引数を読んで lib を呼ぶだけ
```

```rust
// src/main.rs
use ledger::Entry;        // 同じ package の lib を、外部 crate と同じように名前で指す

fn main() {
    // ...
}
```

注意点:

- `main.rs` と `lib.rs` は**別々の crate**。`main.rs` から見えるのは lib の `pub` なものだけで、`crate::` は `main.rs` 側の root を指す
- `main.rs` に `mod journal;` も書くと、`journal.rs` が lib と bin で**2 回**コンパイルされ、`ledger::journal::Entry` と `crate::journal::Entry` が別の型になる。bin からは `mod` せず、lib を `use` する
- `tests/` の統合テストは lib しか呼べない。ロジックを lib に置くのはテストのためでもある

---

## 8. 外部 crate と `Cargo.toml`

### 依存を足す

```bash
cargo add serde --features derive     # Cargo.toml の [dependencies] に追記される
cargo add --dev pretty_assertions     # テストだけで使う
```

```toml
[package]
name = "ledger"
version = "0.1.0"
edition = "2024"

[dependencies]
serde = { version = "1", features = ["derive"] }
csv = "1.3"

[dev-dependencies]
pretty_assertions = "1"
```

- `[dependencies]` に書いた crate は、コードで `use serde::Deserialize;` のように **crate 名から始まるパス**で使える。2018 edition 以降、`extern crate` は要らない
- `[dev-dependencies]` はテスト・例・ベンチマークでだけ使える。本体のコードからは見えない

### 版の書き方（SemVer）

`version = "1.3"` は「1.3 ちょうど」ではなく、**`^1.3`（1.3.0 以上 2.0.0 未満）**の意味。SemVer では「メジャーが同じなら互換」とみなすので、互換な範囲で最新を選ぶ。

| 書き方 | 範囲 |
|---|---|
| `"1.3"` / `"^1.3"` | `>=1.3.0, <2.0.0` |
| `"0.4"` | `>=0.4.0, <0.5.0`（0.x はマイナーが互換の境目） |
| `"~1.3"` | `>=1.3.0, <1.4.0` |
| `"=1.3.2"` | ちょうど 1.3.2 |

### `Cargo.lock`

実際に選ばれた版を記録するファイル。**コミットする**（今の Cargo の方針。バイナリでもライブラリでも）。`cargo update` で範囲内の最新に上げる。workspace では root に 1 つだけできる（このリポジトリの `rust/Cargo.lock`）。

### features

crate の機能を選んで有効にする仕組み。`serde` の `derive` のように、要らない人がコンパイル時間を払わずに済む。

- features は**足し算**。依存グラフのどこかで誰かが有効にすると、全体で有効になる
- 自分の crate にも `[features]` で定義でき、コードでは `#[cfg(feature = "csv")]` で切り替える

### 外部 crate を選ぶとき

- [crates.io](https://crates.io) のダウンロード数・最終更新日・ドキュメント（[docs.rs](https://docs.rs)）を見る
- `cargo doc --open` で、依存を含めたドキュメントを手元で読める
- 依存を 1 つ足すと、その依存先もまとめて入る。`cargo tree` で全体を確認する

---

## 9. workspace: 複数の package をまとめる

### このリポジトリの構成

```toml
# rust/Cargo.toml（workspace root。[package] は無い）
[workspace]
resolver = "3"
members = ["exercises/*"]
```

```
rust/
├── Cargo.toml          ← workspace root
├── Cargo.lock          ← workspace 全体で 1 つ
├── target/             ← ビルド成果物も共有（コンテナ内ではキャッシュ用ボリューム）
└── exercises/
    ├── hello/          ← package（Cargo.toml を持つ）
    ├── ownership/
    └── ...
```

- `members` に glob が使える。`exercises/` の下に `cargo new` するだけで workspace に入る
- `Cargo.lock` と `target/` を共有するので、同じ依存を何度もビルドしない
- `cargo run -p hello` / `cargo test -p errors` のように `-p` で package を選ぶ。root で `cargo test` すると全 package
- `resolver = "3"` は 2024 edition の既定の依存解決の方式。workspace root に `[package]` が無いと edition から推定できないので明示している

### package 同士で依存する

```toml
# apps/ledger-cli/Cargo.toml
[dependencies]
ledger = { path = "../ledger" }
```

`path` で同じ workspace の package を指す。これで `ledger-cli` から `use ledger::Entry;` と書ける。依存の向きは一方通行で、**循環はできない**（`ledger` から `ledger-cli` には依存できない）。

### 依存の版を root で揃える

```toml
# rust/Cargo.toml
[workspace.dependencies]
serde = { version = "1", features = ["derive"] }
```

```toml
# exercises/foo/Cargo.toml
[dependencies]
serde = { workspace = true }
```

複数の package が同じ crate を使うとき、版を 1 か所で管理できる。

### いつ package を分けるか

1 つの package の中でもモジュールで十分に整理できる。package を分けるのは:

- 別々に公開・再利用したい（ライブラリとして他でも使う）
- ビルドの単位を分けたい（大きくなって変更のたびの再コンパイルが重い）
- 依存を分けたい（CLI だけが `clap` を使い、ライブラリは軽く保つ）

最初は **1 package（lib + bin）**で始め、必要が出てから分ける（12 章）。

---

## 10. テストとモジュール

### 単体テスト: 同じファイルの `mod tests`

```rust
// src/journal.rs
pub fn is_balanced(debit: i64, credit: i64) -> bool {
    debit == credit
}

fn round(x: i64) -> i64 { x }   // 非公開

#[cfg(test)]                    // cargo test のときだけコンパイルする
mod tests {
    use super::*;               // 親（journal）の名前をすべて取り込む

    #[test]
    fn balanced() {
        assert!(is_balanced(1000, 1000));
    }

    #[test]
    fn private_is_visible() {
        assert_eq!(round(5), 5);   // 非公開関数もテストできる
    }
}
```

- `tests` は `journal` の**子**なので、親の非公開の名前が見える（3 章の規則そのもの）
- `#[cfg(test)]` があるので、通常のビルドにはテストコードが入らない
- 子モジュールなので親の `use` は効かない。`use super::*;` で取り込む（5 章）

### 統合テスト: `tests/` ディレクトリ

```
ledger/
├── src/lib.rs
└── tests/
    ├── trial_balance.rs    ← 1 ファイル = 1 つの crate
    └── common/
        └── mod.rs          ← テスト間で共有する補助関数
```

```rust
// tests/trial_balance.rs
use ledger::{Entry, TrialBalance};   // 外部の crate として、公開 API だけを使う

mod common;

#[test]
fn sums_by_account() {
    let entries = common::sample_entries();
    // ...
}
```

- `tests/` の各ファイルは**別の crate**。lib の `pub` なものしか見えない。「使う人と同じ立場」で API を試す
- 補助関数を `tests/common.rs` に置くと、それ自体が 1 つのテスト crate として実行されてしまう。`tests/common/mod.rs` に置くと避けられる（ここが `mod.rs` 方式を使う数少ない場面）
- バイナリだけの package（`main.rs` だけ）は `tests/` から呼べない。7 章の「ロジックは lib に」はこのためでもある

### ドキュメントテスト

`///` コメントの中のコードブロックも `cargo test` で実行される。外から使う例として書くので、`use ledger::...` から書く。

```rust
/// 貸借が一致しているか。
///
/// ```
/// assert!(ledger::is_balanced(1000, 1000));
/// ```
pub fn is_balanced(debit: i64, credit: i64) -> bool { debit == credit }
```

---

## 11. よくあるエラーと直し方

### コンパイルエラー

| エラー | メッセージ（要約） | 原因 | 直し方 |
|---|---|---|---|
| E0583 | file not found for module `foo` | `mod foo;` に対応する `foo.rs` / `foo/mod.rs` が無い。置いた階層が違う | エラーに出る 2 つのパスのどちらかに置く（2 章） |
| E0761 | file for module `foo` found at both `foo.rs` and `foo/mod.rs` | 2 つの方式が混ざった | どちらかに統一する（2 章） |
| E0433 | failed to resolve: use of undeclared crate or module `foo` | `mod foo;` を書いていない／`Cargo.toml` に依存が無い／パスの起点が違う | 親に `mod` を書く、`cargo add`、`crate::` から書く（1・4・8 章） |
| E0432 | unresolved import `crate::foo::Bar` | `use` のパスが間違っている | ツリーを root からたどり直す（4 章） |
| E0412 / E0425 | cannot find type `HashMap` / value `x` in this scope | 親で `use` したが、子モジュールには引き継がれない | そのファイルにも `use` を書く（5 章） |
| E0603 | function `secret` is private | 非公開の名前を、親・兄弟・外部から使った | `pub` / `pub(crate)` を付ける。途中のモジュールも確認（3 章） |
| E0616 | field `lines` of struct `Entry` is private | 非公開フィールドを外から読んだ | ゲッターを作る／`pub` にする（3 章） |
| E0451 | field `lines` of struct `Entry` is private（構造体リテラルで） | 非公開フィールドがある構造体を外で作った | コンストラクタ（`new`）を用意する（3 章） |
| E0624 | method `helper` is private | メソッドに `pub` が無い | `pub fn` にする（3 章） |
| E0599 | no method named `write_all` found … trait is not in scope | trait を `use` していない | `help:` に出る `use` を足す（5 章） |
| E0252 | the name `Result` is defined multiple times | 同じ名前を 2 回 `use` した | `as` で別名、または親モジュールまで取り込む（5 章） |
| E0659 | `Foo` is ambiguous | 2 つの glob から同じ名前が来た | 片方を明示的に `use` する（5 章） |
| E0364 / E0365 | `foo` is private, and cannot be re-exported | 非公開の名前を `pub use` した | 元の定義を `pub` / `pub(crate)` にする（5 章） |
| E0308 | expected `ledger::journal::Entry`, found `journal::Entry` | `main.rs` でも `mod journal;` して、同じファイルが 2 つの型になった | bin 側の `mod` を消し、lib を `use` する（7 章） |

### コンパイルは通るが、期待どおりに動かない

| 症状 | 原因 | 直し方 |
|---|---|---|
| 書いたファイルの中身がエラーにも警告にもならない | どこからも `mod` されておらず、コンパイルされていない | 親に `mod foo;` を書く（2 章） |
| `dead_code` 警告が大量に出る（bin の中） | bin crate では `pub` でも、使われていなければ未使用扱い | ロジックを lib に移す。lib の `pub` は外から使われる前提なので警告されない（7 章） |
| 統合テストのファイルが 1 つ増えた（`running 0 tests` が出る） | `tests/common.rs` がテスト crate として実行された | `tests/common/mod.rs` に移す（10 章） |
| 依存を更新したら挙動が変わった | `"1.3"` は `^1.3` で、`cargo update` すると 1.x の最新になる | `Cargo.lock` をコミットし、更新は意図して行う（8 章） |
| ある package だけで有効にした feature が、別の package でも効いている | features は workspace 全体で足し算される | feature に頼らない設計にするか、どこで有効になったか `cargo tree -e features` で確かめる（8 章） |

---

## 12. 設計の指針

- **モジュールは「一緒に変わるもの」でまとめる**: 「型」「関数」のような種類別ではなく、「仕訳」「試算表」のような概念ごと
- **既定は非公開、広げるのは必要になってから**: 非公開 → `pub(crate)` → `pub` の順に広げる。`pub` にしたものは外の利用者との約束になり、後から狭めると壊れる
- **フィールドは非公開にして、不変条件を型で守る**: 「貸借が一致した仕訳しか存在しない」をコンストラクタで保証する
- **公開 API は `lib.rs` の `pub use` で整える**: 内部のファイル構成と、外から見える名前を切り離す
- **ロジックは lib、`main.rs` は薄く**: 入出力（引数・ファイル・表示）だけを bin に置く。テストもしやすくなる
- **離れたモジュールは `crate::`、すぐ上は `super::`**
- **package を分けるのは理由ができてから**: まず 1 package の中のモジュールで整理する

### ステージ2（仕訳・試算表アプリ）でのスケッチ

1 package に lib と bin を同居させる構成。[`rust-iterators.md` §12](rust-iterators.md#12-設計の指針) の `Side` / `Line` / `Balance` を、モジュールに分けて置き直したもの。

```
apps/ledger/
├── Cargo.toml              [package] name = "ledger"
├── src/
│   ├── lib.rs              公開 API を pub use で整える
│   ├── account.rs          勘定科目コード
│   ├── journal.rs          仕訳（明細・貸借の検査）
│   ├── trial_balance.rs    試算表の集計
│   ├── reader.rs           CSV の読み込み（外部 crate の csv と名前がぶつからないよう別名）
│   └── main.rs             引数を読んで lib を呼び、表示する
└── tests/
    └── trial_balance.rs    公開 API だけを使ったテスト
```

```rust
// src/lib.rs
//! 仕訳と試算表

mod account;
mod journal;
mod trial_balance;
mod reader;

pub use account::AccountCode;
pub use journal::{Entry, JournalError, Line, Side};
pub use trial_balance::{Balance, TrialBalance};
pub use reader::parse_entries;
```

```rust
// src/account.rs
/// 勘定科目コード。u32 を直接使わず、型で区別する
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AccountCode(pub u32);
```

```rust
// src/journal.rs
use crate::account::AccountCode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side { Debit, Credit }

#[derive(Debug, Clone)]
pub struct Line {
    pub account: AccountCode,
    pub side: Side,
    pub amount: i64,
}

#[derive(Debug, PartialEq, Eq)]
pub enum JournalError {
    Empty,
    Unbalanced { debit: i64, credit: i64 },
}

/// 貸借が一致した仕訳。lines が非公開なので、外からは new を通してしか作れない
#[derive(Debug)]
pub struct Entry {
    lines: Vec<Line>,
}

impl Entry {
    pub fn new(lines: Vec<Line>) -> Result<Entry, JournalError> {
        if lines.is_empty() {
            return Err(JournalError::Empty);
        }
        let (debit, credit) = totals(&lines);
        if debit != credit {
            return Err(JournalError::Unbalanced { debit, credit });
        }
        Ok(Entry { lines })
    }

    pub fn lines(&self) -> &[Line] {
        &self.lines
    }
}

/// crate の中だけで使う補助関数
pub(crate) fn totals(lines: &[Line]) -> (i64, i64) {
    lines.iter().fold((0, 0), |(d, c), l| match l.side {
        Side::Debit => (d + l.amount, c),
        Side::Credit => (d, c + l.amount),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(account: u32, side: Side, amount: i64) -> Line {
        Line { account: AccountCode(account), side, amount }
    }

    #[test]
    fn rejects_unbalanced() {
        let r = Entry::new(vec![line(101, Side::Debit, 1000), line(401, Side::Credit, 900)]);
        assert_eq!(r.unwrap_err(), JournalError::Unbalanced { debit: 1000, credit: 900 });
    }
}
```

```rust
// src/trial_balance.rs
use std::collections::BTreeMap;

use crate::account::AccountCode;
use crate::journal::{Entry, Side};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Balance {
    pub debit: i64,
    pub credit: i64,
}

#[derive(Debug, Default)]
pub struct TrialBalance {
    rows: BTreeMap<AccountCode, Balance>,
}

impl TrialBalance {
    pub fn from_entries<'a>(entries: impl IntoIterator<Item = &'a Entry>) -> TrialBalance {
        let mut rows: BTreeMap<AccountCode, Balance> = BTreeMap::new();
        for line in entries.into_iter().flat_map(Entry::lines) {
            let b = rows.entry(line.account).or_default();
            match line.side {
                Side::Debit => b.debit += line.amount,
                Side::Credit => b.credit += line.amount,
            }
        }
        TrialBalance { rows }
    }

    /// 科目コード順に並ぶ
    pub fn rows(&self) -> impl Iterator<Item = (AccountCode, Balance)> {   // 2024 edition では + '_ が要らない
        self.rows.iter().map(|(&a, &b)| (a, b))
    }
}
```

```rust
// src/main.rs
use ledger::{parse_entries, TrialBalance};   // lib を外部 crate と同じように使う。mod は書かない

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("CSV のパスを指定してください")?;
    let text = std::fs::read_to_string(path)?;
    let entries = parse_entries(&text)?;
    let tb = TrialBalance::from_entries(&entries);
    for (account, b) in tb.rows() {
        println!("{}: 借方 {} / 貸方 {}", account.0, b.debit, b.credit);
    }
    Ok(())
}
```

- `lib.rs` ではモジュールを非公開にして、`pub use` で名前だけ公開している。使う側は `ledger::Entry` と書けばよく、`journal.rs` を分割し直しても影響しない
- `Entry` の `lines` が非公開なので、**貸借が一致しない `Entry` は crate の外では作れない**。`TrialBalance` は `Entry` を受け取る時点で検査済みを前提にできる
- `totals` は `pub(crate)`。CSV の読み込みで仕訳ごとのエラーメッセージを作るときなど、crate の中では再利用するが、公開 API にはしない
- `main.rs` は `mod` を書かずに `use ledger::...` だけ。CSV 読み込み（`reader.rs`）の中身は省略。`parse_entries` は `Result<Vec<Entry>, _>` を返し、エラー型は `std::error::Error` を実装している前提（[`rust-error-handling.md`](rust-error-handling.md)）
- CLI 引数の解析に `clap` を入れたくなったら、lib を軽く保つため、そのときに bin を別 package（`apps/ledger-cli/`）に分けて `ledger = { path = "../ledger" }` で依存させる（9 章）

---

## 13. 理解度チェック

答えを見ずに、自分の言葉で説明できるか確かめる（マトリクスの L7 を埋める前に）。

- [ ] package / crate / module の違い。それぞれ JS の何に近く、どこが違うか
- [ ] 1 つの package に入れられるライブラリ crate とバイナリ crate の数
- [ ] `.rs` ファイルを置いただけではコンパイルされない理由
- [ ] `mod foo;` と `use foo;` の違い
- [ ] `mod foo;` と書いたとき、コンパイラが探す 2 つのファイルの場所
- [ ] 非公開の名前が見える範囲を 1 文で。親・子・兄弟のどこから見えるか
- [ ] `pub fn` なのに外部の crate から呼べないのはどういうときか
- [ ] `pub(crate)` と `pub` の使い分け
- [ ] `pub struct` のフィールドが外から見えない理由と、それを使って何が保証できるか
- [ ] enum のバリアントには個別に `pub` を付けない理由
- [ ] `crate::` と `super::` の使い分け。自分の crate を中から crate 名で指せない理由
- [ ] `main.rs` の `use` が `mod` したファイルの中で効かない理由
- [ ] 関数は親モジュールまで、型はそのものを `use` する慣習の理由
- [ ] trait をスコープに入れないとメソッドが呼べない理由
- [ ] `pub use` で何ができるか。JS のどの書き方に近いか
- [ ] `Vec` や `Option` を `use` せずに使える理由
- [ ] ロジックを `lib.rs` に置き、`main.rs` を薄くする理由（2 つ以上）
- [ ] `main.rs` でも `mod journal;` すると何が起きるか
- [ ] `Cargo.toml` の `version = "1.3"` が許す版の範囲と、`Cargo.lock` の役割
- [ ] workspace で `Cargo.lock` と `target/` を共有する利点
- [ ] `#[cfg(test)] mod tests` から非公開の関数をテストできる理由
- [ ] 単体テスト（`mod tests`）と統合テスト（`tests/`）で、見える範囲がどう違うか
- [ ] package を分けるべきとき・分けなくてよいとき
