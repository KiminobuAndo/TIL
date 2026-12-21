//! ライブラリ側（`notes/rust-macros.md`）。
//!
//! `macro_rules!` で作ったマクロと、それを使った仕訳の型をまとめてある。
//! `#[macro_export]` を付けたマクロは **crate のルート**に置かれるので、
//! `main.rs` からは `macros::journal!` や `use macros::journal;` で使う（7 章）。
//!
//! | 章 | このファイルの中身 |
//! |---|---|
//! | 2 | `square!`（いちばん小さいマクロ） / `square_once!`（引数を 1 回だけ評価する版） |
//! | 3 | `newtype!`（`meta` / `vis` / `ident` / `ty` を受け取って型を作る）と `Yen` |
//! | 4 | `btree_map!` / `sum!`（繰り返し） |
//! | 5 | `max_of!` / `count!`（再帰） / `define_accounts!`（列挙型と変換関数をまとめて作る） |
//! | 0, 10 | `ensure!`（呼び出し元の関数から `return` する） |
//! | 8, 10 | `journal!` / `__side!`（仕訳を書くための小さな言語と `compile_error!`） |

use std::collections::BTreeMap;
use std::fmt;

// ---------------------------------------------------------------------------
// 2. macro_rules! の基本
// ---------------------------------------------------------------------------

/// 引数を 2 乗する。引数は `expr` として**ひとかたまり**で受け取るので、
/// C のマクロと違って `square!(1 + 2)` は `1 + 2 * 1 + 2` にならない（9 になる）。
///
/// ただし `$x` を 2 回書いているので、**引数の式は 2 回評価される**（2.4 節）。
#[macro_export]
macro_rules! square {
    ($x:expr) => {
        $x * $x
    };
}

/// 引数を 1 回だけ評価する版。`match` で一度だけ評価して名前を付ける。
///
/// `let v = $x; v * v` と書かないのは、マクロ全体を**式**として使えるようにするため
/// （`let` は文なので、ブロック `{ }` で包む必要が出る。`match` ならそのまま式になる）。
#[macro_export]
macro_rules! square_once {
    ($x:expr) => {
        match $x {
            v => v * v,
        }
    };
}

// ---------------------------------------------------------------------------
// 3. フラグメント指定子
// ---------------------------------------------------------------------------

/// 中身が 1 つだけの構造体（newtype）を作る。
///
/// - `$(#[$m:meta])*` … 0 個以上の属性（`#[derive(...)]` や doc コメント）
/// - `$vis:vis` … `pub` / `pub(crate)` / 何も書かない、のどれか
/// - `$name:ident` … 型の名前
/// - `$inner:ty` … 中身の型
#[macro_export]
macro_rules! newtype {
    ($(#[$m:meta])* $vis:vis $name:ident($inner:ty)) => {
        $(#[$m])*
        $vis struct $name(pub $inner);

        impl $name {
            pub fn get(&self) -> $inner {
                self.0
            }
        }

        impl ::std::convert::From<$inner> for $name {
            fn from(v: $inner) -> Self {
                $name(v)
            }
        }
    };
}

newtype!(
    /// 金額（円）。浮動小数の誤差を避けるため整数で持つ
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
    pub Yen(i64)
);

impl fmt::Display for Yen {
    /// 3 桁ごとにカンマを入れる
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let digits = self.0.unsigned_abs().to_string();
        let mut out = String::new();
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(c);
        }
        let sign = if self.0 < 0 { "-" } else { "" };
        write!(f, "{sign}{out}円")
    }
}

// ---------------------------------------------------------------------------
// 4. 繰り返し
// ---------------------------------------------------------------------------

/// `BTreeMap` を `キー => 値` の並びから作る。末尾のカンマはあってもなくてもよい。
///
/// 外側の `{{ }}` は「マクロの展開結果を 1 つのブロック式にする」ため。
/// 内側に `let` 文を書いているので、ブロックで包まないと式として使えない。
#[macro_export]
macro_rules! btree_map {
    ($($k:expr => $v:expr),* $(,)?) => {{
        // btree_map!{} のように 0 組のときは insert が無く、mut が要らないという警告が出るので止める
        #[allow(unused_mut)]
        let mut m = ::std::collections::BTreeMap::new();
        $( m.insert($k, $v); )*
        m
    }};
}

/// 引数をすべて足す。`0 $(+ $x)*` は `0 + a + b + c` に展開される。
/// 繰り返しの中に**区切り以外のトークン**（ここでは `+`）を書けることを示す例
#[macro_export]
macro_rules! sum {
    ($($x:expr),* $(,)?) => {
        0 $(+ $x)*
    };
}

