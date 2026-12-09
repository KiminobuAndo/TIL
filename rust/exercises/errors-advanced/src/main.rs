//! `notes/rust-error-handling-advanced.md` のサンプルを実際に動かすための crate（アプリ側）。
//!
//! 実行: `cargo run -p errors-advanced`
//! テスト: `cargo test -p errors-advanced`（テストは src/lib.rs にある）
//!
//! 終わり方を試すモード（6 章・7 章）:
//!   `cargo run -p errors-advanced -- fail`   … エラーで終了。終了コードを `echo $?` で確かめる
//!   `cargo run -p errors-advanced -- exit`   … process::exit で終了。drop が走らないことを確かめる
//!   `cargo run -p errors-advanced -- panic`  … 独自の panic hook を入れてから panic する
//!
//! ライブラリ側（src/lib.rs）は thiserror の具体的なエラー型を返し、
//! このファイル（アプリ側）は anyhow でまとめて文脈を足し、最上位で 1 回だけ表示する。
//!
//! `// error[...]` と書いてある行はコンパイルエラーになる例。
//! コメントを外して `cargo build -p errors-advanced` すると、そのエラー番号が出ることを確かめられる。

use std::backtrace::Backtrace;
use std::error::Error;
use std::panic;
use std::process::ExitCode;

use anyhow::{Context, anyhow, bail, ensure};
use errors_advanced::{
    Journal, JournalError, LedgerError, Line, ParseLineError, Side, parse_journal, parse_line,
    read_journal,
};

fn main() -> ExitCode {
    // 引数でモードを切り替える。普段は全章のデモを流して正常終了する
    match std::env::args().nth(1).as_deref() {
        Some("fail") => report(fail_demo()),
        Some("exit") => exit_demo(),
        Some("panic") => panic_demo(),
        _ => report(run()),
    }
}

fn run() -> anyhow::Result<()> {
    println!("== 1. Error trait をもう一度 ==");
    c1_display_debug();
    c1_source_chain();
    c1_send_sync();
    c1_downcast();

    println!("\n== 2. thiserror（ライブラリ側） ==");
    c2_messages();
    c2_from_and_transparent();

    println!("\n== 3. anyhow（アプリ側） ==");
    c3_context();
    c3_formats();
    c3_macros();
    c3_downcast();

    println!("\n== 4. lib と app の境界 ==");
    c4_match_kind();

    println!("\n== 5. 繰り返し処理とエラー ==");
    c5_collect();
    c5_partition();
    c5_try_fold();
    c5_transpose();

    println!("\n== 7. panic の仕組み ==");
    c7_catch_unwind();
    c7_backtrace();

    println!("\n== 10. ステージ2 のスケッチ ==");
    c10_import()?;

    Ok(())
}

/// 最上位でエラーを 1 回だけ表示し、終了コードを決める（6 章）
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

// ---------------------------------------------------------------------------
// 1. Error trait をもう一度
// ---------------------------------------------------------------------------

fn c1_display_debug() {
    let err = parse_line("借,現金,12x").unwrap_err();
    // Display: 利用者向けの 1 文。Debug: 開発者向けの中身
    println!("Display: {err}");
    println!("Debug  : {err:?}");
}

/// source() をたどって原因の連鎖を表示する
fn print_chain(e: &dyn Error) {
    println!("error: {e}");
    let mut cur = e.source();
    while let Some(cause) = cur {
        println!("  caused by: {cause}");
        cur = cause.source();
    }
}

fn c1_source_chain() {
    let err = parse_journal("借,現金,1000\n貸,売上,12x").unwrap_err();
    print_chain(&err);
}

/// エラー型が Send + Sync + 'static を満たすかをコンパイル時に確かめる
fn assert_error<T: Error + Send + Sync + 'static>() {}

fn c1_send_sync() {
    assert_error::<ParseLineError>();
    assert_error::<JournalError>();
    assert_error::<LedgerError>();
    // std::rc::Rc を持つエラーだと Send でないので、anyhow::Error にも Box<dyn Error + Send + Sync> にも入らない
    println!("LedgerError は Send + Sync + 'static（スレッドをまたげる）");
}

fn c1_downcast() {
    // 型を消して Box<dyn Error> に入れる
    let boxed: Box<dyn Error> = Box::new(parse_line("右,現金,1").unwrap_err());
    // 具体的な型に戻す。違う型を指定すると None
    println!(
        "downcast_ref::<ParseLineError>() = {:?}",
        boxed.downcast_ref::<ParseLineError>()
    );
    println!(
        "downcast_ref::<JournalError>()   = {:?}",
        boxed.downcast_ref::<JournalError>()
    );
}

// ---------------------------------------------------------------------------
// 2. thiserror（ライブラリ側）
// ---------------------------------------------------------------------------

fn c2_messages() {
    for s in ["借,現金", "右,現金,1", "借,現金,-5"] {
        println!("{s:?} → {}", parse_line(s).unwrap_err());
    }
    let e = Journal::new(vec![Line {
        side: Side::Debit,
        account: "現金".into(),
        amount: 0,
    }])
    .unwrap_err();
    println!("金額 0 → {e}");
}

