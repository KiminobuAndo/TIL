//! ライブラリ側（`notes/rust-traits-advanced.md`）。
//!
//! 「間違った使い方をコンパイルエラーにする」ための型をまとめてある。
//! `main.rs` からは `traits_advanced::...` として**別の crate として**使う。
//! sealed trait（6 章）や非公開フィールド（3 章）は、別の crate から使って初めて効き目がわかる。
//!
//! | 章 | このファイルの中身 |
//! |---|---|
//! | 1 | `Matrix<R, C>`（const generics） |
//! | 2 | `Id<T>`（`PhantomData`） |
//! | 3 | `JournalBuilder<S>`（typestate） |
//! | 6 | `Currency` / `Money<C>`（sealed trait）、`LinesExt` / `AmountsExt`（extension trait） |
//! | 7 | `JournalSource`（trait の中の `impl Future`）、`block_on` |
//! | 8 | `AccountCode`（`Borrow<str>`）、`trial_balance` / `total` / `normalize`（受け口の広い API） |

use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;
use std::ops::Add;
use std::pin::pin;
use std::task::{Context, Poll, Waker};

// ---------------------------------------------------------------------------
// 1. const generics
// ---------------------------------------------------------------------------

/// R 行 C 列の整数行列。大きさが**型**に入っている
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Matrix<const R: usize, const C: usize> {
    pub data: [[i64; C]; R],
}

impl<const R: usize, const C: usize> Matrix<R, C> {
    pub const fn new(data: [[i64; C]; R]) -> Self {
        Matrix { data }
    }

    /// 転置すると R と C が入れ替わる。戻り値の型が `Matrix<C, R>` になる
    pub fn transpose(&self) -> Matrix<C, R> {
        let mut out = [[0; R]; C];
        for (i, row) in self.data.iter().enumerate() {
            for (j, &v) in row.iter().enumerate() {
                out[j][i] = v;
            }
        }
        Matrix { data: out }
    }

    /// (R×C) × (C×K) = (R×K)。内側の大きさ C が合わないと**コンパイルエラー**
    pub fn mul<const K: usize>(&self, rhs: &Matrix<C, K>) -> Matrix<R, K> {
        let mut out = [[0; K]; R];
        for (out_row, row) in out.iter_mut().zip(&self.data) {
            for (j, cell) in out_row.iter_mut().enumerate() {
                *cell = row
                    .iter()
                    .zip(&rhs.data)
                    .map(|(a, rhs_row)| a * rhs_row[j])
                    .sum();
            }
        }
        Matrix { data: out }
    }
}

// ---------------------------------------------------------------------------
// 2. PhantomData
// ---------------------------------------------------------------------------

/// 「何の ID か」を型引数 `T` で区別する ID。中身はただの `u32`
///
/// `T` の値は持たないので `PhantomData` で「`T` を使っている」ことにする。
/// `PhantomData<T>` ではなく `PhantomData<fn() -> T>` にしているのは、
/// `Id<T>` が `T` を**所有していない**ことを表すため（`Send` / `Sync` が `T` に左右されない）。
pub struct Id<T> {
    raw: u32,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Id<T> {
    pub const fn new(raw: u32) -> Self {
        Id {
            raw,
            _marker: PhantomData,
        }
    }

    pub const fn raw(self) -> u32 {
        self.raw
    }
}

// derive を使うと `T: Clone` などの余計な境界が付くので、手で書く（ノート 2 章）
impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Id<T> {}
impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}
impl<T> Eq for Id<T> {}
impl<T> fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // "traits_advanced::Account" → "Account"
        let name = std::any::type_name::<T>()
            .rsplit("::")
            .next()
            .unwrap_or("?");
        write!(f, "Id<{name}>({})", self.raw)
    }
}

/// 勘定科目。`Clone` も `Copy` も実装しない
#[derive(Debug)]
pub struct Account {
    pub id: Id<Account>,
    pub name: String,
}

/// `Id<Account>` しか受け取らない。`Id<Journal>` を渡すと型エラー
pub fn find_account(accounts: &[Account], id: Id<Account>) -> Option<&Account> {
    accounts.iter().find(|a| a.id == id)
}

// ---------------------------------------------------------------------------
// 3. typestate
// ---------------------------------------------------------------------------

/// 借方 / 貸方
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Debit,
    Credit,
}

/// 仕訳の明細 1 行
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub side: Side,
    pub account: String,
    pub amount: u64,
}

/// 状態を表す型。値は持たない（サイズ 0）
#[derive(Debug)]
pub struct Draft;
#[derive(Debug)]
pub struct Balanced;

