//! `notes/rust-macros.md` のサンプルを実際に動かすための crate（使う側）。
//!
//! 実行: `cargo run -p macros`
//! テスト: `cargo test -p macros`（テストは src/lib.rs にある）
//!
//! `// error[...]` や `// error:` と書いてある行はコンパイルエラーになる例。
//! コメントを外して `cargo build -p macros` すると、そのエラーが出ることを確かめられる。
//!
//! `dbg!` の出力は標準エラーに出る。標準出力だけ見たいときは `cargo run -p macros 2>/dev/null`。

use std::fmt::Write as _;

use macros::{
    Account, Journal, Kind, Yen, btree_map, count, journal, max_of, square, square_once, sum,
    trial_balance,
};

fn main() {
    println!("== 0. 前提 ==");
    c0_why_macros();

    println!("\n== 1. 標準ライブラリのマクロ ==");
    c1_format();
    c1_check();
    c1_compile_time();

    println!("\n== 2. macro_rules! の基本 ==");
    c2_first_macro();
    c2_delimiters();
    c2_double_eval();

    println!("\n== 3. フラグメント指定子 ==");
    c3_which_rule();
    c3_newtype();

    println!("\n== 4. 繰り返し ==");
    c4_repetition();

    println!("\n== 5. 複数のルールと再帰 ==");
    c5_recursion();
    c5_define_accounts();

    println!("\n== 6. 衛生性 ==");
    c6_hygiene();

    println!("\n== 7. スコープとエクスポート ==");
    c7_scope();

    println!("\n== 8. デバッグとエラーメッセージ ==");
    c8_debug();

    println!("\n== 9. 手続きマクロ ==");
    c9_derive_by_hand();

    println!("\n== 10. ステージ2 のスケッチ ==");
    c10_journal();
}

// ---------------------------------------------------------------------------
// 0. 前提
// ---------------------------------------------------------------------------

/// 関数ではできないことの例: 引数の数が決まっていない / 書式をコンパイル時に検査する /
/// 呼び出し元の関数から return する
fn c0_why_macros() {
    // 引数の数がばらばら。関数ならオーバーロードも可変長引数も無いので書けない
    println!("{}", 1);
    println!("{} {}", 1, 2);

    // 書式文字列と引数の数が合わないとコンパイルエラー（JS の console.log なら実行できてしまう）
    // error: 2 positional arguments in format string, but there is 1 argument
    // println!("{} {}", 1);

    // ensure! は条件が偽なら呼び出し元の関数（parse_amount）から Err を返して抜ける
    fn parse_amount(s: &str) -> Result<i64, String> {
        let n: i64 = s.parse().map_err(|e| format!("{s:?} は数でない: {e}"))?;
        macros::ensure!(n > 0, format!("{n} は 0 以下"));
        Ok(n)
    }
    println!("{:?}", parse_amount("1200"));
    println!("{:?}", parse_amount("-5"));
    println!("{:?}", parse_amount("abc"));
}

// ---------------------------------------------------------------------------
// 1. 標準ライブラリのマクロ
// ---------------------------------------------------------------------------

fn c1_format() {
    let account = "売上";
    let amount = 12_345;

    // 変数名を {} の中に直接書ける（インライン引数）
    println!("{account}: {amount}");
    // 幅・寄せ・ゼロ埋め・桁区切りはしない
    println!("[{amount:>8}] [{amount:<8}] [{amount:^8}] [{amount:08}]");
    // Debug 表示と、改行・インデント付きの Debug 表示
    let pair = (account, amount);
    println!("{pair:?}");
    println!("{pair:#?}");
    // 小数点以下の桁数、16 進数
    println!("{:.2} {:x} {:#b}", 1.0 / 3.0, 255, 5);

    // format! は String を返す。write! / writeln! は fmt::Write を実装したものに書く
    let mut report = format!("{account} の合計");
    write!(report, " = {amount}").unwrap();
    println!("{report}");

    // eprintln! は標準エラーへ
    eprintln!("（これは標準エラーに出る）");

    // vec! は 2 つの書き方がある
    let a = vec![1, 2, 3];
    let b = vec![0; 3]; // 0 を 3 個
    println!("{a:?} {b:?}");
}

