//! `notes/rust-pattern-matching.md` のサンプルを実際に動かすための crate。
//!
//! 実行: `cargo run -p patterns`
//! テスト: `cargo test -p patterns`
//!
//! `// error[...]` と書いてある行はコンパイルエラーになる例。
//! コメントを外して `cargo build -p patterns` すると、そのエラー番号が出ることを確かめられる。

use std::f64::consts::PI;
use std::io::ErrorKind;

fn main() {
    println!("== 1. match の基本 ==");
    p1_basic();

    println!("\n== 2. パターンの種類 ==");
    p2_kinds();

    println!("\n== 3. 分解 ==");
    p3_destructure();
    p3_slice();

    println!("\n== 4. パターンと所有権 ==");
    p4_ownership();

    println!("\n== 5. パターンが書ける場所 ==");
    p5_places();

    println!("\n== 6. 網羅性と反駁可能性 ==");
    p6_exhaustive();

    println!("\n== 7. enum で状態を表す ==");
    p7_state_machine();

    println!("\n== 9. 設計の指針: 仕訳行の解析 ==");
    d9_journal();
}

// ---------------------------------------------------------------------------
// 1. match の基本
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Coin {
    Penny,
    Nickel,
    Dime,
    Quarter,
}

fn coin_value(c: Coin) -> u32 {
    match c {
        Coin::Penny => 1,
        Coin::Nickel => 5,
        Coin::Dime => 10,
        Coin::Quarter => 25,
    } // どれか 1 つでも消すと error[E0004]: non-exhaustive patterns
}

fn p1_basic() {
    let coins = [Coin::Penny, Coin::Nickel, Coin::Dime, Coin::Quarter];
    let total: u32 = coins.iter().map(|&c| coin_value(c)).sum();
    println!("合計 {total} セント");

    // match は式なので、そのまま値になる
    let n = 7;
    let parity = match n % 2 {
        0 => "偶数",
        _ => "奇数",
    };
    println!("{n} は{parity}");

    // 全アームの型は揃っている必要がある
    // let bad = match n { 0 => "zero", _ => 1 };   // error[E0308]: `match` arms have incompatible types

    // アームは上から順に試され、最初に合ったものだけが実行される
    let label = match n {
        x if x > 5 => "5 より大きい", // 7 はここで捕まる
        7 => "七",                    // ガード付きアームの後なので到達しうる（警告は出ない）
        _ => "その他",
    };
    println!("{n}: {label}");

    // ブロックを書けば複数の文も置ける。最後の式がアームの値
    let msg = match coins.len() {
        0 => String::from("空"),
        len => {
            let avg = total as f64 / len as f64;
            format!("{len} 枚、平均 {avg:.2} セント")
        }
    };
    println!("{msg}");
}

// ---------------------------------------------------------------------------
// 2. パターンの種類
// ---------------------------------------------------------------------------

fn classify(n: i32) -> &'static str {
    match n {
        i32::MIN..=-1 => "負",         // 範囲パターン（両端を含む）
        0 => "ゼロ",                   // リテラル
        2 | 3 | 5 | 7 => "一桁の素数", // OR パターン
        1..10 => "一桁",               // 範囲パターン（終端を含まない）。素数は上で捕まる
        10.. => "二桁以上",            // 上限なし
    } // i32 の全範囲を覆っているので `_` は不要
}

fn char_kind(c: char) -> &'static str {
    match c {
        'a'..='z' | 'A'..='Z' => "英字",
        '0'..='9' => "数字",
        'ぁ'..='ん' => "ひらがな",
        ' ' | '\t' | '\n' => "空白",
        _ => "その他",
    }
}

/// `@` で「範囲で判定しつつ、値にも名前を付ける」
fn age_group(age: u32) -> String {
    match age {
        n @ 0..=12 => format!("子ども（{n} 歳）"),
        n @ 13..=19 => format!("10 代（{n} 歳）"),
        n => format!("大人（{n} 歳）"),
    }
}

