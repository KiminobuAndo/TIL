//! `notes/rust-traits-advanced.md` のサンプルを実際に動かすための crate（使う側）。
//!
//! 実行: `cargo run -p traits-advanced`
//! テスト: `cargo test -p traits-advanced`（テストは src/lib.rs にある）
//!
//! 型の定義は src/lib.rs（ライブラリ側）にあり、このファイルは**別の crate として**それを使う。
//! sealed trait（6 章）や coherence（5 章）は「別の crate から使う」ことで違いが出る。
//!
//! `// error[...]` と書いてある行はコンパイルエラーになる例。
//! コメントを外して `cargo build -p traits-advanced` すると、そのエラー番号が出ることを確かめられる。

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt;
use std::marker::PhantomData;
use std::mem::size_of;
use std::rc::Rc;
use std::thread;

use traits_advanced::{
    Account, AccountCode, AmountsExt, Id, Journal, JournalBuilder, JournalSource, Jpy, LinesExt,
    Matrix, Money, Side, Usd, block_on, find_account, normalize, total, trial_balance,
};

fn main() {
    println!("== 1. const generics ==");
    c1_matrix();
    c1_arrays();

    println!("\n== 2. PhantomData ==");
    c2_typed_id();
    c2_send_sync();

    println!("\n== 3. typestate ==");
    c3_typestate();

    println!("\n== 4. marker trait と auto trait ==");
    c4_sized();
    c4_auto_traits();

    println!("\n== 5. coherence ==");
    c5_coherence();

    println!("\n== 6. sealed trait と extension trait ==");
    c6_sealed();
    c6_extension();

    println!("\n== 7. trait の中の impl Trait / async fn ==");
    c7_rpitit_afit();

    println!("\n== 8. ジェネリックな API の受け口 ==");
    c8_inputs();
    c8_borrow();
}

// ---------------------------------------------------------------------------
// 1. const generics
// ---------------------------------------------------------------------------

fn c1_matrix() {
    let a = Matrix::new([[1, 2, 3], [4, 5, 6]]); // Matrix<2, 3>（大きさは推論される）
    let b = a.transpose(); // Matrix<3, 2>
    let c = a.mul(&b); // (2×3) × (3×2) = Matrix<2, 2>
    println!("a        = {:?}", a.data);
    println!("aᵀ       = {:?}", b.data);
    println!("a × aᵀ   = {:?}", c.data);

    // a.mul(&a); // error[E0308]: mismatched types（expected `&Matrix<3, _>`, found `&Matrix<2, 3>`）
}

/// 長さ N の配列を受け取る。N は呼び出し側の配列から推論される
fn sum_array<const N: usize>(xs: [i64; N]) -> i64 {
    xs.iter().sum()
}

/// N は推論できないので、呼び出し側が `::<3>` で指定する
fn zeros<const N: usize>() -> [i64; N] {
    [0; N]
}

// 型引数を計算に使うことはまだできない（generic_const_exprs は不安定機能）
// fn push<const N: usize>(xs: [i64; N], x: i64) -> [i64; N + 1] { todo!() }
// error: generic parameters may not be used in const operations

fn c1_arrays() {
    println!("sum_array([1, 2, 3])     = {}", sum_array([1, 2, 3]));
    println!("sum_array([1, 2, 3, 4])  = {}", sum_array([1, 2, 3, 4])); // 別の N で単相化される
    println!("zeros::<3>()             = {:?}", zeros::<3>());

    // 標準ライブラリにも const generics を使った API がある
    let xs = [10, 20, 30, 40, 50];
    if let Some((head, rest)) = xs.split_first_chunk::<2>() {
        // head は &[i64; 2]（長さが型でわかる）、rest は &[i64]
        println!("split_first_chunk::<2> = {head:?} / {rest:?}");
    }
    let [first, .., last] = xs; // 配列は長さが型でわかるので、スライスパターンが反駁不能になる
    println!("first = {first}, last = {last}");
}

// ---------------------------------------------------------------------------
// 2. PhantomData
// ---------------------------------------------------------------------------

/// derive で書いた場合。`T: Clone` / `T: Copy` / `T: PartialEq` の境界が付いてしまう
#[derive(Debug, Clone, Copy, PartialEq)]
struct DerivedId<T> {
    raw: u32,
    _marker: PhantomData<fn() -> T>,
}