fn c1_check() {
    let lines = [1_000, 1_000];

    // assert! / assert_eq! / assert_ne! は失敗すると panic する。メッセージも付けられる
    assert_eq!(lines[0], lines[1], "貸借が一致しない: {lines:?}");
    // debug_assert! はリリースビルド（--release）では消える
    debug_assert!(lines.iter().all(|&x| x > 0));

    // matches! はパターンに当てはまるかを bool で返す
    let kind = Account::Rent.kind();
    println!(
        "matches!: 支払家賃は資産か費用か → {}",
        matches!(kind, Kind::Asset | Kind::Expense)
    );

    // dbg! は「式のテキスト = 値」をファイル名・行番号付きで標準エラーに出し、値をそのまま返す
    let total = dbg!(lines[0] + lines[1]) * 2;
    println!("dbg! が返した値 × 2 = {total}");

    // まだ書いていない所・来ないはずの所に置くマクロ。どれも呼ばれると panic する
    fn not_yet() -> i64 {
        todo!("あとで書く")
    }
    fn side(n: u8) -> &'static str {
        match n % 2 {
            0 => "借方",
            1 => "貸方",
            _ => unreachable!("2 で割った余りは 0 か 1"),
        }
    }
    let _ = not_yet as fn() -> i64; // 呼ばない（呼ぶと panic）
    println!("side(3) = {}", side(3));
}

fn c1_compile_time() {
    // コンパイル時に決まる情報を埋め込むマクロ
    println!("file!/line!: {}:{}", file!(), line!());
    println!("module_path!: {}", module_path!());
    println!(
        "env!: {} {}",
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION")
    );
    println!("cfg!(debug_assertions): {}", cfg!(debug_assertions));

    // stringify! はトークンをそのまま文字列にする（評価しない）
    println!("stringify!: {}", stringify!(1 + 2 * x));
    // concat! はリテラルをコンパイル時につなげて &'static str にする
    const HEADER: &str = concat!("科目", ",", "金額", ",", 2026);
    println!("concat!: {HEADER}");

    // include_str! はファイルの中身をコンパイル時に &'static str として埋め込む
    // （パスはこのソースファイルからの相対パス）
    let manifest = include_str!("../Cargo.toml");
    println!(
        "include_str!: Cargo.toml は {} 行。1 行目は {:?}",
        manifest.lines().count(),
        manifest.lines().next().unwrap()
    );
}

// ---------------------------------------------------------------------------
// 2. macro_rules! の基本
// ---------------------------------------------------------------------------

fn c2_first_macro() {
    // 関数の中でもマクロを定義できる。使えるのは定義した位置より後ろだけ（7 章）
    macro_rules! hello {
        () => {
            println!("hello!() が展開された")
        };
        ($name:expr) => {
            println!("こんにちは、{}", $name)
        };
    }
    hello!();
    hello!("簿記");

    // square! は lib.rs で定義した $x * $x
    println!("square!(7) = {}", square!(7));
    // C の #define SQ(x) x*x なら 1+2*1+2 = 5 になるが、Rust は 9
    println!("square!(1 + 2) = {}", square!(1 + 2));
}

fn c2_delimiters() {
    // 呼び出すときの括弧は ( ) [ ] { } のどれでもよい。意味は変わらない（慣習で使い分ける）
    // （vec! は慣習どおり [ ] で書かないと、cargo fmt が [ ] に直し、clippy も指摘する）
    let a = square!(3);
    let b = square![3];
    let c = square! { 3 };
    println!("square!() / square![] / square!{{}} → {a} {b} {c}");

    // 文の位置で { } を使うと、末尾の ; を省ける
    macro_rules! twice {
        ($($body:tt)*) => {
            $($body)*
            $($body)*
        };
    }
    let mut n = 0;
    twice! {
        n += 1;
    }
    println!("twice! で n += 1 を 2 回: n = {n}");
}

fn c2_double_eval() {
    // square! は $x を 2 回書いているので、引数の式が 2 回評価される
    let mut it = [3, 4].into_iter();
    let v = square!(it.next().unwrap()); // it.next().unwrap() * it.next().unwrap()
    println!("square!(it.next()) = {v}（3 * 4。3 * 3 ではない）");

    // match で 1 回だけ評価して名前を付ける版
    let mut it = [3, 4].into_iter();
    let v = square_once!(it.next().unwrap());
    println!("square_once!(it.next()) = {v}");
}

// ---------------------------------------------------------------------------
// 3. フラグメント指定子
// ---------------------------------------------------------------------------

fn c3_which_rule() {
    // ルールは上から順に試され、最初に当てはまったものが使われる
    macro_rules! what {
        ($l:literal) => {
            "literal"
        };
        ($i:ident) => {
            "ident"
        };
        ($e:expr) => {
            "expr"
        };
        ($($t:tt)*) => {
            "tt の並び"
        };
    }
    println!("what!(42)      → {}", what!(42));
    println!("what!(-1)      → {}", what!(-1)); // 負の数も literal に当てはまる
    println!("what!(\"円\")   → {}", what!("円"));
    println!("what!(total)   → {}", what!(total)); // 変数が無くてもよい（展開前に判定するので）
    println!("what!(1 + 2)   → {}", what!(1 + 2));
    println!("what!(a b c)   → {}", what!(a b c));
    println!("what!(fn main) → {}", what!(fn main));
}