/// 仕訳のビルダー。状態 `S` によって呼べるメソッドが変わる
///
/// - `JournalBuilder<Draft>`: 明細を足せる。`post` は**無い**
/// - `JournalBuilder<Balanced>`: 貸借一致を確認済み。`post` で `Journal` にできる
#[derive(Debug)]
pub struct JournalBuilder<S> {
    memo: String,
    lines: Vec<Line>,
    _state: PhantomData<S>,
}

/// 貸借一致した仕訳。`JournalBuilder<Balanced>::post` からしか作れない
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Journal {
    id: Id<Journal>,
    memo: String,
    lines: Vec<Line>,
}

/// 貸借が一致しなかったとき。直せるように下書きを返す
#[derive(Debug)]
pub struct Unbalanced {
    pub debit: u64,
    pub credit: u64,
    pub draft: JournalBuilder<Draft>,
}

impl fmt::Display for Unbalanced {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "貸借が一致しない（借方 {} / 貸方 {}）",
            self.debit, self.credit
        )
    }
}

impl std::error::Error for Unbalanced {}

// どの状態でも使えるメソッド
impl<S> JournalBuilder<S> {
    pub fn memo(&self) -> &str {
        &self.memo
    }

    /// (借方合計, 貸方合計)
    pub fn totals(&self) -> (u64, u64) {
        (
            self.lines.total(Side::Debit),
            self.lines.total(Side::Credit),
        )
    }

    // 状態だけを付け替える。中身はそのまま移す
    fn into_state<T>(self) -> JournalBuilder<T> {
        JournalBuilder {
            memo: self.memo,
            lines: self.lines,
            _state: PhantomData,
        }
    }
}

// 下書きのときだけ使えるメソッド
impl JournalBuilder<Draft> {
    pub fn new(memo: impl Into<String>) -> Self {
        JournalBuilder {
            memo: memo.into(),
            lines: Vec::new(),
            _state: PhantomData,
        }
    }

    pub fn debit(self, account: impl Into<String>, amount: u64) -> Self {
        self.push(Side::Debit, account.into(), amount)
    }

    pub fn credit(self, account: impl Into<String>, amount: u64) -> Self {
        self.push(Side::Credit, account.into(), amount)
    }

    fn push(mut self, side: Side, account: String, amount: u64) -> Self {
        self.lines.push(Line {
            side,
            account,
            amount,
        });
        self
    }

    /// 貸借一致を確かめて `Balanced` に進む。一致しなければ下書きごと返す
    pub fn balance(self) -> Result<JournalBuilder<Balanced>, Unbalanced> {
        let (debit, credit) = self.totals();
        if debit == credit && debit > 0 {
            Ok(self.into_state())
        } else {
            Err(Unbalanced {
                debit,
                credit,
                draft: self,
            })
        }
    }
}

// 貸借一致を確認したあとだけ使えるメソッド
impl JournalBuilder<Balanced> {
    pub fn post(self, id: Id<Journal>) -> Journal {
        Journal {
            id,
            memo: self.memo,
            lines: self.lines,
        }
    }
}

impl Journal {
    pub fn id(&self) -> Id<Journal> {
        self.id
    }

    pub fn memo(&self) -> &str {
        &self.memo
    }

    pub fn lines(&self) -> &[Line] {
        &self.lines
    }
}

// ---------------------------------------------------------------------------
// 6. sealed trait と extension trait
// ---------------------------------------------------------------------------

/// 外から見えないモジュール。中の `Sealed` は `pub` だが、
/// モジュールが非公開なので**この crate の外からは名前で指せない**
mod sealed {
    pub trait Sealed {}
}

/// 通貨。この crate が用意した `Jpy` / `Usd` 以外は実装できない（sealed trait）
pub trait Currency: sealed::Sealed {
    /// ISO 4217 の通貨コード
    const CODE: &'static str;
    /// 補助単位の桁数（円は 0、ドルはセントで 2）
    const MINOR_UNITS: u32;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Jpy;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usd;

impl sealed::Sealed for Jpy {}
impl sealed::Sealed for Usd {}

impl Currency for Jpy {
    const CODE: &'static str = "JPY";
    const MINOR_UNITS: u32 = 0;
}
impl Currency for Usd {
    const CODE: &'static str = "USD";
    const MINOR_UNITS: u32 = 2;
}

/// 通貨つきの金額。補助単位（円、セント）の整数で持つ
///
/// `Id<T>` と同じく `Clone` / `Copy` などは手で書く。
/// derive にすると `C: Copy` の境界が付き、`Money<Jpy>` は `Copy` でも
/// ジェネリックな `Money<C>`（`C: Currency` しかわからない）は `Copy` として扱えない（ノート 2 章）
pub struct Money<C: Currency> {
    minor: i64,
    _currency: PhantomData<C>,
}

impl<C: Currency> Clone for Money<C> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<C: Currency> Copy for Money<C> {}
impl<C: Currency> PartialEq for Money<C> {
    fn eq(&self, other: &Self) -> bool {
        self.minor == other.minor
    }
}
impl<C: Currency> Eq for Money<C> {}
impl<C: Currency> fmt::Debug for Money<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Money<{}>({})", C::CODE, self.minor)
    }
}