// 型引数を宣言したのに使わないとエラー
// struct BadId<T> { raw: u32 } // error[E0392]: type parameter `T` is never used

fn c2_typed_id() {
    let accounts = [
        Account {
            id: Id::new(1),
            name: "現金".to_string(),
        },
        Account {
            id: Id::new(2),
            name: "売上".to_string(),
        },
    ];
    let cash: Id<Account> = Id::new(1);
    let journal_id: Id<Journal> = Id::new(1);

    println!("cash       = {cash:?}");
    println!("journal_id = {journal_id:?}");
    println!(
        "find_account(cash)      = {:?}",
        find_account(&accounts, cash).map(|a| &a.name)
    );
    // 中身は同じ 1 でも、何の ID かが違うので渡せない
    // find_account(&accounts, journal_id); // error[E0308]: mismatched types（expected `Id<Account>`, found `Id<Journal>`）

    // Id<T> は Copy なので、使ったあとも cash を使える
    let again = cash;
    println!("again == cash           = {}", again == cash);
    println!(
        "size_of::<Id<Account>>  = {} （u32 と同じ）",
        size_of::<Id<Account>>()
    );

    // derive 版は Account: Copy でないので Copy にならない
    let d: DerivedId<Account> = DerivedId {
        raw: 1,
        _marker: PhantomData,
    };
    let moved = d;
    // println!("{d:?}"); // error[E0382]: borrow of moved value: `d`
    println!("derived (moved)         = raw {}", moved.raw);
    // println!("{}", moved == moved); // error[E0369]: binary operation `==` cannot be applied to type `DerivedId<Account>`
}

/// T が Send かをコンパイル時に確かめる。呼べればよく、中身は空
const fn assert_send<T: Send>() {}
const fn assert_sync<T: Sync>() {}

/// T を「所有している」ことにする PhantomData
#[allow(dead_code)]
struct Owns<T>(PhantomData<T>);

// コンパイルが通る = Send / Sync である
const _: () = {
    assert_send::<Id<Rc<i32>>>(); // PhantomData<fn() -> T> なので Rc でも Send
    assert_sync::<Id<Rc<i32>>>();
    assert_send::<Owns<i32>>();
};
// const _: () = assert_send::<Owns<Rc<i32>>>(); // error[E0277]: `Rc<i32>` cannot be sent between threads safely

fn c2_send_sync() {
    println!("Id<Rc<i32>>  は Send + Sync（コンパイル時に確認済み）");
    println!("Owns<Rc<i32>> は Send でない（コメントアウトしたエラー例を参照）");
}

// ---------------------------------------------------------------------------
// 3. typestate
// ---------------------------------------------------------------------------

fn c3_typestate() {
    // 1. 正しい流れ: Draft → balance() → Balanced → post()
    let draft = JournalBuilder::new("現金売上")
        .debit("現金", 1000)
        .credit("売上", 1000);
    println!("下書き: {:?} 合計 {:?}", draft.memo(), draft.totals());

    // draft.post(Id::new(1)); // error[E0599]: no method named `post` found for struct `JournalBuilder<Draft>`

    let balanced = draft.balance().expect("一致しているはず");
    // balanced.debit("現金", 1); // error[E0599]: no method named `debit` found for struct `JournalBuilder<Balanced>`
    let journal = balanced.post(Id::new(1));
    println!("記帳: {:?} {:?}", journal.id(), journal.memo());

    // 2. 一致しないと Err。下書きが返ってくるので直して進める
    let result = JournalBuilder::new("端数あり")
        .debit("現金", 1000)
        .credit("売上", 980)
        .balance();
    match result {
        Ok(_) => unreachable!(),
        Err(e) => {
            println!("エラー: {e}");
            let fixed = e.draft.credit("雑収入", 20).balance();
            println!("直した結果: {}", if fixed.is_ok() { "Ok" } else { "Err" });
        }
    }

    // 状態の型はサイズ 0。実行時のコストは無い
    println!(
        "size_of: Draft = {}, JournalBuilder<Draft> = {}, JournalBuilder<Balanced> = {}",
        size_of::<traits_advanced::Draft>(),
        size_of::<JournalBuilder<traits_advanced::Draft>>(),
        size_of::<JournalBuilder<traits_advanced::Balanced>>()
    );
}