// ---------------------------------------------------------------------------
// 5. 複数のルールと再帰
// ---------------------------------------------------------------------------

/// 引数のうち最大のもの。ルールは**上から順に**試される。
///
/// - 引数が 1 つならそれを返す（再帰の終わり）
/// - 2 つ以上なら、先頭と「残りの最大」を比べる（再帰）
///
/// 自分自身を呼ぶときに `$crate::max_of!` と書くのは、使う側の crate から呼ばれても
/// 正しくこのマクロを指すようにするため（7 章）
#[macro_export]
macro_rules! max_of {
    ($x:expr $(,)?) => {
        $x
    };
    ($x:expr, $($rest:expr),+ $(,)?) => {
        match ($x, $crate::max_of!($($rest),+)) {
            (a, b) => if a >= b { a } else { b },
        }
    };
}

/// トークン木（`tt`）の個数を数える。`count!(a b c)` → `1 + 1 + 1 + 0`。
/// **コンパイル時の定数**になるので、配列の長さなどにも使える
#[macro_export]
macro_rules! count {
    () => { 0usize };
    ($head:tt $($tail:tt)*) => { 1usize + $crate::count!($($tail)*) };
}

/// 勘定科目の区分。`define_accounts!` の中から `$crate::Kind::...` として参照する
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Asset,
    Liability,
    Equity,
    Revenue,
    Expense,
}

impl Kind {
    /// 残高が増えるときに記入する側（資産・費用は借方、それ以外は貸方）
    pub fn normal_side(self) -> Side {
        match self {
            Kind::Asset | Kind::Expense => Side::Debit,
            Kind::Liability | Kind::Equity | Kind::Revenue => Side::Credit,
        }
    }
}

/// 勘定科目の列挙型と、コード・名前・区分との変換関数をまとめて作る。
///
/// 科目を 1 つ足すとき、`enum` と 4 つの `match` を全部直す必要がない。
/// 「同じ一覧を何か所にも書かなければならない」ことが、マクロを使ういちばんの理由になる。
#[macro_export]
macro_rules! define_accounts {
    (
        $(#[$m:meta])*
        $vis:vis enum $ty:ident {
            $( $variant:ident = ($code:literal, $name:literal, $kind:ident) ),* $(,)?
        }
    ) => {
        $(#[$m])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        $vis enum $ty {
            $( $variant ),*
        }

        impl $ty {
            /// 定義した順に並べたすべての科目
            pub const ALL: [$ty; $crate::count!($($variant)*)] = [$( $ty::$variant ),*];

            pub fn code(self) -> u32 {
                match self {
                    $( $ty::$variant => $code ),*
                }
            }

            pub fn name(self) -> &'static str {
                match self {
                    $( $ty::$variant => $name ),*
                }
            }

            pub fn kind(self) -> $crate::Kind {
                match self {
                    $( $ty::$variant => $crate::Kind::$kind ),*
                }
            }

            pub fn from_code(code: u32) -> ::std::option::Option<Self> {
                match code {
                    $( $code => ::std::option::Option::Some($ty::$variant), )*
                    _ => ::std::option::Option::None,
                }
            }
        }
    };
}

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

// ---------------------------------------------------------------------------
// 0, 10. 呼び出し元から return するマクロ
// ---------------------------------------------------------------------------

/// 条件が成り立たなければ `Err(...)` を返して**呼び出し元の関数を抜ける**。
/// 関数ではこれができない（関数の `return` は関数自身から抜けるだけ）。
/// `anyhow::ensure!` と同じ考え方
#[macro_export]
macro_rules! ensure {
    ($cond:expr, $err:expr $(,)?) => {
        if !$cond {
            return ::std::result::Result::Err($err);
        }
    };
}

// ---------------------------------------------------------------------------
// 8, 10. 仕訳を書くためのマクロ
// ---------------------------------------------------------------------------

/// 借方か貸方か
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Debit,
    Credit,
}

impl Side {
    pub fn label(self) -> &'static str {
        match self {
            Side::Debit => "借方",
            Side::Credit => "貸方",
        }
    }
}

/// 仕訳の 1 行
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub side: Side,
    pub account: Account,
    pub amount: Yen,
}

impl Line {
    pub fn new(side: Side, account: Account, amount: i64) -> Self {
        Line {
            side,
            account,
            amount: Yen(amount),
        }
    }
}

/// 仕訳を作れなかった理由
#[derive(Debug, PartialEq, Eq)]
pub enum JournalError {
    NoDebit,
    NoCredit,
    NotPositive { account: Account, amount: Yen },
    Unbalanced { debit: Yen, credit: Yen },
}