impl<C: Currency> Money<C> {
    pub const fn from_minor(minor: i64) -> Self {
        Money {
            minor,
            _currency: PhantomData,
        }
    }

    pub const fn minor(self) -> i64 {
        self.minor
    }
}

/// 同じ通貨どうしだけ足せる。`Money<Jpy> + Money<Usd>` は型エラー
impl<C: Currency> Add for Money<C> {
    type Output = Money<C>;

    fn add(self, rhs: Self) -> Self::Output {
        Money::from_minor(self.minor + rhs.minor)
    }
}

impl<C: Currency> fmt::Display for Money<C> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.minor < 0 { "-" } else { "" };
        let abs = self.minor.unsigned_abs();
        if C::MINOR_UNITS == 0 {
            write!(f, "{} {sign}{abs}", C::CODE)
        } else {
            let scale = 10u64.pow(C::MINOR_UNITS);
            let width = C::MINOR_UNITS as usize;
            write!(
                f,
                "{} {sign}{}.{:0width$}",
                C::CODE,
                abs / scale,
                abs % scale
            )
        }
    }
}

/// 明細のスライスにメソッドを足す extension trait
pub trait LinesExt {
    /// 指定した側（借方 / 貸方）の合計
    fn total(&self, side: Side) -> u64;
}

impl LinesExt for [Line] {
    fn total(&self, side: Side) -> u64 {
        self.iter()
            .filter(|l| l.side == side)
            .map(|l| l.amount)
            .sum()
    }
}

/// `u64` を返す**すべての** `Iterator` にメソッドを足す extension trait（ブランケット実装）
pub trait AmountsExt: Iterator<Item = u64> {
    /// あふれたら `None` を返す合計
    fn checked_total(mut self) -> Option<u64>
    where
        Self: Sized,
    {
        self.try_fold(0u64, |acc, x| acc.checked_add(x))
    }
}

impl<I: Iterator<Item = u64>> AmountsExt for I {}

// ---------------------------------------------------------------------------
// 7. trait の中の impl Trait / async fn
// ---------------------------------------------------------------------------

/// 仕訳の入力元。ファイル、ネットワーク、テスト用のメモリなど
///
/// 公開 trait では `async fn` ではなく `-> impl Future<Output = ...> + Send` と書く。
/// `async fn` だと戻り値の future が `Send` かどうかを使う側が指定できないため
/// （`async_fn_in_trait` lint が警告する。ノート 7 章）。
pub trait JournalSource {
    fn name(&self) -> &str;

    fn fetch(&self) -> impl Future<Output = Result<Vec<Journal>, String>> + Send;
}

/// 学習用の最小の executor。future を `Ready` になるまで poll し続ける
///
/// `Waker::noop()` は「起こされても何もしない」waker。外部ランタイム無しで
/// `async` を試すためのもので、本物の I/O を待つ future には使えない（busy loop になる）。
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

// ---------------------------------------------------------------------------
// 8. ジェネリックな API の受け口
// ---------------------------------------------------------------------------

/// 勘定科目コード。`Borrow<str>` を実装するので、`&str` で `HashMap` を引ける
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AccountCode(String);

impl AccountCode {
    pub fn new(code: impl Into<String>) -> Self {
        AccountCode(code.into())
    }
}

/// `Hash` / `Eq` / `Ord` を中の `String` と一致させているので、`Borrow<str>` を実装してよい
impl Borrow<str> for AccountCode {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AccountCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.0) // pad は {:<4} などの幅指定を反映する（write_str は無視する）
    }
}

/// 配列でも `Vec` でも `Iterator` でも受け取れる合計
pub fn total(amounts: impl IntoIterator<Item = u64>) -> u64 {
    amounts.into_iter().sum()
}