fn p2_kinds() {
    for n in [-5, 0, 7, 9, 42] {
        println!("{n:>3} → {}", classify(n));
    }
    for c in ['r', '7', 'あ', ' ', '★'] {
        println!("{c:?} → {}", char_kind(c));
    }
    for a in [8, 16, 40] {
        println!("{}", age_group(a));
    }

    // マッチガード: パターンでは書けない条件を `if` で足す
    let pair = Some((3, 9));
    let desc = match pair {
        Some((a, b)) if b == a * a => "b は a の 2 乗",
        Some((a, b)) if a + b > 10 => "合計が 10 超",
        Some(_) => "それ以外の組",
        None => "なし",
    };
    println!("{pair:?}: {desc}");

    // ガードは OR パターン全体にかかる（`2 | 4 | (8 if flag)` ではない）
    let flag = false;
    let r = match 4 {
        2 | 4 | 8 if flag => "2 / 4 / 8 かつ flag",
        _ => "それ以外",
    };
    println!("ガードと OR: {r}");
}

// ---------------------------------------------------------------------------
// 3. 分解（destructuring）
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
struct Point {
    x: i32,
    y: i32,
}

fn where_is(p: &Point) -> String {
    match p {
        Point { x: 0, y: 0 } => "原点".to_string(),
        Point { x: 0, y } => format!("y 軸上（y={y}）"),
        Point { x, y: 0 } => format!("x 軸上（x={x}）"),
        Point { x, y } if x == y => format!("対角線上（{x}, {y}）"),
        Point { .. } => "その他".to_string(),
    }
}

enum Shape {
    Circle { r: f64 },
    Rect { w: f64, h: f64 },
    Triangle(f64, f64, f64),
}

fn area(s: &Shape) -> f64 {
    match s {
        Shape::Circle { r } => PI * r * r,
        Shape::Rect { w, h } => w * h,
        Shape::Triangle(a, b, c) => {
            // ヘロンの公式
            let s = (a + b + c) / 2.0;
            (s * (s - a) * (s - b) * (s - c)).sqrt()
        }
    }
}

enum Color {
    Rgb(u8, u8, u8),
    Gray(u8),
}

enum Msg {
    Quit,
    Move { x: i32, y: i32 },
    Write(String),
    Paint(Color),
}

fn describe(m: &Msg) -> String {
    match m {
        Msg::Quit => "終了".to_string(),
        Msg::Move { x: 0, y: 0 } => "動かない".to_string(),
        Msg::Move { x, .. } if *x < 0 => format!("左へ {}", -x),
        Msg::Move { x, y } => format!("({x}, {y}) へ移動"),
        Msg::Write(s) if s.is_empty() => "空の書き込み".to_string(),
        Msg::Write(s) => format!("書き込み: {s}"),
        // ネストした enum もそのまま分解できる
        Msg::Paint(Color::Rgb(255, _, _)) => "赤が最大".to_string(),
        Msg::Paint(Color::Rgb(r, g, b)) => format!("#{r:02x}{g:02x}{b:02x}"),
        Msg::Paint(Color::Gray(v)) => format!("灰色 {v}"),
    }
}

/// タプルにまとめて、複数の値を同時に分岐する
fn greeting(weekend: bool, hour: u32) -> &'static str {
    match (weekend, hour) {
        (true, _) => "よい休日を",
        (false, 0..=11) => "おはよう",
        (false, 12..=17) => "こんにちは",
        (false, _) => "こんばんは",
    }
}