fn c2_from_and_transparent() {
    // JournalError は #[error(transparent)] で包まれるので、文言はそのまま
    let e = parse_journal("借,現金,1000\n貸,売上,900").unwrap_err();
    println!("transparent: {e}  / source() = {:?}", e.source().is_some());

    // io::Error は #[from] で LedgerError::Io に変換される
    let e = read_journal("no-such-file.csv").unwrap_err();
    println!("from io::Error: {e}");
    println!("  caused by: {}", e.source().unwrap());
}

// ---------------------------------------------------------------------------
// 3. anyhow（アプリ側）
// ---------------------------------------------------------------------------

/// どの仕訳か（id）という、ライブラリが知らない文脈を足す
fn import_one(id: u32, text: &str) -> anyhow::Result<Journal> {
    let j = parse_journal(text).with_context(|| format!("仕訳 #{id} を取り込めない"))?;
    Ok(j)
}

fn c3_context() {
    let err = import_one(7, "借,現金,1000\n貸,売上,12x").unwrap_err();
    // anyhow::Error は Error trait を実装しないので、&dyn Error に渡すときは &*err（Deref）
    print_chain(&*err);
    // chain() でも同じことができる（先頭は自分自身）
    let causes: Vec<String> = err.chain().map(|c| c.to_string()).collect();
    println!("chain() = {causes:?}");
}

fn c3_formats() {
    let err = import_one(7, "借,現金,1000\n貸,売上,12x").unwrap_err();
    println!("--- {{}} ---\n{err}");
    println!("--- {{:#}} ---\n{err:#}");
    println!("--- {{:?}} ---\n{err:?}");
}

fn check_amount(amount: i64) -> anyhow::Result<u64> {
    // ensure!: 条件が偽なら Err を返して抜ける（assert! の Result 版）
    ensure!(amount != 0, "金額が 0");
    if amount < 0 {
        // bail!: その場で Err を返して抜ける（return Err(anyhow!(...)) の略）
        bail!("金額が負: {amount}");
    }
    Ok(amount as u64)
}

fn c3_macros() {
    for a in [100, 0, -5] {
        match check_amount(a) {
            Ok(v) => println!("check_amount({a}) = Ok({v})"),
            Err(e) => println!("check_amount({a}) = Err({e})"),
        }
    }
    // anyhow!: その場で anyhow::Error を作る（Option を Result にするときなど）
    let accounts = ["現金", "売上"];
    let r = accounts
        .iter()
        .position(|&a| a == "仕入")
        .ok_or_else(|| anyhow!("科目が見つからない: 仕入"));
    println!("anyhow! = {:?}", r.map_err(|e| e.to_string()));
}

fn c3_downcast() {
    let err = import_one(7, "借,現金,1000\n貸,売上,900").unwrap_err();
    // context を足しても、中の具体的な型に戻せる
    match err.downcast_ref::<LedgerError>() {
        Some(LedgerError::Journal(JournalError::Unbalanced { debit, credit })) => {
            println!("貸借差額 = {}", debit.abs_diff(*credit));
        }
        Some(other) => println!("その他の LedgerError: {other}"),
        None => println!("LedgerError ではない"),
    }
}

// ---------------------------------------------------------------------------
// 4. lib と app の境界
// ---------------------------------------------------------------------------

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

fn c4_match_kind() {
    for text in ["", "借,現金,0\n貸,売上,0", "借,現金,1\n貸,売上,2"] {
        match parse_journal(text) {
            Ok(j) => println!("OK: {}", j.total()),
            Err(LedgerError::Journal(e)) => println!("{e} → {}", advice(&e)),
            Err(e) => println!("その他: {e}"),
        }
    }
}

// ---------------------------------------------------------------------------
// 5. 繰り返し処理とエラー
// ---------------------------------------------------------------------------

const ROWS: [&str; 4] = ["借,現金,1000", "借,現金,x", "右,売上,1000", "貸,売上,1000"];

fn c5_collect() {
    // 最初の Err で止まる（後ろの行は見ない）
    let r: Result<Vec<Line>, ParseLineError> = ROWS.iter().map(|s| parse_line(s)).collect();
    println!("collect → {}", r.unwrap_err());
}

fn c5_partition() {
    // 全部の行を見て、成功と失敗に分ける（入力チェックで全エラーを一度に出したいとき）
    let (oks, errs): (Vec<_>, Vec<_>) = ROWS
        .iter()
        .enumerate()
        .map(|(i, s)| parse_line(s).map_err(|e| (i + 1, e)))
        .partition(Result::is_ok);
    let oks: Vec<Line> = oks.into_iter().map(Result::unwrap).collect();
    let errs: Vec<(usize, ParseLineError)> = errs.into_iter().map(Result::unwrap_err).collect();
    println!("partition → 成功 {} 行 / 失敗 {} 行", oks.len(), errs.len());
    for (no, e) in &errs {
        println!("  {no} 行目: {e}");
    }
}