/// `&str` でも `String` でも `&String` でも受け取れる。
/// 中身は非ジェネリックな関数に任せて、単相化で増えるコードを最小にする
pub fn normalize(name: impl AsRef<str>) -> String {
    fn inner(name: &str) -> String {
        name.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    inner(name.as_ref())
}

/// 試算表: 勘定科目ごとの残高（借方を正、貸方を負）
pub fn trial_balance<'a>(
    journals: impl IntoIterator<Item = &'a Journal>,
) -> BTreeMap<AccountCode, i64> {
    let mut tb = BTreeMap::new();
    for line in journals.into_iter().flat_map(|j| j.lines()) {
        let amount = line.amount as i64;
        let signed = match line.side {
            Side::Debit => amount,
            Side::Credit => -amount,
        };
        *tb.entry(AccountCode::new(line.account.as_str()))
            .or_insert(0) += signed;
    }
    tb
}

// ---------------------------------------------------------------------------
// テスト
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn sale() -> JournalBuilder<Draft> {
        JournalBuilder::new("売上")
            .debit("現金", 1000)
            .credit("売上", 1000)
    }

    #[test]
    fn matrix_mul_and_transpose() {
        let a = Matrix::new([[1, 2, 3], [4, 5, 6]]); // 2×3
        let at = a.transpose(); // 3×2
        assert_eq!(at.data, [[1, 4], [2, 5], [3, 6]]);
        let aat: Matrix<2, 2> = a.mul(&at);
        assert_eq!(aat.data, [[14, 32], [32, 77]]);
    }

    #[test]
    fn id_is_copy_even_if_target_is_not() {
        let id: Id<Account> = Id::new(1);
        let copied = id; // Account は Copy でないが、Id<Account> は Copy
        assert_eq!(id, copied);
        assert_eq!(format!("{id:?}"), "Id<Account>(1)");
    }

    #[test]
    fn balanced_builder_can_post() {
        let j = sale().balance().unwrap().post(Id::new(7));
        assert_eq!(j.id().raw(), 7);
        assert_eq!(j.lines().total(Side::Debit), 1000);
    }

    #[test]
    fn unbalanced_builder_returns_draft() {
        let err = JournalBuilder::new("ずれ")
            .debit("現金", 1000)
            .credit("売上", 900)
            .balance()
            .unwrap_err();
        assert_eq!((err.debit, err.credit), (1000, 900));
        // 返ってきた下書きを直して進める
        let fixed = err.draft.credit("雑収入", 100).balance();
        assert!(fixed.is_ok());
    }

    #[test]
    fn empty_builder_is_not_balanced() {
        assert!(JournalBuilder::new("空").balance().is_err());
    }

    #[test]
    fn state_types_are_zero_sized() {
        use std::mem::size_of;
        assert_eq!(size_of::<Draft>(), 0);
        assert_eq!(
            size_of::<JournalBuilder<Draft>>(),
            size_of::<JournalBuilder<Balanced>>()
        );
    }

    #[test]
    fn money_display() {
        assert_eq!(Money::<Jpy>::from_minor(1200).to_string(), "JPY 1200");
        assert_eq!(Money::<Usd>::from_minor(1234).to_string(), "USD 12.34");
        assert_eq!(Money::<Usd>::from_minor(-5).to_string(), "USD -0.05");
        let sum = Money::<Usd>::from_minor(150) + Money::from_minor(275);
        assert_eq!(sum.minor(), 425);
    }

    #[test]
    fn checked_total_detects_overflow() {
        assert_eq!([1u64, 2, 3].into_iter().checked_total(), Some(6));
        assert_eq!([u64::MAX, 1].into_iter().checked_total(), None);
    }

    #[test]
    fn generic_inputs() {
        assert_eq!(total([1, 2, 3]), 6);
        assert_eq!(total(vec![10, 20]), 30);
        assert_eq!(total((1..=4).map(|x| x * 10)), 100);
        assert_eq!(normalize("  現金   及び 預金 "), "現金 及び 預金");
        assert_eq!(normalize(String::from("a  b")), "a b");
    }

    #[test]
    fn trial_balance_can_be_looked_up_by_str() {
        let j1 = sale().balance().unwrap().post(Id::new(1));
        let j2 = JournalBuilder::new("仕入")
            .debit("仕入", 400)
            .credit("現金", 400)
            .balance()
            .unwrap()
            .post(Id::new(2));
        let tb = trial_balance([&j1, &j2]);
        // キーは AccountCode だが、Borrow<str> のおかげで &str で引ける
        assert_eq!(tb.get("現金"), Some(&600));
        assert_eq!(tb.get("売上"), Some(&-1000));
        assert_eq!(tb.values().sum::<i64>(), 0);
    }

    #[test]
    fn block_on_runs_ready_future() {
        assert_eq!(block_on(async { 1 + 2 }), 3);
    }
}