fn c3_newtype() {
    // newtype! で作った Yen: #[derive] も pub も ident も ty も、マクロに渡したものがそのまま入る
    let y = Yen::from(1_234_567);
    println!("Yen: {y:?} / {y} / get() = {}", y.get());
    println!("Yen の比較（derive した Ord）: {}", Yen(5) < Yen(10));

    // 関数の中で使ってもよい。vis を書かなければ非公開
    macros::newtype!(
        #[derive(Debug)]
        Code(u32)
    );
    println!("{:?}", Code(510));

    // フラグメントの後ろに置けるトークンは決まっている。
    // expr の後ろは => , ; のどれかでなければならない（どこで式が終わるか曖昧になるため）
    // error: `$a:expr` is followed by `$b:expr`, which is not allowed for `expr` fragments
    // macro_rules! bad { ($a:expr $b:expr) => {}; }
}

// ---------------------------------------------------------------------------
// 4. 繰り返し
// ---------------------------------------------------------------------------

fn c4_repetition() {
    let m = btree_map! {
        "売上" => 30_000,
        "現金" => 30_000,
        "家賃" => 80_000,
    };
    println!("btree_map!: {m:?}");

    println!("sum!(1, 2, 3) = {}", sum!(1, 2, 3));
    println!("sum!() = {}", sum!());

    // 2 つの変数を同じ繰り返しの中で使うときは、個数が揃っていなければならない
    macro_rules! zip_names {
        ($($a:ident)* ; $($b:ident)*) => {
            [$( concat!(stringify!($a), "=", stringify!($b)) ),*]
        };
    }
    println!("zip_names!: {:?}", zip_names!(x y z ; p q r));
    // error: meta-variable `a` repeats 3 times, but `b` repeats 2 times
    // zip_names!(x y z ; p q);

    // 入れ子の繰り返し: 科目ごとに金額の並び
    macro_rules! totals {
        ($( $name:literal: [$($n:expr),*] )*) => {
            [$( ($name, 0 $(+ $n)*) ),*]
        };
    }
    println!(
        "totals!: {:?}",
        totals! { "現金": [100, 200] "売上": [] "家賃": [80] }
    );
}

// ---------------------------------------------------------------------------
// 5. 複数のルールと再帰
// ---------------------------------------------------------------------------

fn c5_recursion() {
    println!("max_of!(3, 9, 4) = {}", max_of!(3, 9, 4));
    println!("max_of!(\"b\", \"a\") = {}", max_of!("b", "a"));

    // count! の結果は定数なので、配列の長さに使える
    const N: usize = count!(現金 売上 家賃);
    let zeros = [0; N];
    println!("count!(現金 売上 家賃) = {N} → {zeros:?}");

    // 再帰には上限がある（既定 128 段）。超えると次のエラー:
    // error: recursion limit reached while expanding `$crate::count!`
    // 上限は crate の先頭で #![recursion_limit = "256"] のように上げられる
}

fn c5_define_accounts() {
    // define_accounts! が作った enum と関数
    for a in Account::ALL {
        println!(
            "{:>3} {:<9} {:<6} {}",
            a.code(),
            format!("{:?}", a.kind()),
            format!("{:?}", a.kind().normal_side()),
            a.name()
        );
    }
    println!("from_code(400) = {:?}", Account::from_code(400));
    println!("from_code(999) = {:?}", Account::from_code(999));
}

// ---------------------------------------------------------------------------
// 6. 衛生性（hygiene）
// ---------------------------------------------------------------------------

fn c6_hygiene() {
    // マクロの中で作った変数は、呼び出し側の同じ名前の変数とは別物になる
    macro_rules! set_total {
        ($v:expr) => {
            let total = $v;
            println!("  マクロの中の total = {total}");
        };
    }
    let total = 1;
    set_total!(99);
    println!("set_total!(99) の後の total = {total}（書き換わらない）");

    // 逆に、マクロの中から呼び出し側の変数を勝手に見ることもできない
    macro_rules! read_total {
        () => {
            // error[E0425]: cannot find value `total` in this scope
            // total
            0
        };
    }
    let _ = read_total!();

    // 名前を ident として渡せば、呼び出し側の変数を作れる・使える
    macro_rules! set_var {
        ($name:ident, $v:expr) => {
            let $name = $v;
        };
    }
    set_var!(total, 99);
    println!("set_var!(total, 99) の後の total = {total}");

    // 衛生的なのはローカル変数とラベルだけ。関数・型・モジュールなどの名前は外から見える
    macro_rules! make_fn {
        () => {
            fn helper() -> &'static str {
                "マクロが作った関数"
            }
        };
    }
    make_fn!();
    println!("helper() = {}", helper());
}