fn p3_destructure() {
    for p in [
        Point { x: 0, y: 0 },
        Point { x: 0, y: 4 },
        Point { x: 3, y: 0 },
        Point { x: 2, y: 2 },
        Point { x: 1, y: 5 },
    ] {
        println!("{p:?}: {}", where_is(&p));
    }

    let shapes = [
        Shape::Circle { r: 1.0 },
        Shape::Rect { w: 2.0, h: 3.0 },
        Shape::Triangle(3.0, 4.0, 5.0),
    ];
    for s in &shapes {
        println!("面積 {:.2}", area(s));
    }

    let msgs = [
        Msg::Quit,
        Msg::Move { x: 0, y: 0 },
        Msg::Move { x: -3, y: 1 },
        Msg::Move { x: 2, y: 5 },
        Msg::Write(String::new()),
        Msg::Write("hello".to_string()),
        Msg::Paint(Color::Rgb(255, 0, 0)),
        Msg::Paint(Color::Rgb(0, 128, 255)),
        Msg::Paint(Color::Gray(200)),
    ];
    for m in &msgs {
        println!("{}", describe(m));
    }

    println!("{} / {}", greeting(false, 9), greeting(true, 20));

    // let でも分解できる（反駁不可能なパターンに限る）
    let Point { x: px, y: py } = Point { x: 10, y: 20 };
    let (q, r) = (17 / 5, 17 % 5);
    println!("px={px}, py={py}, 17 = 5 * {q} + {r}");
}

fn summarize(xs: &[i32]) -> String {
    match xs {
        [] => "空".to_string(),
        [x] => format!("1 要素: {x}"),
        [a, b] => format!("2 要素: {a} と {b}"),
        [first, .., last] => format!("先頭 {first}, 末尾 {last}, 全 {} 要素", xs.len()),
    }
}

/// `rest @ ..` で残りをスライスとして受け取り、再帰する
fn sum_rec(xs: &[i32]) -> i32 {
    match xs {
        [] => 0,
        [head, tail @ ..] => head + sum_rec(tail),
    }
}

#[derive(Debug, PartialEq)]
enum Command {
    Add(String),
    Done(u32),
    List,
}

/// コマンドライン引数のような「文字列の並び」を形で解析する
fn parse_command(args: &[&str]) -> Result<Command, String> {
    match args {
        ["add", name] => Ok(Command::Add(name.to_string())),
        ["add", ..] => Err("使い方: add <名前>".to_string()),
        ["done", id] => id
            .parse()
            .map(Command::Done)
            .map_err(|e| format!("id が数値ではない: {e}")),
        ["list"] | [] => Ok(Command::List),
        [cmd, ..] => Err(format!("不明なコマンド: {cmd}")),
    }
}

fn p3_slice() {
    let cases: [&[i32]; 4] = [&[], &[7], &[1, 2], &[1, 2, 3, 4, 5]];
    for xs in cases {
        println!("{xs:?}: {}", summarize(xs));
    }
    println!("sum_rec([1..=5]) = {}", sum_rec(&[1, 2, 3, 4, 5]));

    for line in ["add 牛乳", "add", "done 3", "done x", "list", "", "rm 1"] {
        let args: Vec<&str> = line.split_whitespace().collect();
        println!("{line:?} → {:?}", parse_command(&args));
    }

    // Vec<String> は String の並びなので、そのままでは "add" と比較できない
    let owned: Vec<String> = vec!["done".to_string(), "1".to_string()];
    // match owned.as_slice() { ["done", id] => ..., _ => ... }   // error[E0308]: mismatched types（String と &str）
    let borrowed: Vec<&str> = owned.iter().map(String::as_str).collect();
    println!("{owned:?} → {:?}", parse_command(&borrowed));
}

// ---------------------------------------------------------------------------
// 4. パターンと所有権
// ---------------------------------------------------------------------------

#[derive(Debug)]
struct Person {
    name: String,
    age: u32,
}

fn name_len(o: &Option<String>) -> usize {
    // 参照に対して match すると、束縛は自動で参照になる（デフォルト束縛モード）
    match o {
        Some(s) => s.len(), // s: &String
        None => 0,
    }
}

