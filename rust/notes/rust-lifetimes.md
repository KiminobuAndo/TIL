# ライフタイム（S3 深掘り）

> [`rust-ownership-borrowing.md`](rust-ownership-borrowing.md) の S3 の続編。基本（`longest`・省略規則の一覧・`&'static T` と `T: 'static` の違い）はそちらにあるので、先に読むこと。
> このファイルでは「注釈をどう設計するか」と「なぜ通らないのか」を扱う。
> コードは 2024 edition 前提の抜粋（`use` や `main` は適宜省略）。対応する `exercises/` の crate はまだ無く、**サンプルとエラー番号はコンパイラで未検証**。エラーになる例も含め、手元で試して確かめること。
> マトリクス（`rust-3layer-matrix.md`）の S3 には**このファイルを写さず**、自分の言葉で書くこと。

---

## 目次

0. [前提: 値の寿命と参照のライフタイムは別物](#0-前提-値の寿命と参照のライフタイムは別物)
1. [注釈は「どこから借りたか」の契約](#1-注釈はどこから借りたかの契約)
2. [省略規則の落とし穴](#2-省略規則の落とし穴)
3. [構造体とライフタイム](#3-構造体とライフタイム)
4. [ライフタイム境界](#4-ライフタイム境界)
5. [部分型と変性](#5-部分型と変性)
6. [`dyn Trait` / `impl Trait` とライフタイム](#6-dyn-trait--impl-trait-とライフタイム)
7. [クロージャと `for<'a>`](#7-クロージャと-fora)
8. [スレッドと `'static`](#8-スレッドと-static)
9. [正しそうなのに通らないコード](#9-正しそうなのに通らないコード)
10. [よくあるコンパイルエラーと直し方](#10-よくあるコンパイルエラーと直し方)
11. [設計の指針](#11-設計の指針)
12. [理解度チェック](#12-理解度チェック)

---

## 0. 前提: 値の寿命と参照のライフタイムは別物

「寿命」という言葉で、次の 2 つを混同しやすい。

| | 値が有効な期間 | 参照のライフタイム（`'a`） |
|---|---|---|
| 何の話か | 値が作られてから、ムーブまたは drop されるまで | 参照が有効でなければならない期間 |
| 決まり方 | 所有権とスコープ | コンパイラが参照の使われ方などから推論する |
| 注釈で変わるか | 変わらない | 変わらない。注釈は参照どうしの関係（制約）を書くもの |

借用チェッカーは、**借用が有効な間に、参照先を壊す操作（drop・ムーブ・競合する変更）が無いか**を調べる。

```rust
let mut s = String::from("abc");   // 値 s が有効になる
let r = &s;                        // 借用が始まる
println!("{r}");                   // r の最後の使用。借用はここまで（NLL）
s.push('d');                       // OK: s は有効で、借用は終わっている
println!("{s}");
```

ライフタイムは**コンパイル時にだけ使う情報**で、実行時のコストは無い。JS では、参照で到達できるオブジェクトを GC が回収しないので、この検査自体が要らない。

---

## 1. 注釈は「どこから借りたか」の契約

`<'a>` はジェネリクスの一種。`<T>` の具体的な型と同じように、`'a` の具体的な期間も呼び出しごとに推論される。

シグネチャの `'a` は、入力と出力の**借用関係**を表す。

```rust
// 戻り値は text から借りる。prefix からは借りない
fn after_prefix<'a>(text: &'a str, prefix: &str) -> &'a str {
    text.strip_prefix(prefix).unwrap_or(text)
}

let text = String::from("売上:1000");
let rest;
{
    let prefix = String::from("売上:");
    rest = after_prefix(&text, &prefix);
}                        // prefix は drop されるが、rest とは無関係
println!("{rest}");      // OK
```

`prefix` にも `'a` を付けると、戻り値が `prefix` からも借りている扱いになり、上の呼び出しは E0597 になる。**関数の中身が同じでも、シグネチャが変われば呼び出し側の制約も変わる**。

| シグネチャ | 呼び出し側から見た意味 |
|---|---|
| `fn f<'a>(x: &'a str, y: &str) -> &'a str` | 戻り値は `x` から借りる |
| `fn f<'a>(x: &'a str, y: &'a str) -> &'a str` | 戻り値は `x` と `y` のどちらから借りている可能性もある |
| `fn f(x: &str, y: &str) -> String` | 戻り値は所有された値。借用関係は無い |

`'a` を共有しても、2 つの引数の参照先が同じ期間だけ有効である必要は無い。長い方の参照は短いライフタイムに縮められるので（5 章）、両方に共通する期間が選ばれる。

契約に反する実装はエラーになる:

```rust
fn wrong<'a>(x: &'a str, y: &str) -> &'a str {
    y       // error[E0621]: explicit lifetime required in the type of `y`
}
```

コンパイラは `y` に `'a` を付けるよう提案することがある。ただし、**従う前に、本当に `y` から借りる関数にしたいのかを考える**。`x` を返すつもりだったなら、直すべきなのは注釈ではなく実装。

### ローカル変数への参照は返せない（E0515）

```rust
fn make<'a>() -> &'a str {
    let s = String::from("hi");
    s.as_str()      // error[E0515]: cannot return value referencing local variable `s`
}
```

`'a` を書くと E0106 は消えるが、`s` が関数の終わりで drop されることは変わらない。`String` を返す。

---

## 2. 省略規則の落とし穴

省略規則は関数の中身を見ずに機械的に適用される。そのため、**コンパイルは通っても、意図より厳しい契約になる**ことがある。

### `&self` があると、戻り値は `self` から借りる

```rust
struct Parser<'a> {
    rest: &'a str,       // 元の文字列のうち、まだ読んでいない部分
}

impl<'a> Parser<'a> {
    // 省略すると、戻り値は &mut self から借りる扱いになる
    fn next_word_short(&mut self) -> Option<&str> {
        self.next_word()
    }

    // 戻り値は、元の文字列（'a）から借りる
    fn next_word(&mut self) -> Option<&'a str> {
        let s = self.rest.trim_start();
        if s.is_empty() {
            self.rest = s;
            return None;
        }
        let end = s.find(char::is_whitespace).unwrap_or(s.len());
        let (word, rest) = s.split_at(end);
        self.rest = rest;
        Some(word)
    }
}
```

違いは、呼び出し側で結果を 2 つ同時に使うと分かる:

```rust
let mut p = Parser { rest: "借方 現金 1000" };

// let a = p.next_word_short();
// let b = p.next_word_short();   // error[E0499]: a が生きている間は p を再び可変借用できない
// println!("{a:?} {b:?}");

let a = p.next_word();
let b = p.next_word();            // OK: a は p ではなく元の文字列から借りている
println!("{a:?} {b:?}");          // Some("借方") Some("現金")
```

`self.rest` の型 `&'a str` は `Copy` なので、`self` を短く借りている間でも、`'a` の参照をコピーして取り出せる。

**判断基準**: 戻り値の参照先が `self` の所有するデータなら、省略してよい。`self` が持つ `&'a T` の参照先なら、`&'a T` を返すことを検討する。

### `'_` で借用を見えるようにする

`'_` は「ここにライフタイムがあるが、名前は付けない」という印。

```rust
struct Excerpt<'a> {
    part: &'a str,
}

fn excerpt(s: &str) -> Excerpt<'_> {     // 戻り値が s から借りていると分かる
    Excerpt { part: s }
}
```

`-> Excerpt` とも書けるが、型の定義を見ないと借用していることに気付けない。Rust 1.89 以降では、このような紛らわしい省略に `mismatched_lifetime_syntaxes` の警告が出る。

---

## 3. 構造体とライフタイム

`Excerpt<'a>` は、**`'a` のデータを借りている型**。値が使われている間は、参照先も有効でなければならない。

### ライフタイム引数を分ける場面

フィールドごとに参照先が違い、**片方の参照だけを長く使いたい**なら、別々のライフタイムにする。

```rust
struct Finder<'t, 'k> {
    text: &'t str,
    keyword: &'k str,
}

impl<'t> Finder<'t, '_> {
    fn find(&self) -> Option<&'t str> {      // text からだけ借りる
        let start = self.text.find(self.keyword)?;
        Some(&self.text[start..start + self.keyword.len()])
    }
}

let text = String::from("売掛金の回収");
let found;
{
    let keyword = String::from("売掛金");
    let finder = Finder { text: &text, keyword: &keyword };
    found = finder.find();
}                                           // finder と keyword は drop される
println!("{found:?}");                      // OK: found は text から借りている
```

両方のフィールドを `'a` にして `Option<&'a str>` を返すと、`found` が `keyword` の借用にも縛られ、E0597 になる。フィールドから取り出した参照を別々に使わないなら、1 つで足りることが多い。

### `&'a mut self` を避ける

```rust
impl<'a> Parser<'a> {
    fn bad(&'a mut self) -> Option<&'a str> {    // self の借用にも 'a を使っている
        self.next_word()
    }
}

let mut p = Parser { rest: "a b" };
p.bad();
// p.bad();     // error[E0499]: 1 回目の戻り値を使っていなくてもエラー
```

`Parser<'a>` の `'a` と `&'a mut self` の `'a` が同じなので、「**`Parser` が借りているデータのライフタイムと同じ期間、`Parser` 自身を可変借用する**」という意味になる。`&mut T` は `T` について不変（5 章）なので、`Parser<'a>` の `'a` を縮めて逃げることもできない。結果として、1 回呼ぶと `p` を使えなくなる。

エラーを消そうとして `self` に `'a` を付けるのは典型的な失敗。まず `&mut self` のまま、**戻り値だけに `'a` を付ける**。

### 自己参照構造体は普通には作れない

```rust
struct Doc<'a> {
    text: String,
    first: &'a str,      // text の中を指したい
}

let text = String::from("hello");
let first = &text[..1];
// let doc = Doc { text, first };   // error[E0505]: 借用中の text はムーブできない
```

`String` をムーブしてもヒープ上の文字列は動かない。しかし借用チェッカーは、「ムーブしても参照先は動かない」という `String` の内部事情を使わず、借用中の `text` のムーブを禁止する。また、`'a` は構造体の外にあるデータの借用を表すもので、「同じ構造体の別フィールドを借りる」という関係は表せない。

直し方:

- 参照の代わりに**位置**（`Range<usize>` や添字）を持ち、使うときにスライスを作る
- データの所有者と、それを借りる構造体（`Parser<'a>` など）を分ける
- `first` も `String` にして所有させる

位置を持つ場合は、元の文字列を変更すると位置が古くなる。この不整合は借用チェッカーでは検出できないので、`text` を非公開にするなどして変更を制限する。

---

## 4. ライフタイム境界

| 書き方 | 読み方 | 意味 |
|---|---|---|
| `'a: 'b` | `'a` は `'b` より長生きする（outlives） | `'a` は `'b` と同じか、それより長い |
| `T: 'a` | `T` は `'a` の間有効でいられる | `T` の中の借用が、すべて `'a` 以上有効（借用が無い型なら常に満たす） |
| `T: 'static` | 上の `'a` が `'static` の場合 | `T` は `'static` より短い借用を含まない |

`:` は「以上」と読むと覚えやすい。

```rust
// 'a は 'b 以上なので、&'a str を &'b str として返せる
fn choose<'a: 'b, 'b>(x: &'a str, y: &'b str) -> &'b str {
    if x.is_empty() { y } else { x }
}
```

この関数は、`'a` 1 つだけでも同じように使える。呼び出し側で長い方の参照を縮められるからだ。境界を書くのは、**別々のライフタイムを残したまま、その関係が必要なとき**だけでよい。

構造体では、フィールドから分かる境界は推論される:

```rust
struct Holder<'a, T> {       // T: 'a は書かなくてよい
    value: &'a T,
}
```

`&'a T` という型が成り立つには、`T` の中の参照も `'a` の間有効でなければならない。そのため、`T: 'a` が自動で導かれる。

---

## 5. 部分型と変性

### 長いライフタイムは、短いライフタイムとして使える

`'static: 'a` なので、`&'static str` は `&'a str` が必要な場所に渡せる。長く有効な参照を、その一部の期間だけ使っても安全だからだ。このとき、`&'static str` は `&'a str` の**部分型**（subtype）だという。

### `&mut` の中身は縮められない

では、`&mut &'static str` を `&mut &'a str` として渡せるだろうか。もし渡せると、次のコードでダングリング参照ができてしまう:

```rust
fn replace<'a>(slot: &mut &'a str, value: &'a str) {
    *slot = value;
}

let mut s: &'static str = "literal";
{
    let local = String::from("temp");
    // replace(&mut s, &local);   // error[E0597]: `local` does not live long enough
}
println!("{s}");        // replace が通ると、s は drop 済みの local を指してしまう
```

`slot` を通して短命な参照を**書き込める**のが問題。そのため、`&mut T` の `T` は別のライフタイムの型に置き換えられない。これを「`T` について**不変**（invariant）」という。ここでの「不変」は、`mut` が付かない「不変参照」とは別の意味。

| 型 | 変性 | 意味 |
|---|---|---|
| `&'a T` | `'a` と `T` について共変 | どちらのライフタイムも縮められる |
| `&'a mut T` | `'a` は共変、`T` は不変 | 可変借用自体の期間は縮められるが、中身の型は変えられない |
| `Box<T>` / `Vec<T>` / `Option<T>` | 共変 | `Vec<&'static str>` を `Vec<&'a str>` として使える |
| `Cell<T>` / `RefCell<T>` | 不変 | `&` 越しでも書き換えられるため |
| `fn(T) -> U` | `T` は反変、`U` は共変 | 短い参照を受け取れる関数は、長い参照も受け取れる |

- **共変**（covariant）: ライフタイムの長短と同じ向きに、型を置き換えられる
- **反変**（contravariant）: 逆向きに置き換えられる（主に関数の引数）
- **不変**（invariant）: 置き換えられない

表をすべて暗記しなくてよい。**書き込める場所では、中身のライフタイムを縮められない**と覚えておけば、`&mut` や `RefCell` が絡むエラーを理解しやすい。

TS との対比: TS では `Dog[]` を `Animal[]` の変数に代入でき、その変数を通して `Cat` を追加できてしまう（配列の要素型を共変として扱うため）。Rust の `&mut Vec<T>` は `T` について不変なので、同じ種類の穴ができない。ただし、Rust の部分型は主に**ライフタイム**の話で、struct の継承によるものではない。

---

## 6. `dyn Trait` / `impl Trait` とライフタイム

参照を含む値は、`dyn Trait` や `impl Trait` で具体的な型を隠しても、**借用していることに変わりはない**。

### `dyn Trait` の既定のライフタイム

| 書き方（関数シグネチャなど） | 省略せずに書くと |
|---|---|
| `Box<dyn Trait>` | `Box<dyn Trait + 'static>` |
| `&'a dyn Trait` | `&'a (dyn Trait + 'a)` |

`Box<dyn Trait>` に借用を含む値を入れて返すなら、`+ '_` か `+ 'a` を付ける:

```rust
// Box<dyn Iterator<Item = i64>> だけだと 'static が要求され、
// error: lifetime may not live long enough
fn amounts(xs: &[i64]) -> Box<dyn Iterator<Item = i64> + '_> {
    Box::new(xs.iter().copied())
}
```

ジェネリクスの値を `Box<dyn Trait>` に入れるときも同じ:

```rust
use std::fmt::Debug;

// fn boxed<T: Debug>(t: T) -> Box<dyn Debug> {      // error[E0310]: T が 'static とは限らない
//     Box::new(t)
// }

fn boxed<'a, T: Debug + 'a>(t: T) -> Box<dyn Debug + 'a> {   // 借用を含む T も渡せる
    Box::new(t)
}
```

借用を含む値を受け付けなくてよいなら、`T: Debug + 'static` でもよい。

### `impl Trait` は借用を捕捉する（2024 edition）

2024 edition では、戻り値の `impl Trait` が、スコープ内のジェネリクスの型引数とライフタイムを**既定ですべて捕捉**する（名前を省略したライフタイムも含む）。

```rust
fn evens(xs: &[i64]) -> impl Iterator<Item = i64> {    // xs の借用を捕捉する
    xs.iter().copied().filter(|n| n % 2 == 0)
}
```

2021 edition 以前の通常の関数では、型引数は捕捉されるが、ライフタイムはシグネチャの `impl Trait` の境界に現れたものしか捕捉されない。そのため上のコードは E0700 になり、`+ '_` などが必要だった。古い記事を読むときは、edition を確認する。

逆に、2024 edition では**実際には借りていないのに、借りている扱いになる**ことがある:

```rust
use std::fmt::Display;

fn count_label(xs: &[i64]) -> impl Display {
    format!("{} 件", xs.len())       // String なので、xs からは借りていない
}

let mut v = vec![1, 2, 3];
let label = count_label(&v);
// v.push(4);       // error[E0502]: シグネチャ上、label が v を借りている
println!("{label}");
```

`use<>` を付けると、何も捕捉しないと明示できる:

```rust
fn count_label(xs: &[i64]) -> impl Display + use<> {
    format!("{} 件", xs.len())
}
```

- `use<'a, T>` のように、捕捉するものを並べて書く
- 現在の制限として、スコープ内の型引数は原則すべて並べる必要がある。`T` があるなら、`use<>` ではなく `use<T>` と書く
- この例なら、`String` を返す方が単純。`use<>` は、具体的な型を隠したいときに使う

---

## 7. クロージャと `for<'a>`

### どんなライフタイムでも受け取れる関数

`for<'a> Fn(&'a str) -> &'a str` は、「**どんな `'a` に対しても**、`&'a str` を受け取って `&'a str` を返せる」という意味。これを高階トレイト境界（HRTB: Higher-Ranked Trait Bounds）という。

```rust
fn trimmed_len<F>(f: F) -> usize
where
    F: for<'a> Fn(&'a str) -> &'a str,
{
    let local = String::from("  hi  ");
    f(&local).len()        // この関数の中だけで有効な参照を渡す
}

trimmed_len(str::trim);    // 2
```

`'a` を**誰が選ぶか**が違う:

| 書き方 | `'a` を選ぶ側 | 関数内の `local` を渡せるか |
|---|---|---|
| `fn f<'a, F: Fn(&'a str) -> &'a str>(f: F)` | `f` の呼び出し側 | 渡せない（E0597）。`'a` は関数の呼び出しより長く、`local` はそこまで有効でない |
| `fn f<F: for<'a> Fn(&'a str) -> &'a str>(f: F)` | クロージャを呼ぶ側（ここでは `f` の中） | 渡せる |

`Fn(&str) -> &str` と書けば、省略規則によって `for<'a> Fn(&'a str) -> &'a str` と同じ意味になる。**普段は `for<'a>` を書かなくてよい**が、エラーメッセージに出てきたときに読めるようにしておく。

### クロージャを変数に入れると通らないことがある

```rust
// let id = |s: &str| s;     // error: lifetime may not live long enough

fn id(s: &str) -> &str { s }                  // 関数なら省略規則が働く
trimmed_len(|s| s.trim());                    // 境界から、引数と戻り値の関係が分かる
```

クロージャには、関数の省略規則がそのままは適用されない。`|s: &str| s` だけでは、引数と戻り値が同じライフタイムだと推論されない。**境界のある関数へ直接渡す**か、**通常の関数にする**とよい。

---

## 8. スレッドと `'static`

`thread::spawn` は、呼び出した関数が先に終わってもスレッドが動き続ける可能性があるので、クロージャに `'static` を要求する。

```rust
use std::thread;

let v = vec![1, 2, 3];
// let h = thread::spawn(|| println!("{v:?}"));      // error[E0373]: v を借りているかもしれない
let h = thread::spawn(move || println!("{v:?}"));    // OK: v をクロージャへムーブする
h.join().unwrap();
```

`move` は、捕捉する変数をクロージャへムーブ（`Copy` ならコピー）する。**捕捉した変数が参照なら、移るのは参照だけ**で、参照先は所有できない:

```rust
fn print_later(s: &str) {
    // thread::spawn(move || println!("{s}"));       // error[E0521]: 借用が関数の外へ出てしまう
    let owned = s.to_string();
    thread::spawn(move || println!("{owned}"));      // OK: String を所有する
}
```

この例では `join` していないので、プログラムが先に終了すると、出力されないことがある。

### 借用したまま使うなら `thread::scope`

`thread::scope` は、**スコープを抜ける前に、中で起動したスレッドの終了を待つ**。そのため、外側のローカル変数を借用できる。

```rust
let v = vec![1, 2, 3];
thread::scope(|s| {
    s.spawn(|| println!("合計 {}", v.iter().sum::<i32>()));
    s.spawn(|| println!("件数 {}", v.len()));
});                        // 両方のスレッドの終了を待つ
println!("{v:?}");         // v はムーブされていない
```

| やりたいこと | 選ぶもの |
|---|---|
| 呼び出し元の処理とは独立して動かし続ける | `thread::spawn` + `move`（所有した値を渡す） |
| 複数の独立したスレッドでデータを共有する | `Arc<T>`（変更するなら `Arc<Mutex<T>>` など） |
| 今の関数の中で並列処理を終える | `thread::scope`（借用で足りる） |

`'static` を要求されたときに、`Box::leak` で無理に `&'static` を作らない。メモリを意図的に解放しないままにする方法なので、プログラムの終了まで使う設定値など、用途を限定する。

---

## 9. 正しそうなのに通らないコード

借用チェッカーは安全性を優先する。**実行時には問題が起きないコードでも、安全だと証明できなければ拒否する**。

### 条件によって参照を返す

```rust
use std::collections::HashMap;

fn get_or_zero<'a>(map: &'a mut HashMap<String, i64>, key: &str) -> &'a mut i64 {
    if let Some(v) = map.get_mut(key) {
        return v;
    }
    map.insert(key.to_string(), 0);   // NLL では error[E0499]
    map.get_mut(key).unwrap()
}
```

見つからなかった場合、`v` の借用は残らない。しかし NLL では、`return v` の経路のために借用が `'a` まで延び、見つからなかった経路でも借用中だと判定される。これは NLL の既知の制限で、次世代の借用チェッカー Polonius が解決を目指している。**使っているバージョンで今もエラーになるかは、手元で確認する**。

`HashMap` なら `entry` を使う:

```rust
fn get_or_zero<'a>(map: &'a mut HashMap<String, i64>, key: &str) -> &'a mut i64 {
    map.entry(key.to_string()).or_insert(0)
}
```

この書き方では、キーが存在する場合も `String` を作る。それが問題になるなら、`contains_key` で先に確認し、必要なら挿入してから `get_mut` を呼ぶ。検索回数は増えるが、参照を持ったまま分岐しないので通る。

### メソッドを通すと、`self` 全体を借りる

```rust
struct Ledger {
    amounts: Vec<i64>,
    total: i64,
}

impl Ledger {
    fn amounts(&self) -> &[i64] {
        &self.amounts
    }

    fn recalc(&mut self) {
        self.total = 0;
        // for n in self.amounts() {     // self 全体を借りる
        //     self.total += n;          // error[E0506]: 借用中の self.total には代入できない
        // }
        for n in &self.amounts {         // amounts フィールドだけを借りる
            self.total += n;             // OK: total は別のフィールド
        }
    }
}
```

関数内でフィールドに直接アクセスすれば、コンパイラは**別々のフィールドへの借用**だと分かる。メソッド呼び出しではシグネチャしか見ないので、`&self` は `self` 全体の借用になる。1 章の「シグネチャが契約」と同じ理由。

直し方:

- フィールドに直接アクセスする
- 必要なフィールドだけを引数で受け取る関数に分ける
- 先に計算し、借用が終わってから代入する: `let sum = self.amounts().iter().sum();` → `self.total = sum;`

---

## 10. よくあるコンパイルエラーと直し方

番号付きのエラーの詳細は `rustc --explain E0597` のように調べる。同じ原因でも、コードの形によって別のエラーになることがある。

| エラー | メッセージ（要約） | 原因 | 典型的な直し方 |
|---|---|---|---|
| E0106 | missing lifetime specifier | 省略規則で補えない／構造体の参照フィールドに注釈が無い | 借用元に合わせて注釈を書く／所有した値を使う |
| E0261 | use of undeclared lifetime name `'a` | `'a` を宣言せずに使った | `fn f<'a>` や `impl<'a>` で宣言する |
| E0621 | explicit lifetime required in the type of `y` | 戻り値などに必要な関係が、引数の型に書かれていない | 借用元が正しいか確認し、正しければ注釈を付ける。違えば実装を直す |
| 番号なし | lifetime may not live long enough | 必要な outlives 関係を証明できない | 借用元・境界・`dyn Trait` の既定のライフタイムを確認する |
| E0515 | cannot return reference to / value referencing local variable | ローカル変数から借りた値を返そうとした | 所有した値を返す |
| E0597 | does not live long enough | 参照が使われている間に参照先が drop される | 参照先を外側のスコープに置く／不要な `'a` の共有をやめる／所有する |
| E0716 | temporary value dropped while borrowed | 一時的な値への参照を、その値が drop された後に使った | 一時的な値を先に `let` で変数に入れる |
| E0499 | cannot borrow as mutable more than once at a time | 可変借用が重なった | 戻り値が不要に `self` から借りていないか、`&'a mut self` を使っていないか確認する |
| E0502 | 可変借用と不変借用の競合 | 共有中の値を変更しようとした、またはその逆 | 借用を先に使い終える／`impl Trait` の不要な捕捉を `use<>` で外す |
| E0505 | cannot move out because it is borrowed | 借用中の値をムーブした | 借用を先に使い終える／自己参照をやめる |
| E0506 | cannot assign because it is borrowed | 借用中の場所に代入した | 借用を先に使い終える／フィールド単位で借りる |
| E0309 / E0310 | the parameter type `T` may not live long enough | 型引数に必要な境界が無い（E0310 は `'static` が必要な場合） | `T: 'a` / `T: 'static` を付ける。`dyn Trait` なら `+ 'a` も検討する |
| E0373 | closure may outlive the current function | 借用したクロージャが、関数より長く使われる可能性がある | `move` を付ける。スレッドなら `thread::scope` も検討する |
| E0521 | borrowed data escapes outside of function | 引数の借用を、`'static` を要求するスレッドなどに渡した | 所有した値を渡す／`thread::scope` を使う |
| E0700 | hidden type captures lifetime that does not appear in bounds | `impl Trait` の中身が、捕捉を許されていないライフタイムを含む | edition を確認する／`use<'a>` などで捕捉を明示する |

E0716 の例:

```rust
// let s = String::from(" hi ").trim();     // 一時的な String はこの文の終わりで drop
// println!("{s}");                          // この使用があるため、上の行が E0716 になる

let owned = String::from(" hi ");
let s = owned.trim();
println!("{s}");
```

読み方のコツ: 次の順に確認する。

1. **参照先の所有者は誰か**
2. **参照を最後に使うのはどこか**
3. その間に、drop・ムーブ・競合する借用・代入が無いか
4. 関数が関わるなら、**シグネチャの借用関係は実際より厳しくなっていないか**

いきなり `'a` や `'static` を足さず、まず 1〜4 を確認する。

---

## 11. 設計の指針

- **まず注釈なしで書く**: 省略規則で足りるなら、名前を付けない。型の中に隠れた借用は `'_` で見えるようにする
- **借用元だけを結び付ける**: 何にでも同じ `'a` を付けると、呼び出し側の制約が増える
- **`&'a mut self` は避ける**: 必要なら、まず戻り値だけに `'a` を付ける
- **短い処理は借用、長く保存する値は所有**: パーサの途中結果は `&'a str`、アプリの状態は `String` を基本にする
- **`'static` をエラー消しに使わない**: 必要なのが `&'static T` なのか、所有した値でも満たせる `T: 'static` なのかを確認する
- **注釈が増えすぎたら、所有者を見直す**: データの所有者と、それを借りて処理する側を分けられないか考える

ステージ2（仕訳・試算表アプリ）でのスケッチ。CSV を解析する間は元の文字列を借り、アプリに保存するときに所有した値へ変換する。ここではライフタイムに集中するため、貸借の区分とエラーの種類を省き、金額は符号付きの整数にする:

```rust
use std::collections::HashMap;

/// 解析中に使う。文字列は元の CSV から借りる
#[derive(Debug, Clone, Copy)]
struct LineRef<'a> {
    date: &'a str,
    account: &'a str,
    amount: i64,
}

/// アプリに保存する。文字列を所有する
#[derive(Debug)]
struct Line {
    date: String,
    account: String,
    amount: i64,
}

impl LineRef<'_> {
    fn into_line(self) -> Line {
        Line {
            date: self.date.to_string(),
            account: self.account.to_string(),
            amount: self.amount,
        }
    }
}

/// "日付,勘定科目,金額" の 1 行を解析する
fn parse_line(s: &str) -> Option<LineRef<'_>> {
    let (date, rest) = s.split_once(',')?;
    let (account, amount) = rest.split_once(',')?;
    Some(LineRef {
        date: date.trim(),
        account: account.trim(),
        amount: amount.trim().parse().ok()?,
    })
}

/// キーはスライス lines ではなく、元の CSV（'a）から借りる
fn totals<'a>(lines: &[LineRef<'a>]) -> HashMap<&'a str, i64> {
    let mut map = HashMap::new();
    for line in lines {
        *map.entry(line.account).or_insert(0) += line.amount;
    }
    map
}
```

```rust
let csv = String::from("2026-11-30,現金,1000\n2026-11-30,現金,-300");
let result = {
    let lines: Vec<LineRef<'_>> = csv.lines().filter_map(parse_line).collect();
    totals(&lines)
};                                          // lines は drop される
println!("{:?}", result.get("現金"));       // Some(700): キーは csv から借りている
```

- `filter_map` は解析に失敗した行を黙って捨てる。実際のアプリでは `Result` を使い、エラーを報告する（S4）
- `totals` の `lines` には、スライスの借用と、要素の中の借用（`'a`）の **2 つのライフタイム**がある。戻り値で必要なのは `'a` だけなので、`lines` が drop されても `result` を使える
- 戻り値を `HashMap<&str, i64>` と省略すると、候補が 2 つあるため E0106 になる
- 関数内で読み込んだ CSV の `String` を借りる `Vec<LineRef<'_>>` は、その関数から返せない。`into_line` で `Vec<Line>` に変換するか、呼び出し側が CSV の `String` を所有する

---

## 12. 理解度チェック

答えを見ずに、自分の言葉で説明できるか確かめる（マトリクスの S3 を埋める前に）。

- [ ] 値が有効な期間と、参照のライフタイムの違い。注釈で変えられるものはあるか
- [ ] `after_prefix` の `prefix` にも `'a` を付けると、呼び出し側で何が起きるか
- [ ] `fn make<'a>() -> &'a str` からローカルの `String` への参照を返せない理由
- [ ] `Parser` の `next_word` が `Option<&str>` を返す場合と `Option<&'a str>` を返す場合の違い
- [ ] `Excerpt` ではなく `Excerpt<'_>` と書く利点
- [ ] 構造体のライフタイム引数を 2 つに分けるべき場面
- [ ] `&'a mut self` のメソッドを 2 回呼べなくなる理由
- [ ] 自己参照構造体の代わりに使える設計を 2 つ
- [ ] `'a: 'b` と `T: 'a` をそれぞれ言葉で説明する
- [ ] `&mut T` が `T` について共変だと、どんなダングリング参照ができるか
- [ ] `Box<dyn Trait>` に借用を含む値を入れて返すとき、`+ '_` が必要になる理由
- [ ] 2024 edition の `impl Trait` は何を捕捉するか。`use<>` はいつ使うか
- [ ] `<'a, F: Fn(&'a str) -> &'a str>` と `F: for<'a> Fn(&'a str) -> &'a str` では、誰が `'a` を選ぶか
- [ ] `move` を付けても、`&str` を `thread::spawn` に渡せないことがある理由
- [ ] `thread::scope` ならローカル変数を借用できる理由
- [ ] フィールドへの直接アクセスなら通るのに、メソッドを通すとエラーになることがある理由
- [ ] `totals` の戻り値が、`lines` の drop 後も使える理由