impl fmt::Display for JournalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JournalError::NoDebit => write!(f, "借方が 1 行もない"),
            JournalError::NoCredit => write!(f, "貸方が 1 行もない"),
            JournalError::NotPositive { account, amount } => {
                write!(f, "{} の金額 {amount} が 0 以下", account.name())
            }
            JournalError::Unbalanced { debit, credit } => {
                write!(f, "貸借が一致しない（借方 {debit} / 貸方 {credit}）")
            }
        }
    }
}

impl std::error::Error for JournalError {}

/// 貸借の一致した仕訳。`Journal::new` を通らないと作れない
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Journal {
    date: String,
    memo: String,
    lines: Vec<Line>,
}

impl Journal {
    /// 不変条件（借方・貸方が 1 行以上、金額が正、貸借一致）を確かめてから作る。
    /// 検査は `ensure!` で書いている。条件が成り立たないと、ここで `Err` を返して抜ける
    pub fn new(
        date: impl Into<String>,
        memo: impl Into<String>,
        lines: Vec<Line>,
    ) -> Result<Self, JournalError> {
        ensure!(
            lines.iter().any(|l| l.side == Side::Debit),
            JournalError::NoDebit
        );
        ensure!(
            lines.iter().any(|l| l.side == Side::Credit),
            JournalError::NoCredit
        );
        for l in &lines {
            ensure!(
                l.amount.get() > 0,
                JournalError::NotPositive {
                    account: l.account,
                    amount: l.amount,
                }
            );
        }
        let total = |side| -> Yen {
            Yen(lines
                .iter()
                .filter(|l| l.side == side)
                .map(|l| l.amount.get())
                .sum())
        };
        let (debit, credit) = (total(Side::Debit), total(Side::Credit));
        ensure!(debit == credit, JournalError::Unbalanced { debit, credit });

        Ok(Journal {
            date: date.into(),
            memo: memo.into(),
            lines,
        })
    }

    pub fn date(&self) -> &str {
        &self.date
    }

    pub fn memo(&self) -> &str {
        &self.memo
    }

    pub fn lines(&self) -> &[Line] {
        &self.lines
    }
}

impl fmt::Display for Journal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{} {}", self.date, self.memo)?;
        for l in &self.lines {
            writeln!(
                f,
                "  {} {:>3} {} {}",
                l.side.label(),
                l.account.code(),
                l.account.name(),
                l.amount
            )?;
        }
        Ok(())
    }
}

/// `debit` / `credit` を `Side` に変える。それ以外の単語ならコンパイルエラーにする。
///
/// `journal!` の中だけで使う補助マクロ。`#[doc(hidden)]` でドキュメントに出さない
/// （`#[macro_export]` したマクロは crate のルートに出てしまうため、慣習で `__` を付ける）
#[doc(hidden)]
#[macro_export]
macro_rules! __side {
    (debit) => {
        $crate::Side::Debit
    };
    (credit) => {
        $crate::Side::Credit
    };
    ($other:tt) => {
        ::std::compile_error!(::std::concat!(
            "借方は debit、貸方は credit と書く（`",
            ::std::stringify!($other),
            "` と書かれている）"
        ))
    };
}

/// 仕訳を帳簿に近い形で書く。
///
/// ```
/// use macros::journal;
///
/// let j = journal! {
///     "2026-12-01", "売上を現金で受け取る";
///     debit  Cash  1_000;
///     credit Sales 1_000;
/// }
/// .unwrap();
/// assert_eq!(j.lines().len(), 2);
/// ```
///
/// **マクロは形を整えるだけで、貸借の検査はしない**。検査は `Journal::new` に任せるので、
/// 戻り値は `Result<Journal, JournalError>` になる。
#[macro_export]
macro_rules! journal {
    ($date:expr, $memo:expr; $( $side:ident $account:ident $amount:expr );+ $(;)?) => {
        $crate::Journal::new(
            $date,
            $memo,
            ::std::vec![
                $( $crate::Line::new(
                    $crate::__side!($side),
                    $crate::Account::$account,
                    $amount,
                ) ),+
            ],
        )
    };
}

// ---------------------------------------------------------------------------
// 10. 試算表（マクロで作った型を使う側）
// ---------------------------------------------------------------------------