// ---------------------------------------------------------------------------
// 4. marker trait と auto trait
// ---------------------------------------------------------------------------

/// 型引数には暗黙に `T: Sized` が付く。`?Sized` で外すと `str` や `[T]`、`dyn Trait` も受け取れる
fn show<T: fmt::Display + ?Sized>(x: &T) -> String {
    format!("[{x}]")
}

fn show_sized<T: fmt::Display>(x: &T) -> String {
    format!("[{x}]")
}

fn c4_sized() {
    let s: &str = "現金";
    println!("show(s)              = {}", show(s)); // T = str
    println!("show_sized(&s)       = {}", show_sized(&s)); // T = &str（Sized）
    // show_sized(s); // error[E0277]: the size for values of type `str` cannot be known at compilation time

    let d: &dyn fmt::Display = &42;
    println!("show(d)              = {}", show(d)); // T = dyn Display

    println!(
        "size_of: &String = {}, &str = {}, &[i64] = {}, &dyn Display = {}",
        size_of::<&String>(),
        size_of::<&str>(),
        size_of::<&[i64]>(),
        size_of::<&dyn fmt::Display>()
    );
}

/// Rc を含むので、自動的に Send でも Sync でもなくなる
#[allow(dead_code)]
struct Counter {
    hits: Rc<Cell<u32>>,
}

fn c4_auto_traits() {
    // Journal は String と Vec しか持たないので、自動的に Send
    let journal = JournalBuilder::new("別スレッドへ")
        .debit("現金", 500)
        .credit("売上", 500)
        .balance()
        .unwrap()
        .post(Id::new(9));
    let handle = thread::spawn(move || journal.lines().len());
    println!("別スレッドで数えた明細数 = {}", handle.join().unwrap());

    let counter = Counter {
        hits: Rc::new(Cell::new(0)),
    };
    counter.hits.set(counter.hits.get() + 1);
    println!(
        "Counter は同じスレッドでだけ使える: hits = {}",
        counter.hits.get()
    );
    // thread::spawn(move || counter.hits.get()); // error[E0277]: `Rc<Cell<u32>>` cannot be sent between threads safely
}

// ---------------------------------------------------------------------------
// 5. coherence
// ---------------------------------------------------------------------------

trait Describe {
    fn describe(&self) -> String;
}

/// ブランケット実装: Display を実装する型すべてに Describe を与える
impl<T: fmt::Display> Describe for T {
    fn describe(&self) -> String {
        format!("「{self}」")
    }
}

/// この crate の型。Display を実装していないことをコンパイラが確実に知っているので、重ならない
struct Memo(String);

impl Describe for Memo {
    fn describe(&self) -> String {
        format!("メモ: {}", self.0)
    }
}

// 他の crate の型には書けない。将来その crate が Display を実装すると重なるから
// impl Describe for Vec<i32> { fn describe(&self) -> String { todo!() } }
// error[E0119]: conflicting implementations of trait `Describe` for type `Vec<i32>`
//   note: upstream crates may add a new impl of trait `std::fmt::Display` for type `std::vec::Vec<i32>` in future versions
// impl Describe for Account { fn describe(&self) -> String { todo!() } } // error[E0119]（traits_advanced も別の crate）

// 境界の違うブランケット実装を 2 つ書くことはできない（Display と Debug の両方を実装する型で重なる）
// impl<T: fmt::Debug> Describe for T { fn describe(&self) -> String { todo!() } } // error[E0119]

fn c5_coherence() {
    println!("42.describe()            = {}", 42.describe());
    println!("\"現金\".describe()         = {}", "現金".describe());
    println!(
        "Money::<Jpy>.describe()  = {}",
        Money::<Jpy>::from_minor(1200).describe()
    );
    println!(
        "Memo(..).describe()      = {}",
        Memo("月末に確認".to_string()).describe()
    );
}

// ---------------------------------------------------------------------------
// 6. sealed trait と extension trait
// ---------------------------------------------------------------------------