// 借用している値から中身を取り出す（move する）ことはできない
// fn take(o: &Option<String>) -> String {
//     match *o {
//         Some(s) => s,          // error[E0507]: cannot move out of `o` as enum variant `Some` which is behind a shared reference
//         None => String::new(),
//     }
// }

fn p4_ownership() {
    let opt: Option<String> = Some("hello".to_string());

    // &opt に対して match → s は &String。opt は move されない
    match &opt {
        Some(s) => println!("{s} の長さ {}", s.len()),
        None => println!("なし"),
    }
    println!("まだ使える: {opt:?}, name_len = {}", name_len(&opt));

    // 値そのものに match しつつ、束縛だけ参照にする古い書き方: ref
    match opt {
        Some(ref s) => println!("ref で借用: {s}"),
        None => println!("なし"),
    }
    println!("ref なら opt はそのまま: {opt:?}");

    // 2024 edition では、デフォルト束縛モードが参照のところに ref / & を重ねて書けない
    // match &opt { Some(ref s) => {}, None => {} }   // error: cannot explicitly borrow within an implicitly-borrowing pattern

    // &mut に対して match → 束縛は &mut になり、中身を書き換えられる
    let mut counter = Some(0);
    if let Some(n) = &mut counter {
        *n += 10;
    }
    println!("counter = {counter:?}");

    // as_deref: Option<String> → Option<&str>。文字列リテラルと比較できる
    match opt.as_deref() {
        Some("hello") => println!("as_deref で \"hello\" と一致"),
        Some(other) => println!("別の文字列: {other}"),
        None => println!("なし"),
    }

    // 値で match すると中身が move される
    match opt {
        Some(s) => println!("move して受け取った: {s}"),
        None => println!("なし"),
    }
    // println!("{opt:?}");   // error[E0382]: borrow of partially moved value: `opt`（中身の String が move された）

    // 部分 move: String のフィールドだけが move され、Copy の u32 はコピー
    let p = Person {
        name: "Alice".to_string(),
        age: 30,
    };
    let Person { name, age } = p;
    println!("name={name}, age={age}");
    // println!("{p:?}");   // error[E0382]: borrow of partially moved value: `p`
    println!("p.age はまだ読める: {}", p.age); // move されていないフィールドは使える

    // & パターン: 参照を剥がして Copy 値を取り出す（クロージャ引数や for で多用）
    let nums = [1, 2, 3];
    let doubled: Vec<i32> = nums.iter().map(|&n| n * 2).collect();
    let mut acc = 0;
    for &(a, b) in &[(1, 2), (3, 4)] {
        acc += a * b;
    }
    println!("doubled={doubled:?}, acc={acc}");
}

// ---------------------------------------------------------------------------
// 5. パターンが書ける場所
// ---------------------------------------------------------------------------

/// 関数の引数もパターン
fn manhattan(&(x1, y1): &(i32, i32), &(x2, y2): &(i32, i32)) -> i32 {
    (x1 - x2).abs() + (y1 - y2).abs()
}

/// let-else: 合わなければ早期リターン（else 側は必ず抜ける: return / break / continue / panic）
fn parse_kv(s: &str) -> Option<(&str, i32)> {
    // Option → Option ならそのまま `?` で返せる（let-else で書くと clippy が `?` を勧める）
    let (key, value) = s.split_once('=')?;
    // Result → None のように「エラーを捨てて別の値を返す」ときが let-else の出番
    let Ok(n) = value.trim().parse::<i32>() else {
        return None;
    };
    Some((key.trim(), n))
}

/// let chains（2024 edition）: if let と条件を && でつなげる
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