// ---------------------------------------------------------------------------
// 7. スコープとエクスポート
// ---------------------------------------------------------------------------

fn c7_scope() {
    // macro_rules! のマクロは「定義した位置より後ろ」でしか使えない（テキスト順のスコープ）
    // error: cannot find macro `later` in this scope
    // later!();
    macro_rules! later {
        () => {
            "定義の後なら使える"
        };
    }
    println!("later!() = {}", later!());

    // #[macro_export] したマクロは crate のルートに置かれ、パスで呼べる
    println!("macros::square!(5) = {}", macros::square!(5));

    // journal! の中は $crate::Journal::new(...) になっているので、
    // この crate で Journal を use していなくても動く。use してあるのは 10 章で型を書くため
    let j: Result<Journal, _> =
        macros::journal!("12-01", "現金売上"; debit Cash 500; credit Sales 500);
    println!("macros::journal! → is_ok = {}", j.is_ok());
}

// ---------------------------------------------------------------------------
// 8. デバッグとエラーメッセージ
// ---------------------------------------------------------------------------

fn c8_debug() {
    // 展開結果を見たいときは、stringify! で包んだマクロを用意して文字列にしてみる
    macro_rules! show_journal_expansion {
        ($($side:ident $account:ident $amount:expr);+) => {
            stringify!($( Line::new(Side::$side, Account::$account, $amount) ),+)
        };
    }
    println!(
        "展開イメージ: {}",
        show_journal_expansion!(Debit Cash 1_000; Credit Sales 1_000)
    );

    // ルールに当てはまらない呼び出し:
    // error: no rules expected `1_000`
    // let _ = journal!("12-01", "書き忘れ"; Cash 1_000; credit Sales 1_000);
    // （debit/credit を書き忘れたので、Cash が $side に当たり、
    //   $account（ident）の位置に 1_000 が来てしまう）

    // __side! が compile_error! で出す、独自のエラー:
    // error: 借方は debit、貸方は credit と書く（`dedit` と書かれている）
    // let _ = journal!("12-01", "綴り間違い"; dedit Cash 1_000; credit Sales 1_000);

    // 存在しない科目は、展開後のコードのエラーになる:
    // error[E0599]: no variant, associated function, or constant named `Cashh` found for enum `Account` in the current scope
    // let _ = journal!("12-01", "科目名の間違い"; debit Cashh 1_000; credit Sales 1_000);
    println!("（エラーになる例はソースのコメントを外して確かめる）");
}

// ---------------------------------------------------------------------------
// 9. 手続きマクロ
// ---------------------------------------------------------------------------

/// #[derive(Debug)] を付けたもの
#[derive(Debug)]
#[allow(dead_code)]
struct Derived {
    code: u32,
    name: &'static str,
}

/// #[derive(Debug)] が生成するコードとほぼ同じものを手で書いたもの
#[allow(dead_code)]
struct ByHand {
    code: u32,
    name: &'static str,
}

impl std::fmt::Debug for ByHand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ByHand")
            .field("code", &self.code)
            .field("name", &self.name)
            .finish()
    }
}

fn c9_derive_by_hand() {
    let d = Derived {
        code: 100,
        name: "現金",
    };
    let h = ByHand {
        code: 100,
        name: "現金",
    };
    println!("derive: {d:?}");
    println!("手書き: {h:?}");
    println!("derive の {{:#?}}:\n{d:#?}");
}

// ---------------------------------------------------------------------------
// 10. ステージ2 のスケッチ
// ---------------------------------------------------------------------------

fn c10_journal() {
    let rent = 80_000;
    let results = [
        journal! {
            "2026-12-01", "元入れ";
            debit  Bank    500_000;
            credit Capital 500_000;
        },
        journal! {
            "2026-12-05", "現金売上";
            debit  Cash  30_000;
            credit Sales 30_000;
        },
        journal! {
            "2026-12-25", "家賃（4 分の 1 は未払い）";
            debit  Rent    rent;
            credit Bank    rent / 4 * 3;
            credit Payable rent / 4;
        },
        journal! {
            "2026-12-26", "金額の打ち間違い";
            debit  Cash  10_000;
            credit Sales 1_000;
        },
    ];

    let mut journals = Vec::new();
    for r in results {
        match r {
            Ok(j) => {
                print!("{j}");
                journals.push(j);
            }
            Err(e) => println!("仕訳エラー: {e}"),
        }
    }

    println!("-- 試算表 --");
    for (account, balance) in trial_balance(&journals) {
        println!(
            "{} {:>12} {}",
            account.kind().normal_side().label(),
            balance.to_string(),
            account.name()
        );
    }
}
