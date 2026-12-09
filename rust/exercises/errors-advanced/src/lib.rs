//! ライブラリ側（`notes/rust-error-handling-advanced.md` の 2 章・4 章・10 章）。
//!
//! 仕訳を表す型と、そのパース・検証を行う。エラーは `thiserror` で作った**具体的な型**で返す。
//! 呼び出し側（`main.rs`、つまりアプリ側）が種類で分岐できるようにするため。
//!
//! 入力の形式（1 行 = 1 明細、空行と `#` で始まる行は無視）:
//!
//! ```text
//! 借,現金,1000
//! 貸,売上,1000
//! ```

use std::fs;
use std::num::ParseIntError;
use std::path::Path;

use thiserror::Error;

// ---------------------------------------------------------------------------
// ドメインの型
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
    pub amount: u64, // 円単位の整数
}

/// 貸借が一致した仕訳。`new` を通らないと作れない
#[derive(Debug)]
pub struct Journal {
    lines: Vec<Line>,
}

// ---------------------------------------------------------------------------
// エラー型（thiserror）
// ---------------------------------------------------------------------------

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

/// 仕訳の検証（不変条件）の失敗
///
/// `#[non_exhaustive]`: 将来バリアントを足しても**この crate の外**の `match` を壊さないための印。
/// 外の crate（main.rs 側）では `_ =>` の腕が必須になる。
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

// ---------------------------------------------------------------------------
// 関数
// ---------------------------------------------------------------------------

/// `"借,現金,1000"` のような 1 行をパースする
pub fn parse_line(s: &str) -> Result<Line, ParseLineError> {
    let cols: Vec<&str> = s.split(',').map(str::trim).collect();
    let [side, account, amount] = cols[..] else {
        return Err(ParseLineError::Columns(cols.len()));
    };
    let side = match side {
        "借" => Side::Debit,
        "貸" => Side::Credit,
        other => return Err(ParseLineError::Side(other.to_string())),
    };
    // ParseIntError → ParseLineError::Amount。#[from] ではないので map_err で包む
    let amount = amount.parse().map_err(|source| ParseLineError::Amount {
        raw: amount.to_string(),
        source,
    })?;
    Ok(Line {
        side,
        account: account.to_string(),
        amount,
    })
}

impl Journal {
    pub fn new(lines: Vec<Line>) -> Result<Self, JournalError> {
        if lines.is_empty() {
            return Err(JournalError::Empty);
        }
        if let Some(l) = lines.iter().find(|l| l.amount == 0) {
            return Err(JournalError::ZeroAmount {
                account: l.account.clone(),
            });
        }
        // try_fold: 途中で None（オーバーフロー）が出たらそこで打ち切る
        let (debit, credit) = lines
            .iter()
            .try_fold((0u64, 0u64), |(d, c), l| match l.side {
                Side::Debit => Some((d.checked_add(l.amount)?, c)),
                Side::Credit => Some((d, c.checked_add(l.amount)?)),
            })
            .ok_or(JournalError::Overflow)?;
        if debit != credit {
            return Err(JournalError::Unbalanced { debit, credit });
        }
        Ok(Journal { lines })
    }

    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// 借方合計（= 貸方合計）
    pub fn total(&self) -> u64 {
        self.lines
            .iter()
            .filter(|l| l.side == Side::Debit)
            .map(|l| l.amount)
            .sum()
    }
}

/// 複数行のテキストから仕訳を 1 つ作る。最初の失敗で止まる
pub fn parse_journal(text: &str) -> Result<Journal, LedgerError> {
    let lines = text
        .lines()
        .enumerate()
        .filter(|(_, s)| !s.trim().is_empty() && !s.trim_start().starts_with('#'))
        .map(|(i, s)| {
            parse_line(s).map_err(|source| LedgerError::Parse {
                line_no: i + 1,
                source,
            })
        })
        .collect::<Result<Vec<_>, _>>()?; // 1 つでも Err があればその Err
    Ok(Journal::new(lines)?) // JournalError → LedgerError（#[from] による変換）
}

/// ファイルから仕訳を読む
pub fn read_journal(path: impl AsRef<Path>) -> Result<Journal, LedgerError> {
    let text = fs::read_to_string(path)?; // io::Error → LedgerError::Io
    parse_journal(&text)
}

// ---------------------------------------------------------------------------
// テスト（8 章）
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::error::Error;

    // テスト関数も Result を返せる。? が使え、Err で終わるとテスト失敗
    #[test]
    fn parses_balanced_journal() -> Result<(), LedgerError> {
        let j = parse_journal("借,現金,1000\n貸,売上,1000")?;
        assert_eq!(j.total(), 1000);
        assert_eq!(j.lines().len(), 2);
        Ok(())
    }

    // エラーの種類は matches! で検査する（中身の一部だけ見たいときに便利）
    #[test]
    fn unbalanced_is_rejected() {
        let err = parse_journal("借,現金,1000\n貸,売上,900").unwrap_err();
        assert!(matches!(
            err,
            LedgerError::Journal(JournalError::Unbalanced {
                debit: 1000,
                credit: 900
            })
        ));
    }

    // PartialEq を derive していれば assert_eq! で丸ごと比べられる
    #[test]
    fn bad_side() {
        assert_eq!(
            parse_line("右,現金,1"),
            Err(ParseLineError::Side("右".to_string()))
        );
    }

    // 文言のテストは to_string() で。source の文言は含まれないことも確かめる
    #[test]
    fn display_does_not_include_source() {
        let err = parse_journal("借,現金,1000\n貸,売上,abc").unwrap_err();
        assert_eq!(err.to_string(), "2 行目を読めない");
        let src = err.source().unwrap();
        assert_eq!(src.to_string(), "金額が読めない: \"abc\"");
        assert_eq!(
            src.source().unwrap().to_string(),
            "invalid digit found in string"
        );
    }

    #[test]
    fn transparent_delegates_display() {
        let err = LedgerError::from(JournalError::Empty);
        assert_eq!(err.to_string(), "明細が 1 行も無い");
    }

    #[test]
    fn overflow() {
        let text = format!("借,a,{}\n借,b,1\n貸,c,1", u64::MAX);
        assert!(matches!(
            parse_journal(&text),
            Err(LedgerError::Journal(JournalError::Overflow))
        ));
    }
}