// 通貨を外から足そうとしても、Sealed を実装できないので Currency も実装できない
// struct Eur;
// impl traits_advanced::Currency for Eur { const CODE: &'static str = "EUR"; const MINOR_UNITS: u32 = 2; }
// error[E0277]: the trait bound `Eur: traits_advanced::sealed::Sealed` is not satisfied
// impl traits_advanced::sealed::Sealed for Eur {} // error[E0603]: module `sealed` is private

/// sealed trait でも、境界として使うのは自由
fn sum_all<C: traits_advanced::Currency>(xs: &[Money<C>]) -> Money<C> {
    xs.iter().fold(Money::from_minor(0), |acc, &x| acc + x)
}

fn c6_sealed() {
    let yen = Money::<Jpy>::from_minor(1200) + Money::from_minor(800);
    let usd = sum_all(&[Money::<Usd>::from_minor(1999), Money::from_minor(1)]);
    println!("yen = {yen}");
    println!("usd = {usd}");
    // let mixed = yen + usd; // error[E0308]: mismatched types（expected `Money<Jpy>`, found `Money<Usd>`）
}

fn c6_extension() {
    let journal = JournalBuilder::new("仕入")
        .debit("仕入", 300)
        .debit("仮払消費税", 30)
        .credit("買掛金", 330)
        .balance()
        .unwrap()
        .post(Id::new(3));

    // LinesExt を use しているので、[Line] に total が生えて見える
    println!(
        "借方合計 = {}, 貸方合計 = {}",
        journal.lines().total(Side::Debit),
        journal.lines().total(Side::Credit)
    );

    // AmountsExt は u64 を返すすべての Iterator に付く
    let amounts = journal.lines().iter().map(|l| l.amount);
    println!("checked_total(明細)     = {:?}", amounts.checked_total());
    println!(
        "checked_total(あふれる) = {:?}",
        [u64::MAX, 1].into_iter().checked_total()
    );
}

// ---------------------------------------------------------------------------
// 7. trait の中の impl Trait / async fn
// ---------------------------------------------------------------------------

/// このファイルの中だけで使う trait なので、async fn を直接書いてよい
trait Ledger {
    /// RPITIT: 実装ごとに違うイテレータ型を、名前を付けずに返せる
    fn entries(&self) -> impl Iterator<Item = &Journal>;

    /// AFIT: trait の中の async fn
    async fn import(&mut self, src: &impl JournalSource) -> Result<usize, String>;
}

struct MemoryLedger {
    journals: Vec<Journal>,
}

impl Ledger for MemoryLedger {
    fn entries(&self) -> impl Iterator<Item = &Journal> {
        self.journals.iter()
    }

    async fn import(&mut self, src: &impl JournalSource) -> Result<usize, String> {
        let fetched = src
            .fetch()
            .await
            .map_err(|e| format!("{}: {e}", src.name()))?;
        let n = fetched.len();
        self.journals.extend(fetched);
        Ok(n)
    }
}

/// テスト用の入力元。impl 側は async fn で書ける（戻り値の future が Send なら trait を満たす）
struct Fixture {
    name: String,
    journals: Vec<Journal>,
}

impl JournalSource for Fixture {
    fn name(&self) -> &str {
        &self.name
    }

    async fn fetch(&self) -> Result<Vec<Journal>, String> {
        Ok(self.journals.clone())
    }
}

/// trait と同じ形（-> impl Future）でも書ける
struct Offline;

impl JournalSource for Offline {
    fn name(&self) -> &str {
        "offline"
    }

    // clippy は「async fn で書ける」と指摘する（manual_async_fn）が、ここは脱糖した形を見せるためにあえて書く
    #[allow(clippy::manual_async_fn)]
    fn fetch(&self) -> impl Future<Output = Result<Vec<Journal>, String>> + Send {
        async { Err("接続できない".to_string()) }
    }
}

fn require_send<T: Send>(t: T) -> T {
    t
}

/// JournalSource は `+ Send` を約束しているので、ジェネリックなままでも Send とわかる
fn fetch_in_background<S: JournalSource + Sync>(src: &S) {
    let fut = require_send(src.fetch());
    let _ = block_on(fut);
}

// Ledger::import は async fn なので、ジェネリックな L では Send かどうかわからない
// fn import_in_background<L: Ledger>(ledger: &mut L, src: &Fixture) {
//     require_send(ledger.import(src));
//     // error[E0277]: `impl Future<Output = Result<usize, String>>` cannot be sent between threads safely
// }