fn c5_try_fold() {
    // 文字列の金額を足し合わせる。パース失敗かオーバーフローで止まる
    let sum = |xs: &[&str]| -> anyhow::Result<u64> {
        xs.iter().try_fold(0u64, |acc, s| {
            let n: u64 = s.parse().with_context(|| format!("{s:?} は数値でない"))?;
            acc.checked_add(n).context("合計が溢れた")
        })
    };
    println!("try_fold(1,2,3) = {:?}", sum(&["1", "2", "3"]).ok());
    println!("try_fold(1,x,3) = {:#}", sum(&["1", "x", "3"]).unwrap_err());
}

fn c5_transpose() {
    // 「省略可能な欄」: 空なら None、書いてあればパースする（失敗し得る）
    let parse_opt = |s: &str| -> Result<Option<u64>, std::num::ParseIntError> {
        // Option<Result<u64, _>> → transpose → Result<Option<u64>, _>
        (!s.is_empty()).then(|| s.parse::<u64>()).transpose()
    };
    println!("\"\"   → {:?}", parse_opt(""));
    println!("\"42\" → {:?}", parse_opt("42"));
    println!("\"4x\" → {:?}", parse_opt("4x").map_err(|e| e.to_string()));
}

// ---------------------------------------------------------------------------
// 6. main の終わり方（引数で切り替え）
// ---------------------------------------------------------------------------

fn fail_demo() -> anyhow::Result<()> {
    import_one(3, "借,現金,1000\n貸,売上,900")?;
    Ok(())
}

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

// ---------------------------------------------------------------------------
// 7. panic の仕組み
// ---------------------------------------------------------------------------

fn panic_demo() -> ExitCode {
    // panic 時の表示を差し替える（終了コードは 101 のまま）
    panic::set_hook(Box::new(|info| {
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .copied()
            .unwrap_or("(文字列でない payload)");
        let loc = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_default();
        eprintln!("内部エラーが起きました。お手数ですが報告してください。");
        eprintln!("  原因: {msg}");
        eprintln!("  場所: {loc}");
    }));
    let _g = Guard("panic でも unwind 中に drop される");
    panic!("試算表の貸借が一致しない（ここに来たらバグ）");
}

fn c7_catch_unwind() {
    // 既定の hook は stderr に "thread 'main' panicked at ..." を出すので、一時的に黙らせる
    let prev = panic::take_hook();
    panic::set_hook(Box::new(|_| {}));

    let r = panic::catch_unwind(|| {
        let v: Vec<u64> = Vec::new();
        v[0] // 範囲外アクセス → panic
    });

    panic::set_hook(prev); // 元に戻す

    match r {
        Ok(v) => println!("catch_unwind: Ok({v})"),
        Err(payload) => {
            // payload は Box<dyn Any + Send>。format! 由来の panic は String
            let msg = payload
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| payload.downcast_ref::<&str>().copied())
                .unwrap_or("?");
            println!("catch_unwind: Err({msg})");
        }
    }
}

fn c7_backtrace() {
    // capture() は RUST_BACKTRACE / RUST_LIB_BACKTRACE が設定されているときだけ実際に取得する
    let bt = Backtrace::capture();
    println!("Backtrace::capture().status() = {:?}", bt.status());
    // force_capture() は環境変数に関係なく取得する（重いので普段は使わない）
    let bt = Backtrace::force_capture();
    println!(
        "Backtrace::force_capture().status() = {:?}（{} 文字）",
        bt.status(),
        bt.to_string().len()
    );
}

// ---------------------------------------------------------------------------
// 9. よくあるコンパイルエラー（コメントを外して試す）
// ---------------------------------------------------------------------------

// (a) ? の変換先に From が無い
// fn total_of(s: &str) -> Result<u64, JournalError> {
//     let n = s.parse::<u64>()?; // error[E0277]: `?` couldn't convert the error to `JournalError`
//     Ok(n)
// }

// (b) anyhow::Error は std::error::Error を実装しない
// fn show(e: anyhow::Error) {
//     print_chain(&e); // error[E0277]: the trait bound `anyhow::Error: std::error::Error` is not satisfied
// }

// (c) Box<dyn Error> は Send でないのでスレッドから返せない
// fn spawn_parse() {
//     let h = std::thread::spawn(|| -> Result<u64, Box<dyn Error>> { Ok("1".parse()?) });
//     // error[E0277]: `dyn std::error::Error` cannot be sent between threads safely
//     let _ = h.join();
// }

// ---------------------------------------------------------------------------
// 10. ステージ2 のスケッチ: 複数の仕訳を取り込む
// ---------------------------------------------------------------------------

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

fn c10_import() -> anyhow::Result<()> {
    let inputs = [
        (1, "借,現金,1000\n貸,売上,1000"),
        (2, "借,現金,500\n貸,売上,400"),
        (3, "# 仕入\n借,仕入,300\n貸,現金,300"),
    ];
    let journals = import_all(&inputs)?;
    let total: u64 = journals.iter().map(Journal::total).sum();
    println!("取り込み {} 件 / 借方合計 {total}", journals.len());
    Ok(())
}