/// 科目ごとの残高。残高はその科目の「増える側」を正として数える
pub fn trial_balance(journals: &[Journal]) -> BTreeMap<Account, Yen> {
    let mut balances = BTreeMap::new();
    for l in journals.iter().flat_map(|j| j.lines()) {
        let sign = if l.side == l.account.kind().normal_side() {
            1
        } else {
            -1
        };
        balances.entry(l.account).or_insert(Yen(0)).0 += sign * l.amount.get();
    }
    balances
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_evaluates_twice() {
        let mut calls = 0;
        let mut next = || {
            calls += 1;
            calls
        };
        // $x * $x に展開されるので、next() が 2 回呼ばれて 1 * 2 になる
        assert_eq!(square!(next()), 2);
        assert_eq!(calls, 2);
    }

    #[test]
    fn square_once_evaluates_once() {
        let mut calls = 0;
        let mut next = || {
            calls += 1;
            calls
        };
        assert_eq!(square_once!(next()), 1);
        assert_eq!(calls, 1);
    }

    #[test]
    fn square_respects_precedence() {
        assert_eq!(square!(1 + 2), 9);
    }

    #[test]
    fn btree_map_and_sum() {
        let m = btree_map! { "b" => 2, "a" => 1, };
        assert_eq!(m.into_iter().collect::<Vec<_>>(), [("a", 1), ("b", 2)]);
        let empty: BTreeMap<i32, i32> = btree_map! {};
        assert!(empty.is_empty());
        assert_eq!(sum!(1, 2, 3), 6);
        assert_eq!(sum!(), 0);
    }

    #[test]
    fn max_of_and_count() {
        assert_eq!(max_of!(3), 3);
        assert_eq!(max_of!(3, 9, 4,), 9);
        assert_eq!(count!(), 0);
        assert_eq!(count!(a b c), 3);
        // 括弧で囲んだものは 1 つのトークン木として数える
        assert_eq!(count!(a (b c) [d]), 3);
    }

    #[test]
    fn accounts_generated() {
        assert_eq!(Account::ALL.len(), 6);
        assert_eq!(Account::Sales.name(), "売上");
        assert_eq!(Account::Rent.kind(), Kind::Expense);
        assert_eq!(Account::from_code(999), None);
    }

    /// テスト関数そのものをマクロで量産する。
    /// 名前（ident）を外から渡すと、失敗したときにどの科目か分かる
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
        roundtrip_payable: Payable,
        roundtrip_capital: Capital,
        roundtrip_sales: Sales,
        roundtrip_rent: Rent,
    }

    #[test]
    fn yen_display() {
        assert_eq!(Yen(0).to_string(), "0円");
        assert_eq!(Yen(1_000).to_string(), "1,000円");
        assert_eq!(Yen(-1_234_567).to_string(), "-1,234,567円");
        assert_eq!(Yen::from(5).get(), 5);
    }

    #[test]
    fn journal_ok() {
        let j = journal! {
            "2026-12-01", "売上を現金で受け取る";
            debit  Cash  1_000;
            credit Sales 1_000;
        }
        .unwrap();
        assert_eq!(j.date(), "2026-12-01");
        assert_eq!(j.lines()[0], Line::new(Side::Debit, Account::Cash, 1_000));
    }

    #[test]
    fn journal_compound_and_expr_amount() {
        let rent = 80_000;
        let j = journal! {
            "2026-12-25", "家賃の一部を未払いにする";
            debit  Rent    rent;
            credit Bank    rent / 4 * 3;
            credit Payable rent / 4;
        };
        assert!(j.is_ok());
    }

    #[test]
    fn journal_errors() {
        let e = journal!("d", "m"; debit Cash 100; credit Sales 90).unwrap_err();
        assert_eq!(
            e,
            JournalError::Unbalanced {
                debit: Yen(100),
                credit: Yen(90)
            }
        );
        let e = journal!("d", "m"; debit Cash 100).unwrap_err();
        assert_eq!(e, JournalError::NoCredit);
        let e = journal!("d", "m"; debit Cash 0; credit Sales 0).unwrap_err();
        assert!(matches!(
            e,
            JournalError::NotPositive {
                account: Account::Cash,
                ..
            }
        ));
    }

    #[test]
    fn trial_balance_signs() {
        let js = [
            journal!("12-01", "元入れ"; debit Bank 500_000; credit Capital 500_000).unwrap(),
            journal!("12-02", "売上"; debit Cash 30_000; credit Sales 30_000).unwrap(),
            journal!("12-25", "家賃"; debit Rent 80_000; credit Bank 80_000).unwrap(),
        ];
        let tb = trial_balance(&js);
        assert_eq!(tb[&Account::Bank], Yen(420_000));
        assert_eq!(tb[&Account::Capital], Yen(500_000));
        assert_eq!(tb[&Account::Rent], Yen(80_000));
    }
}