fn p5_places() {
    // let
    let (a, b, c) = (1, "two", 3.0);
    println!("let: {a}, {b}, {c}");
    // let Some(x) = Some(5);   // error[E0005]: refutable pattern in local binding

    // 関数引数
    println!("manhattan = {}", manhattan(&(1, 2), &(4, 6)));

    // for
    for (i, ch) in "abc".chars().enumerate() {
        print!("{i}:{ch} ");
    }
    println!();

    // if let（else も書ける）
    let config: Option<u32> = None;
    if let Some(port) = config {
        println!("port = {port}");
    } else {
        println!("port 未設定 → 既定値を使う");
    }

    // while let: 合う間だけ繰り返す
    let mut stack = vec![1, 2, 3];
    while let Some(top) = stack.pop() {
        print!("pop {top} ");
    }
    println!();

    // let-else
    for s in ["width = 80", "height=abc", "noeq"] {
        println!("{s:?} → {:?}", parse_kv(s));
    }

    // let chains
    println!(
        "first_positive: {:?} {:?} {:?}",
        first_positive(&["42", "x"]),
        first_positive(&["-1"]),
        first_positive(&[])
    );

    // matches!: パターンに合うかどうかを bool で
    let cs = ['a', '1', 'Z', '-'];
    let alnum = cs
        .iter()
        .filter(|c| matches!(c, 'a'..='z' | 'A'..='Z' | '0'..='9'))
        .count();
    println!("英数字は {alnum} 個");
    let big_move = matches!(Msg::Move { x: 50, y: 0 }, Msg::Move { x, .. } if x > 10);
    println!("big_move = {big_move}");
}

// ---------------------------------------------------------------------------
// 6. 網羅性と反駁可能性
// ---------------------------------------------------------------------------

fn byte_kind(b: u8) -> &'static str {
    // u8 の 0..=255 をすべて覆っているので `_` は要らない
    match b {
        0..=31 | 127 => "制御文字",
        32..=126 => "印字可能 ASCII",
        128..=u8::MAX => "非 ASCII",
    }
}

fn both(a: bool, b: bool) -> &'static str {
    // (bool, bool) の 4 通りを全部書けば網羅的
    match (a, b) {
        (true, true) => "両方",
        (true, false) | (false, true) => "片方",
        (false, false) => "どちらも無し",
    }
}

/// 外部 crate の #[non_exhaustive] な enum には `_` が必須
fn io_kind_label(k: ErrorKind) -> &'static str {
    match k {
        ErrorKind::NotFound => "見つからない",
        ErrorKind::PermissionDenied => "権限なし",
        _ => "その他の I/O エラー", // 消すと error[E0004]（将来バリアントが増える可能性があるため）
    }
}

fn p6_exhaustive() {
    for b in [9u8, b'A', 200] {
        println!("{b:>3}: {}", byte_kind(b));
    }
    println!("{} / {}", both(true, false), both(false, false));
    println!(
        "{} / {}",
        io_kind_label(ErrorKind::NotFound),
        io_kind_label(ErrorKind::TimedOut)
    );

    // 到達不能なアームは警告になる
    // match 3 { _ => {}, 3 => {} }   // warning: unreachable pattern
}

// ---------------------------------------------------------------------------
// 7. enum で状態を表す
// ---------------------------------------------------------------------------

/// 状態ごとに「持っているデータ」が違う。
/// 例えば「発送済みなのに追跡番号が無い」という状態は作れない。
#[derive(Debug, Clone, PartialEq)]
enum Order {
    Draft { items: Vec<String> },
    Placed { items: Vec<String>, id: u32 },
    Shipped { id: u32, tracking: String },
    Cancelled { reason: String },
}

#[derive(Debug, Clone)]
enum Event {
    AddItem(String),
    Place(u32),
    Ship(String),
    Cancel(String),
}

/// (現在の状態, イベント) の組で遷移を書く。許されない組み合わせは最後の `_` に落ちる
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

fn p7_state_machine() {
    let events = [
        Event::Place(1),
        Event::AddItem("本".to_string()),
        Event::AddItem("ペン".to_string()),
        Event::Place(1001),
        Event::AddItem("ノート".to_string()),
        Event::Ship("JP-123".to_string()),
        Event::Cancel("気が変わった".to_string()),
    ];
    let mut state = Order::Draft { items: vec![] };
    for ev in events {
        match step(state.clone(), ev) {
            Ok(next) => {
                println!("→ {next:?}");
                state = next;
            }
            Err(e) => println!("× {e}"),
        }
    }
}

