# パターンマッチ（S6 深掘り）

> `rust-syntax-overview.md` の S6 を詳しく掘り下げたリファレンス。
> サンプルコードは `exercises/patterns/src/main.rs` に関数単位でまとめてあり、`cargo run -p patterns` でそのまま動く（テストは `cargo test -p patterns`）。
> エラーになる例はコメントアウトしてあるので、外してエラーメッセージを実際に読むこと。
> マトリクス（`rust-3layer-matrix.md`）の S6 には**このファイルを写さず**、自分の言葉で書くこと。

---

## 目次

0. [前提: パターンは「形で分岐し、同時に分解する」](#0-前提-パターンは形で分岐し同時に分解する)
1. [`match` の基本](#1-match-の基本)
2. [パターンの種類](#2-パターンの種類)
3. [分解（destructuring）](#3-分解destructuring)
4. [パターンと所有権](#4-パターンと所有権)
5. [パターンが書ける場所](#5-パターンが書ける場所)
6. [網羅性と反駁可能性](#6-網羅性と反駁可能性)
7. [enum で状態を表す](#7-enum-で状態を表す)
8. [よくあるコンパイルエラーと直し方](#8-よくあるコンパイルエラーと直し方)
9. [設計の指針](#9-設計の指針)
10. [理解度チェック](#10-理解度チェック)

---

## 0. 前提: パターンは「形で分岐し、同時に分解する」

パターンは「値の**形**」を書いたもの。`match` は値をパターンと上から順に照らし合わせ、最初に合ったアームを実行する。合ったときには、パターン中の変数に値の一部が**束縛**される。つまり「どの形か調べる（分岐）」と「中身を取り出す（分解）」が 1 回で済む。

| 観点 | Rust の `match` | TS の discriminated union + `switch` | JS（素） |
|---|---|---|---|
| 何で分岐するか | 値の形そのもの（enum のバリアント、範囲、スライスの長さ、ネスト…） | タグ用のプロパティ（`kind: "circle"`）の値 | `===` で比較できる値だけ |
| 分解 | 分岐と同時にできる（`Shape::Rect { w, h } =>`） | 分岐後に別途 `const { w, h } = s` | 同左 |
| 網羅性 | **コンパイラが必ず検査**（漏れはエラー） | `never` を使ったトリックで検査できる（任意） | 検査しない |
| 式か文か | 式（値を返す） | 文 | 文 |
| fall-through | 無い（`break` 不要） | ある（`break` を書き忘れると次へ落ちる） | 同左 |
| 条件の追加 | マッチガード `if` | `case` 内で `if` | 同左 |

```rust
enum Shape {
    Circle { r: f64 },
    Rect { w: f64, h: f64 },
    Triangle(f64, f64, f64),
}

fn area(s: &Shape) -> f64 {
    match s {
        Shape::Circle { r } => PI * r * r,
        Shape::Rect { w, h } => w * h,
        Shape::Triangle(a, b, c) => { /* ヘロンの公式 */ }
    }
}
```

同じことを TS で書くと、タグ（`kind`）を自分で用意し、網羅性は `never` で手動で担保する:

```ts
type Shape =
  | { kind: "circle"; r: number }
  | { kind: "rect"; w: number; h: number };

function area(s: Shape): number {
  switch (s.kind) {
    case "circle": return Math.PI * s.r ** 2;
    case "rect":   return s.w * s.h;
    default: {
      const _exhaustive: never = s;   // ケースを書き忘れるとここで型エラー
      return _exhaustive;
    }
  }
}
```

Rust では enum のバリアント自体がタグなので、この手間がすべて言語に組み込まれている。S4 の `Option` / `Result` も S5 で扱った多くの型も enum であり、**それを使う側の道具がパターン**という関係になっている。

---

## 1. `match` の基本

```rust
fn coin_value(c: Coin) -> u32 {
    match c {
        Coin::Penny => 1,
        Coin::Nickel => 5,
        Coin::Dime => 10,
        Coin::Quarter => 25,
    }   // どれか 1 つでも消すと error[E0004]: non-exhaustive patterns
}
```

押さえるべき性質は 4 つ:

| 性質 | 内容 |
|---|---|
| 式である | `match` 全体が値になる。`let x = match ... { ... };` と書ける（L2） |
| アームの型が揃う | 全アームが同じ型を返す必要がある。違うと E0308（`match` arms have incompatible types） |
| 上から順に試す | 最初に合ったアーム**だけ**が実行される。fall-through は無い |
| 網羅的である | すべての可能な値をどこかのアームが受け止めないとコンパイルエラー（6 章） |

```rust
let n = 7;
let parity = match n % 2 {
    0 => "偶数",
    _ => "奇数",
};

// 上から順: 7 は 1 つ目のアームで捕まり、2 つ目には来ない
let label = match n {
    x if x > 5 => "5 より大きい",
    7 => "七",
    _ => "その他",
};

// アームにはブロックも書ける。最後の式がアームの値
let msg = match coins.len() {
    0 => String::from("空"),
    len => {
        let avg = total as f64 / len as f64;
        format!("{len} 枚、平均 {avg:.2} セント")
    }
};
```

- アームの区切りは `,`。ブロック `{ ... }` で終わるアームは `,` を省略できる
- 何もしないアームは `=> {}`（値は `()`）。このとき他のアームも `()` を返す必要がある
- `return` / `continue` / `panic!` のアームは型 `!`（never）を持ち、どの型とも揃う。`let n = match s.parse() { Ok(n) => n, Err(_) => return None };` が書けるのはこのため

---

## 2. パターンの種類

| 種類 | 例 | 意味 |
|---|---|---|
| リテラル | `0`, `'a'`, `"add"`, `true` | その値と等しい |
| 範囲 | `1..=9`, `0..10`, `10..`, `'a'..='z'` | 範囲内（`..=` は両端含む、`..` は終端を含まない、`X..` は上限なし） |
| OR | `2 \| 3 \| 5` | どれかに合う（連続する値なら範囲で書く。clippy も `1..=3` を勧める） |
| ワイルドカード | `_` | 何にでも合う。束縛しない |
| 残り | `..` | struct / タプル / スライスの「残り全部」 |
| 変数 | `x`, `mut x` | 何にでも合い、値を `x` に束縛する |
| `@` 束縛 | `n @ 1..=9` | パターンで判定しつつ、値全体にも名前を付ける |
| ガード | `Some(x) if x > 0` | パターンに合った上で、さらに条件を満たす |
| 構造 | `Point { x, y }`, `(a, b)`, `Some(v)`, `[a, .., z]` | 3 章 |
| 参照 | `&x`, `&(a, b)` | 参照を剥がして中身に合わせる（4 章） |

```rust
fn classify(n: i32) -> &'static str {
    match n {
        i32::MIN..=-1 => "負",
        0 => "ゼロ",
        2 | 3 | 5 | 7 => "一桁の素数",
        1..10 => "一桁",            // 素数は 1 つ上のアームで捕まる
        10.. => "二桁以上",
    }   // i32 の全範囲を覆っているので `_` は不要
}

fn age_group(age: u32) -> String {
    match age {
        n @ 0..=12 => format!("子ども（{n} 歳）"),
        n @ 13..=19 => format!("10 代（{n} 歳）"),
        n => format!("大人（{n} 歳）"),
    }
}
```

### 変数パターンの落とし穴

パターンに書いた**小文字の識別子は「比較対象」ではなく「新しい変数」**になる。

```rust
let expected = 3;
match 5 {
    expected => println!("3 と一致?"),   // 5 が expected という新しい変数に束縛され、必ずここに来る
    _ => println!("それ以外"),           // warning: unreachable pattern
}
```

定数と比較したいなら、`const EXPECTED: i32 = 3;` のように**定数**にする（`const` はパターン中で比較として扱われる）か、ガード `x if x == expected` を使う。後ろのアームに `unreachable pattern` 警告が出たら、この取り違えを疑う。

### マッチガード

```rust
let pair = Some((3, 9));
match pair {
    Some((a, b)) if b == a * a => "b は a の 2 乗",
    Some((a, b)) if a + b > 10 => "合計が 10 超",
    Some(_) => "それ以外の組",
    None => "なし",
}
```

- ガードは**網羅性の判定に使われない**。`Some(x) if x > 0` と `Some(x) if x <= 0` を書いても、コンパイラは「`Some(_)` が漏れている」と判断する（数学的に網羅していても）。最後は `Some(_)` か `_` で受ける
- OR パターンにガードを付けると、ガードは**全体**にかかる: `2 | 4 | 8 if flag` は `(2 | 4 | 8) if flag`

---

## 3. 分解（destructuring）

### struct

```rust
fn where_is(p: &Point) -> String {
    match p {
        Point { x: 0, y: 0 } => "原点".to_string(),
        Point { x: 0, y } => format!("y 軸上（y={y}）"),   // y: y の省略形
        Point { x, y: 0 } => format!("x 軸上（x={x}）"),
        Point { x, y } if x == y => format!("対角線上（{x}, {y}）"),
        Point { .. } => "その他".to_string(),               // 残りのフィールドを無視
    }
}
```

- `Point { x: px, .. }` のように**別名で束縛**もできる
- `..` を書かずにフィールドを書き漏らすと E0027（pattern does not mention field）

### enum とネスト

```rust
match m {
    Msg::Quit => ...,
    Msg::Move { x: 0, y: 0 } => ...,
    Msg::Move { x, .. } if *x < 0 => ...,
    Msg::Write(s) if s.is_empty() => ...,
    Msg::Paint(Color::Rgb(255, _, _)) => "赤が最大",   // enum の中の enum の中のリテラル
    Msg::Paint(Color::Rgb(r, g, b)) => format!("#{r:02x}{g:02x}{b:02x}"),
    ...
}
```

ネストはいくらでも深くできる。JS で `if (m.type === "paint" && m.color.type === "rgb" && m.color.r === 255)` と書く条件が、1 つのパターンで表現できる。

### タプルで複数の値を同時に分岐

```rust
fn greeting(weekend: bool, hour: u32) -> &'static str {
    match (weekend, hour) {
        (true, _) => "よい休日を",
        (false, 0..=11) => "おはよう",
        (false, 12..=17) => "こんにちは",
        (false, _) => "こんばんは",
    }
}
```

`if` を入れ子にする代わりに「組み合わせの表」として書ける。7 章の状態機械はこの応用。

### スライスパターン

スライス（`&[T]`）や配列は**長さと要素**で分岐できる。

```rust
fn summarize(xs: &[i32]) -> String {
    match xs {
        [] => "空".to_string(),
        [x] => format!("1 要素: {x}"),
        [a, b] => format!("2 要素: {a} と {b}"),
        [first, .., last] => format!("先頭 {first}, 末尾 {last}"),
    }
}

fn sum_rec(xs: &[i32]) -> i32 {
    match xs {
        [] => 0,
        [head, tail @ ..] => head + sum_rec(tail),   // tail: &[i32]
    }
}
```

文字列の並びに対して使うと、コマンドライン引数の解析が「形の表」になる:

```rust
fn parse_command(args: &[&str]) -> Result<Command, String> {
    match args {
        ["add", name] => Ok(Command::Add(name.to_string())),
        ["add", ..] => Err("使い方: add <名前>".to_string()),
        ["done", id] => id.parse().map(Command::Done).map_err(|e| format!("{e}")),
        ["list"] | [] => Ok(Command::List),
        [cmd, ..] => Err(format!("不明なコマンド: {cmd}")),
    }
}
```

- `Vec<T>` はそのままではマッチできないので `v.as_slice()` か `&v[..]` にする
- `Vec<String>` の要素は `String` なので `"add"`（`&str`）とは比較できない（E0308）。`v.iter().map(String::as_str).collect::<Vec<&str>>()` で `&str` の並びにしてからマッチする
- 文字列の中身（文字単位）はスライスパターンでは分解できない。`s.as_bytes()` でバイト列にするか、`split_once` / `strip_prefix` などを使う

---

## 4. パターンと所有権

パターンで変数を束縛するとき、値は **move / コピー / 借用** のどれかで変数に入る。ここが S1〜S3（所有権）とパターンの接点。

### デフォルト束縛モード（match ergonomics）

**参照に対して**非参照パターン（`Some(x)` など）でマッチすると、コンパイラは自動で参照を剥がし、束縛を**参照**にする。

```rust
let opt: Option<String> = Some("hello".to_string());

match &opt {                 // &Option<String> に対して
    Some(s) => s.len(),      // s: &String（move されない）
    None => 0,
}
println!("{opt:?}");          // まだ使える

let mut counter = Some(0);
if let Some(n) = &mut counter {   // &mut に対してなら
    *n += 10;                     // n: &mut i32
}
```

| マッチ対象 | 束縛の型 | 元の値 |
|---|---|---|
| `opt`（値） | `String`（move） | 使えなくなる（E0382: borrow of partially moved value） |
| `&opt` | `&String` | そのまま使える |
| `&mut opt` | `&mut String` | 中身を書き換えられる |

迷ったら「**読むだけなら `&` を付けて match する**」が基本。

### `ref` / `ref mut`

デフォルト束縛モードが入る前（2018 edition より前）の書き方。値そのものに match しつつ、束縛だけ参照にする。

```rust
match opt {
    Some(ref s) => println!("{s}"),   // s: &String。opt は move されない
    None => {}
}
```

今は `match &opt { Some(s) => ... }` と書くのが普通。**2024 edition では、デフォルト束縛モードが参照になっている場所に `ref` / `mut` / `&` を重ねて書くとエラー**になった（`match &opt { Some(ref s) => ... }` は不可）。古い記事のコードが通らないときはこれを疑う。

### 借用から move はできない（E0507）

```rust
fn take(o: &Option<String>) -> String {
    match *o {
        Some(s) => s,   // error[E0507]: cannot move out of `o` ... which is behind a shared reference
        None => String::new(),
    }
}
```

借りているだけのものから中身を持ち去ることはできない。直し方:

- 参照のまま使う: `match o { Some(s) => s.clone(), ... }`（`s: &String`）
- 所有権ごと受け取る: 引数を `o: Option<String>` にする
- `&mut` なら `o.take()` で中身を取り出して `None` を残す
- `Option` は変換メソッドで形を変えてから match すると楽: `as_ref()`（`Option<&String>`）、`as_deref()`（`Option<&str>`）

```rust
match opt.as_deref() {
    Some("hello") => ...,   // &str なので文字列リテラルと比較できる
    Some(other) => ...,
    None => {}
}
```

### 部分 move

```rust
let p = Person { name: "Alice".to_string(), age: 30 };
let Person { name, age } = p;   // name は move、age（u32: Copy）はコピー
// println!("{p:?}");           // error[E0382]: borrow of partially moved value: `p`
println!("{}", p.age);          // move されていないフィールドは使える
```

### `&` パターン

`&x` は「参照に合わせて、中身を `x` に取り出す」。`Copy` な値の参照を受け取るクロージャ引数や `for` でよく使う。

```rust
let doubled: Vec<i32> = nums.iter().map(|&n| n * 2).collect();   // n: i32
for &(a, b) in &[(1, 2), (3, 4)] { ... }                          // a, b: i32
```

中身が `Copy` でない（`String` など）と、`&` パターンで取り出すのは move になるので E0507。

---

## 5. パターンが書ける場所

`match` 以外にもパターンは至る所にある。違いは「**合わないことがあり得るパターン（反駁可能）を書けるか**」。

| 場所 | 例 | 反駁可能なパターン |
|---|---|---|
| `match` のアーム | `Some(x) => ...` | 書ける（全体として網羅的であればよい） |
| `if let` | `if let Some(x) = opt { ... } else { ... }` | 書ける |
| `while let` | `while let Some(top) = stack.pop() { ... }` | 書ける |
| `let ... else` | `let Some(x) = opt else { return None; };` | 書ける（else は必ず脱出する） |
| `let` | `let (a, b) = pair;` | **書けない**（E0005） |
| 関数・クロージャの引数 | `fn f(&(x, y): &(i32, i32))`, `\|&n\| n * 2` | 書けない |
| `for` | `for (i, c) in s.chars().enumerate()` | 書けない |
| `matches!` マクロ | `matches!(c, 'a'..='z' \| '0'..='9')` | 書ける（`bool` を返す） |

```rust
// let-else: 「合わなければ早期リターン」。ガード節をネストせずに書ける
fn parse_kv(s: &str) -> Option<(&str, i32)> {
    let (key, value) = s.split_once('=')?;              // Option → Option は ? で足りる
    let Ok(n) = value.trim().parse::<i32>() else {     // Result の中身を捨てて None を返す
        return None;
    };
    Some((key.trim(), n))
}

// let chains（2024 edition）: if let と条件を && でつなげる
fn first_positive(words: &[&str]) -> Option<i32> {
    if let Some(first) = words.first()
        && let Ok(n) = first.parse::<i32>()
        && n > 0
    {
        Some(n)
    } else {
        None
    }
}

// matches!: 合うかどうかだけ知りたい（ガードも書ける）
let alnum = cs.iter().filter(|c| matches!(c, 'a'..='z' | 'A'..='Z' | '0'..='9')).count();
let big_move = matches!(msg, Msg::Move { x, .. } if x > 10);
```

### どれを使うか

| 状況 | 選ぶもの |
|---|---|
| 複数の形をそれぞれ処理する | `match` |
| 1 つの形のときだけ処理し、他は無視（か else で一括） | `if let` |
| 合わなければ関数を抜け、合ったら値を後続で使う | `let ... else` |
| `if let` の中にさらに `if` / `if let` がネストする | let chains |
| `Option` / `Result` の単純な変換 | パターンより `map` / `ok_or` / `?` など（S4 のコンビネータ） |
| 合うかどうかの `bool` だけ欲しい | `matches!` |

`let-else` と `?` の違い: `?` はエラーをそのまま（`From` 変換して）返す。`let-else` はエラーの中身を捨てて**任意の値を返す・`continue` する**ときに使う。

---

## 6. 網羅性と反駁可能性

### 網羅性検査

`match` は対象の型が取り得るすべての値をカバーしなければならない。コンパイラは enum のバリアントだけでなく、**整数の範囲・`bool`・タプルの組み合わせ・スライスの長さ**も検査する。

```rust
fn byte_kind(b: u8) -> &'static str {
    match b {
        0..=31 | 127 => "制御文字",
        32..=126 => "印字可能 ASCII",
        128..=u8::MAX => "非 ASCII",
    }   // 0〜255 を全部覆っているので `_` は不要
}
```

漏れがあると E0004 になり、**漏れている具体的な値**を教えてくれる:

```
error[E0004]: non-exhaustive patterns: `Coin::Quarter` not covered
error[E0004]: non-exhaustive patterns: `i32::MIN..=-1_i32` not covered
error[E0004]: non-exhaustive patterns: `&[_, _, _, ..]` not covered
```

### `_` の使いすぎに注意

```rust
match account.category() {
    Category::Asset | Category::Expense => Side::Debit,
    _ => Side::Credit,   // ← 新しい区分を足したとき、ここに黙って吸い込まれる
}
```

enum に自分で定義したバリアントを列挙するときは、**可能な限り `_` を使わず全部書く**。そうすれば、バリアントを追加したときに対応漏れの `match` がすべてコンパイルエラーになり、修正箇所の一覧が手に入る。これが Rust でリファクタリングが怖くない理由の 1 つ。

`_` が適切なのは:

- 整数・文字列など、値の種類が事実上無限のもの
- 「それ以外は全部同じ扱い」が仕様として正しいもの
- 外部 crate の `#[non_exhaustive]` な enum（下記）

### `#[non_exhaustive]`

ライブラリ側が「将来バリアントを増やすかもしれない」と宣言した enum。**他の crate から** match するときは `_` が必須になる（自 crate 内では不要）。標準ライブラリの `std::io::ErrorKind` が代表例。

```rust
match k {
    ErrorKind::NotFound => "見つからない",
    ErrorKind::PermissionDenied => "権限なし",
    _ => "その他の I/O エラー",   // 消すと E0004
}
```

### 到達不能なアーム

前のアームが完全に覆っているアームは `unreachable pattern` 警告になる。たいていはアームの順序ミスか、3 章の「変数パターンの落とし穴」。

```rust
match n {
    _ => "何でも",
    0 => "ゼロ",     // warning: unreachable pattern
}
```

### 反駁可能 / 反駁不可能（refutable / irrefutable）

| 種類 | 意味 | 例 |
|---|---|---|
| 反駁不可能 | 必ず合う | `x`, `(a, b)`, `Point { x, y }`, `_` |
| 反駁可能 | 合わないことがある | `Some(x)`, `0`, `1..=9`, `[a, b]`（スライスに対して） |

`let` / 関数引数 / `for` には反駁不可能なパターンしか書けない。`let Some(x) = opt;` は E0005（refutable pattern in local binding）で、コンパイラは `let ... else` か `if let` を提案してくる。逆に `if let x = 5` のような必ず合うパターンは警告（`irrefutable_let_patterns`）になる。

---

## 7. enum で状態を表す

パターンマッチが真価を発揮するのは、**状態ごとに持つデータが違う**ものを enum で表したとき。

```rust
#[derive(Debug, Clone, PartialEq)]
enum Order {
    Draft { items: Vec<String> },
    Placed { items: Vec<String>, id: u32 },
    Shipped { id: u32, tracking: String },
    Cancelled { reason: String },
}
```

JS / TS でよくある書き方と比べる:

```ts
// フラグとオプショナルなフィールドの組み合わせ
type Order = {
  status: "draft" | "placed" | "shipped" | "cancelled";
  items: string[];
  id?: number;          // placed 以降でしか意味がない
  tracking?: string;    // shipped でしか意味がない
  reason?: string;      // cancelled でしか意味がない
};
```

TS 版では「`status: "shipped"` なのに `tracking` が無い」「`draft` なのに `reason` がある」といった**意味のない組み合わせ**が型上は作れてしまう。Rust の enum 版ではそもそも作れない。これが「**不正な状態を表現できなくする（make illegal states unrepresentable）**」という設計の考え方。

### 状態遷移を `match (state, event)` で書く

```rust
fn step(state: Order, ev: Event) -> Result<Order, String> {
    match (state, ev) {
        (Order::Draft { mut items }, Event::AddItem(item)) => {
            items.push(item);
            Ok(Order::Draft { items })
        }
        (Order::Draft { items }, Event::Place(_)) if items.is_empty() => {
            Err("空の注文は確定できない".to_string())
        }
        (Order::Draft { items }, Event::Place(id)) => Ok(Order::Placed { items, id }),
        (Order::Placed { id, .. }, Event::Ship(tracking)) => Ok(Order::Shipped { id, tracking }),
        (Order::Draft { .. } | Order::Placed { .. }, Event::Cancel(reason)) => {
            Ok(Order::Cancelled { reason })
        }
        (s, e) => Err(format!("{s:?} に {e:?} は適用できない")),
    }
}
```

- 「どの状態で、どのイベントが来たら、どうなるか」が**表として縦に並ぶ**ので、仕様と突き合わせやすい
- `state` を値で受け取り、中身（`items`）を新しい状態へ **move** している。clone は不要
- 遷移先の状態に必要なデータ（`Shipped` の `tracking`）は、イベントから受け取らないとコンストラクトできない。型が「遷移にはこの情報が必要」を強制している
- ここでは最後に `(s, e)` で「それ以外は不正」をまとめている。全組み合わせを明示したい場合は `_` 系のアームを消せば、コンパイラが漏れている組を列挙してくれる

---

## 8. よくあるコンパイルエラーと直し方

エラー番号の詳細は `rustc --explain E0004` で読める。

| エラー | メッセージ（要約） | 原因 | 典型的な直し方 |
|---|---|---|---|
| E0004 | non-exhaustive patterns: `X` not covered | `match` に漏れがある | 漏れたアームを足す。値が無限にある型なら `_` を足す。ガードで分けた場合は最後に `Some(_)` などで受ける |
| E0005 | refutable pattern in local binding | `let Some(x) = opt;` のように合わないことがあるパターンを `let` に書いた | `let ... else { return ... };` か `if let` にする |
| E0308 | `match` arms have incompatible types | アームごとに返す型が違う | 型を揃える（`.to_string()` / `Some(...)` で包むなど）。`;` を付けて `()` になっていないかも確認 |
| E0308 | mismatched types: expected `String`, found `&str` | `Vec<String>` のスライスに `"add"` パターンを書いた | `&str` の並びに変換してから match／`as_deref()` |
| E0023 | this pattern has 2 fields, but the corresponding tuple variant has 3 fields | タプルバリアントのフィールド数が違う | 数を合わせるか `..` を使う: `Triangle(a, ..)` |
| E0026 | variant `Move` does not have a field named `z` | 存在しないフィールド名 | 名前を直す |
| E0027 | pattern does not mention field `y` | struct パターンでフィールドを書き漏らした | フィールドを書くか `..` を足す |
| E0408 | variable `x` is not bound in all patterns | OR パターンの片方にしか変数が無い | `A(x) \| B(x)` のように両側で同じ名前・同じ型で束縛する |
| E0416 | identifier `x` is bound more than once in the same pattern | `(x, x)` と同じ名前を 2 回使った | 別名にしてガードで比較: `(a, b) if a == b` |
| E0507 | cannot move out of `o` as enum variant `Some` which is behind a shared reference | 借用中の値から中身を move しようとした | 参照に対して match して束縛を参照にする／`clone()`／`take()`／所有権ごと受け取る |
| E0382 | borrow of (partially) moved value | 値で match して move した後に元の変数を使った | `&x` に対して match する |
| （2024 edition、番号なし） | cannot explicitly borrow within an implicitly-borrowing pattern | `match &x { Some(ref s) => ... }` | `ref` / `&` を消す（もう参照になっている） |
| 警告 | unreachable pattern | 前のアームが全部受け止めている | アームの順序を見直す。比較のつもりで変数名を書いていないか確認 |

読み方のコツ: E0004 のメッセージには**漏れている値の具体例**（`Coin::Quarter`、`i32::MIN..=-1_i32`、`&[_, _, _, ..]`）が出る。そのままアームとしてコピーすれば大抵は直る。ただし `_` で一括処理するかどうかは 6 章の基準で判断する。

---

## 9. 設計の指針

- **分岐の主役は `match`、1 パターンだけなら `if let` / `let-else`**: `if let` が 3 つ並んだら `match` にまとめる
- **自分の enum には `_` を使わず全バリアントを書く**: 追加時の対応漏れをコンパイラに見つけさせる
- **フラグ + オプショナルなフィールドより、データ付きの enum**: 不正な組み合わせを型で排除する（7 章）
- **複数の条件はタプルにまとめて表にする**: `if` の入れ子より読みやすく、網羅性も検査される
- **読むだけなら参照に対して match**: `match &x`。所有権を移したいときだけ値で match する
- **`Option` / `Result` の単純な変換はコンビネータ、構造が複雑ならパターン**: `opt.map(|x| x + 1)` を `match` で書く必要はない

ステージ2（仕訳・試算表アプリ）でのスケッチ。勘定科目区分から「増加側」を決め、CSV の 1 行をパターンで検証しながら解析する:

```rust
enum Category { Asset, Liability, Equity, Revenue, Expense }

/// 残高が増えるのは借方か貸方か
fn normal_side(c: Category) -> Side {
    match c {
        Category::Asset | Category::Expense => Side::Debit,
        Category::Liability | Category::Equity | Category::Revenue => Side::Credit,
    }   // `_` を使わない: 区分を増やすとここがエラーになる
}

/// その記入で残高が増えるか減るか
fn effect(account: Account, side: Side) -> i64 {
    match (normal_side(account.category()), side) {
        (Side::Debit, Side::Debit) | (Side::Credit, Side::Credit) => 1,
        (Side::Debit, Side::Credit) | (Side::Credit, Side::Debit) => -1,
    }
}

/// "日付,勘定科目,借方|貸方,金額" の 1 行を解析する
fn parse_line(s: &str) -> Result<Line, ParseError> {
    let fields: Vec<&str> = s.split(',').map(str::trim).collect();

    // スライスパターン + let-else: 列数が 4 でなければエラー
    let [date, account_str, side_str, amount_str] = fields[..] else {
        return Err(ParseError::FieldCount(fields.len()));
    };

    let Some(account) = Account::parse(account_str) else {
        return Err(ParseError::UnknownAccount(account_str.to_string()));
    };

    let side = match side_str {
        "借方" | "Dr" => Side::Debit,
        "貸方" | "Cr" => Side::Credit,
        other => return Err(ParseError::UnknownSide(other.to_string())),
    };

    // ネスト + @ + 範囲:「数値として読めて、かつ正」を 1 つの match で
    let amount = match amount_str.parse::<i64>() {
        Ok(n @ 1..) => n,
        Ok(n) => return Err(ParseError::NonPositive(n)),
        Err(_) => return Err(ParseError::BadAmount(amount_str.to_string())),
    };

    Ok(Line { date: date.to_string(), account, side, amount })
}
```

ここでは、検証の各段階がそれぞれ 1 つのパターンになっている。「列数」はスライスパターン、「科目名」は `let-else`、「借方/貸方の表記ゆれ」は OR パターン、「金額が正の整数」は `Ok(n @ 1..)`。エラーの種類も enum（`ParseError`）なので、呼び出し側は `match` でエラーごとにメッセージを変えられる。動く全体は `exercises/patterns/src/main.rs` の `d9_journal`。

仕訳そのものの状態（下書き → 確定 → 取消）を扱うようになったら、7 章の `Order` と同じ形で enum にする。

---

## 10. 理解度チェック

答えを見ずに、自分の言葉で説明できるか確かめる（マトリクスの S6 を埋める前に）。

- [ ] JS の `switch` と Rust の `match` の違いを 3 つ（網羅性・式・fall-through など）
- [ ] TS の discriminated union と Rust の enum + `match` で、網羅性の担保のしかたはどう違うか
- [ ] `match` のアームの型が揃わないとき、どんなエラーになり、どう直すか
- [ ] `return` を含むアームが他のアームと型が揃う理由
- [ ] `match x { expected => ... }` が「`expected` と等しいか」の比較にならない理由と、比較したいときの書き方
- [ ] ガードを使って `Some(x) if x > 0` と `Some(x) if x <= 0` を書いても E0004 になる理由
- [ ] `n @ 1..=9` は何をしているか。`@` が無いと何が困るか
- [ ] スライスパターン `[first, .., last]` と `[head, tail @ ..]` の違い
- [ ] `Vec<String>` をスライスパターンで `"add"` と比較したいとき、なぜそのままでは書けないか
- [ ] `match opt` と `match &opt` で、束縛の型と `opt` のその後がどう変わるか
- [ ] `fn f(o: &Option<String>) -> String` で `match *o { Some(s) => s, ... }` が E0507 になる理由と、直し方を 2 つ
- [ ] 部分 move の後、構造体のどのフィールドなら使えるか
- [ ] `let` に `Some(x)` を書けない理由。代わりに何を使うか
- [ ] `if let` / `let-else` / let chains / `matches!` をそれぞれどんな場面で選ぶか
- [ ] 自分で定義した enum の `match` で `_` を避けるべき理由。逆に `_` が適切な場面
- [ ] `#[non_exhaustive]` が付いた enum を他の crate から match すると何が要求されるか、なぜか
- [ ] 「不正な状態を表現できなくする」とは何か。TS のフラグ + オプショナルフィールドの設計と比べて説明する
- [ ] 試算表アプリで勘定科目区分を `match` で扱うと、区分を追加したときに何が起きるか