// impl Trait を返すメソッドがあると dyn にできない
// fn boxed(_: Box<dyn Ledger>) {} // error[E0038]: the trait `Ledger` is not dyn compatible

fn c7_rpitit_afit() {
    let source = Fixture {
        name: "fixture".to_string(),
        journals: vec![
            JournalBuilder::new("売上")
                .debit("現金", 1000)
                .credit("売上", 1000)
                .balance()
                .unwrap()
                .post(Id::new(1)),
            JournalBuilder::new("仕入")
                .debit("仕入", 400)
                .credit("現金", 400)
                .balance()
                .unwrap()
                .post(Id::new(2)),
        ],
    };

    let mut ledger = MemoryLedger {
        journals: Vec::new(),
    };
    // 具体的な型（MemoryLedger）なら、future が Send かどうかはコンパイラが中身から判断できる
    let imported = block_on(require_send(ledger.import(&source)));
    println!("import(fixture) = {imported:?}");
    println!("import(offline) = {:?}", block_on(ledger.import(&Offline)));

    let memos: Vec<&str> = ledger.entries().map(|j| j.memo()).collect();
    println!("entries         = {memos:?}");

    fetch_in_background(&source);
    println!("fetch_in_background: OK");
}

// ---------------------------------------------------------------------------
// 8. ジェネリックな API の受け口
// ---------------------------------------------------------------------------

fn c8_inputs() {
    // IntoIterator<Item = u64>: 配列・Vec・イテレータのどれでも
    println!("total([1, 2, 3])         = {}", total([1, 2, 3]));
    println!("total(vec![10, 20])      = {}", total(vec![10, 20]));
    println!(
        "total((1..=4).map(×10))  = {}",
        total((1..=4).map(|x| x * 10))
    );

    // AsRef<str>: &str・String・&String のどれでも
    let owned = String::from("  現金   及び\t預金 ");
    println!("normalize(&str)          = {:?}", normalize(" 売上  高 "));
    println!("normalize(&String)       = {:?}", normalize(&owned));
    println!("normalize(String)        = {:?}", normalize(owned));

    // Into<String>: JournalBuilder::new / debit / credit は &str でも String でも
    let account = String::from("普通預金");
    let b = JournalBuilder::new("振替")
        .debit(account, 100)
        .credit("現金", 100);
    println!("Into<String> で作った下書き = {:?}", b.totals());
}

fn c8_borrow() {
    // HashMap<String, _> を &str で引けるのは String: Borrow<str> だから
    let mut by_name: HashMap<String, i64> = HashMap::new();
    by_name.insert("現金".to_string(), 600);
    println!(
        "HashMap<String, _>.get(\"現金\")      = {:?}",
        by_name.get("現金")
    );

    // 自作の AccountCode も Borrow<str> を実装しているので、&str で引ける
    let mut by_code: HashMap<AccountCode, i64> = HashMap::new();
    by_code.insert(AccountCode::new("現金"), 600);
    println!(
        "HashMap<AccountCode, _>.get(\"現金\") = {:?}",
        by_code.get("現金")
    );
    // Borrow<str> を実装していなければ、毎回 AccountCode を作って &AccountCode で引くしかない
    // （Borrow<str> の impl を消すと、by_code.get("現金") が error[E0308]: mismatched types（expected `&AccountCode`, found `&str`））

    // 試算表: trial_balance は IntoIterator<Item = &Journal> を受け取る
    let journals = [
        JournalBuilder::new("売上")
            .debit("現金", 1000)
            .credit("売上", 1000)
            .balance()
            .unwrap()
            .post(Id::new(1)),
        JournalBuilder::new("仕入")
            .debit("仕入", 400)
            .credit("現金", 400)
            .balance()
            .unwrap()
            .post(Id::new(2)),
    ];
    let tb = trial_balance(&journals); // &[Journal; 2] も IntoIterator<Item = &Journal>
    println!("試算表:");
    for (code, balance) in &tb {
        println!("  {code:<4} {balance:>6}");
    }
    println!("  {:<4} {:>6}", "合計", tb.values().sum::<i64>());
    println!("  tb.get(\"現金\") = {:?}", tb.get("現金"));
}