// ---------------------------------------------------------------------------
// 9. 設計の指針: 仕訳行の解析（ステージ2のスケッチ）
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Debit,  // 借方
    Credit, // 貸方
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Category {
    Asset,     // 資産
    Liability, // 負債
    Equity,    // 純資産
    Revenue,   // 収益
    Expense,   // 費用
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Account {
    Cash,
    Purchases,
    AccountsPayable,
    Sales,
    Capital,
}

impl Account {
    fn parse(s: &str) -> Option<Account> {
        match s {
            "現金" => Some(Account::Cash),
            "仕入" => Some(Account::Purchases),
            "買掛金" => Some(Account::AccountsPayable),
            "売上" => Some(Account::Sales),
            "資本金" => Some(Account::Capital),
            _ => None,
        }
    }

    fn category(self) -> Category {
        match self {
            Account::Cash => Category::Asset,
            Account::Purchases => Category::Expense,
            Account::AccountsPayable => Category::Liability,
            Account::Sales => Category::Revenue,
            Account::Capital => Category::Equity,
        }
    }
}

/// 残高が増えるのは借方か貸方か（勘定科目区分で決まる）
fn normal_side(c: Category) -> Side {
    match c {
        Category::Asset | Category::Expense => Side::Debit,
        Category::Liability | Category::Equity | Category::Revenue => Side::Credit,
    } // 区分を増やすと、ここがコンパイルエラーになって対応漏れに気づける
}

/// その記入で科目の残高がどう動くか（+1: 増加, -1: 減少）
fn effect(account: Account, side: Side) -> i64 {
    match (normal_side(account.category()), side) {
        (Side::Debit, Side::Debit) | (Side::Credit, Side::Credit) => 1,
        (Side::Debit, Side::Credit) | (Side::Credit, Side::Debit) => -1,
    }
}

#[derive(Debug, PartialEq)]
struct Line {
    date: String,
    account: Account,
    side: Side,
    amount: i64,
}

#[derive(Debug, PartialEq)]
enum ParseError {
    FieldCount(usize),
    UnknownAccount(String),
    UnknownSide(String),
    BadAmount(String),
    NonPositive(i64),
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

    // ネストしたパターン + @ + 範囲: 「数値として読めて、かつ正」を 1 つの match で
    let amount = match amount_str.parse::<i64>() {
        Ok(n @ 1..) => n,
        Ok(n) => return Err(ParseError::NonPositive(n)),
        Err(_) => return Err(ParseError::BadAmount(amount_str.to_string())),
    };

    Ok(Line {
        date: date.to_string(),
        account,
        side,
        amount,
    })
}

fn d9_journal() {
    let csv = "\
2026-11-01,資本金,貸方,500000
2026-11-01,現金,借方,500000
2026-11-03,仕入,借方,80000
2026-11-03,買掛金,貸方,80000
2026-11-05,現金,借方,120000
2026-11-05,売上,貸方,120000
2026-11-06,現金,貸方,30000
2026-11-06,買掛金,借方,30000
2026-11-07,現金,借方
2026-11-07,備品,借方,1000
2026-11-07,現金,右,1000
2026-11-07,現金,借方,0";

    let mut lines = Vec::new();
    for (no, raw) in csv.lines().enumerate() {
        match parse_line(raw) {
            Ok(line) => lines.push(line),
            Err(ParseError::FieldCount(n)) => println!("{} 行目: 列数が {n}（4 列必要）", no + 1),
            Err(e) => println!("{} 行目: {e:?}", no + 1),
        }
    }

    // 現金の残高: effect で増減の向きを決める
    let cash: i64 = lines
        .iter()
        .filter(|l| l.account == Account::Cash)
        .map(|l| effect(l.account, l.side) * l.amount)
        .sum();
    println!("読み込んだ行: {} / 現金残高: {cash}", lines.len());

    for l in &lines {
        let arrow = match effect(l.account, l.side) {
            1 => "↑",
            _ => "↓",
        };
        println!(
            "{} {:?} {:?} {:>7} {arrow}",
            l.date, l.account, l.side, l.amount
        );
    }
}

// ---------------------------------------------------------------------------
// テスト
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_covers_ranges() {
        assert_eq!(classify(-1), "負");
        assert_eq!(classify(0), "ゼロ");
        assert_eq!(classify(3), "一桁の素数");
        assert_eq!(classify(9), "一桁");
        assert_eq!(classify(10), "二桁以上");
    }

    #[test]
    fn where_is_uses_order_and_guard() {
        assert_eq!(where_is(&Point { x: 0, y: 0 }), "原点");
        assert_eq!(where_is(&Point { x: 0, y: 3 }), "y 軸上（y=3）");
        assert_eq!(where_is(&Point { x: 4, y: 4 }), "対角線上（4, 4）");
        assert_eq!(where_is(&Point { x: 1, y: 2 }), "その他");
    }

    #[test]
    fn slice_patterns() {
        assert_eq!(summarize(&[]), "空");
        assert_eq!(summarize(&[1, 2, 3]), "先頭 1, 末尾 3, 全 3 要素");
        assert_eq!(sum_rec(&[1, 2, 3, 4]), 10);
    }

    #[test]
    fn parse_command_variants() {
        assert_eq!(
            parse_command(&["add", "牛乳"]),
            Ok(Command::Add("牛乳".to_string()))
        );
        assert_eq!(parse_command(&["done", "3"]), Ok(Command::Done(3)));
        assert_eq!(parse_command(&[]), Ok(Command::List));
        assert!(parse_command(&["done", "x"]).is_err());
        assert!(parse_command(&["rm", "1"]).is_err());
    }

    #[test]
    fn order_transitions() {
        let s = Order::Draft { items: vec![] };
        assert!(step(s.clone(), Event::Place(1)).is_err()); // 空では確定できない

        let s = step(s, Event::AddItem("本".to_string())).unwrap();
        let s = step(s, Event::Place(7)).unwrap();
        assert!(matches!(s, Order::Placed { id: 7, .. }));

        assert!(step(s.clone(), Event::AddItem("追加".to_string())).is_err());
        let s = step(s, Event::Ship("T1".to_string())).unwrap();
        assert!(step(s, Event::Cancel("遅い".to_string())).is_err()); // 発送後は取消不可
    }

    #[test]
    fn parse_line_ok_and_errors() {
        assert_eq!(
            parse_line("2026-11-01, 現金, 借方, 1000"),
            Ok(Line {
                date: "2026-11-01".to_string(),
                account: Account::Cash,
                side: Side::Debit,
                amount: 1000,
            })
        );
        assert_eq!(parse_line("a,b,c"), Err(ParseError::FieldCount(3)));
        assert_eq!(
            parse_line("d,備品,借方,1"),
            Err(ParseError::UnknownAccount("備品".to_string()))
        );
        assert_eq!(
            parse_line("d,現金,右,1"),
            Err(ParseError::UnknownSide("右".to_string()))
        );
        assert_eq!(
            parse_line("d,現金,借方,abc"),
            Err(ParseError::BadAmount("abc".to_string()))
        );
        assert_eq!(
            parse_line("d,現金,借方,-5"),
            Err(ParseError::NonPositive(-5))
        );
    }

    #[test]
    fn effect_follows_category() {
        assert_eq!(effect(Account::Cash, Side::Debit), 1);
        assert_eq!(effect(Account::Cash, Side::Credit), -1);
        assert_eq!(effect(Account::Sales, Side::Credit), 1);
        assert_eq!(effect(Account::AccountsPayable, Side::Debit), -1);
    }
}
