# TypeScript — JS に「実行前の検査」を足す

> **位置**: L1（値と型）を大きく広げた言語。実行時の挙動は JS と同じ。
> **前提ノート**: [JavaScript](00-javascript.md)
> **注記**: 例文は未実行。TypeScript 7 系（2026 年 12 月時点の最新は 7.1）を想定。4 章の `ledger.ts` は**以後のすべてのノートで使う**。

---

## 目次

1. [何者か](#1-何者か)
2. [変遷](#2-変遷)
3. [文法](#3-文法)
4. [会計の例](#4-会計の例)
5. [比較と選びどころ](#5-比較と選びどころ)
6. [理解度チェック](#6-理解度チェック)

---

## 1. 何者か

| 項目 | 内容 |
|---|---|
| 分類 | JS に型の構文を足した言語（JS の上位互換） |
| 登場 | 2012 年、Microsoft。設計の中心は C# と同じ Anders Hejlsberg |
| 仕事 | ①型を検査する　②型を消して JS にする |
| 実行時 | 型は残らない。動くのはただの JS |

```
ledger.ts ──（型を検査）──▶ エラーがあれば報告
    │
    └────（型を消す）────▶ ledger.js ──▶ ブラウザ / Node.js で実行
```

特徴:

1. **構造で判断する**: 名前ではなく「形」が合っていれば同じ型とみなす（構造的部分型）
2. **推論が強い**: 引数と、公開する関数の戻り値くらいに書けば、残りは推論される
3. **少しずつ導入できる**: 正しい JS はほぼそのまま TS として読める
4. **実行時には守ってくれない**: 外から来たデータ（API、CSV、フォーム）は型を書いても検査されない

4 つ目が最も誤解されやすい。Step 6 で扱う。

---

## 2. 変遷

### なぜ生まれたか

2010 年頃、Gmail や Google Maps のような大きな Web アプリが JS で書かれるようになった。しかし JS には次の問題があった。

- 関数に何を渡せばよいか、中を読まないと分からない
- 名前を 1 つ変えると、どこが壊れるか分からない
- エディタが補完できない

Google の Closure Compiler や Dart、コミュニティの CoffeeScript など、多くの試みがあった。TypeScript が残った大きな理由は、**JS を置き換えず、JS に足した**こと。既存のコードもライブラリもそのまま使えた。

### その後の流れ

| 時期 | 出来事 |
|---|---|
| 2012 | 公開 |
| 2016 | Angular（2 以降）が TypeScript を標準に採用し、広まるきっかけになる |
| 2017〜 | React・Vue などでも TypeScript が一般的に |
| 2023〜 | Node.js などが「型を消すだけ」で `.ts` を直接実行する方向へ |
| 2026 | **7.0**: コンパイラを Go で書き直し、公式発表では約 10 倍高速に |

7.0 で変わったのは主に**速さ**で、言語としての書き方は同じ。設定の既定値や古い機能の整理は、その前の 6.0 で行われている。

---

## 3. 文法

### Step 1: 型注釈と推論

```ts
const memo = "現金売上"                       // 推論される。書かなくてよい
let total: number = 0                        // 書くとこう。これも推論で足りる

function withTax(amount: number, ratePercent: number): number {
  return amount + Math.floor((amount * ratePercent) / 100)
}

withTax("1000", 10)
// error TS2345: 型 string は型 number の引数に割り当てられない
```

JS なら `"1000"` は `"1000" + 100` → `"1000100"` と文字列連結になり、間違った金額のまま進む。

### Step 2: オブジェクトの型

```ts
interface Line {
  code: string
  side: "debit" | "credit"
  amount: number
}

interface Journal {
  readonly date: string    // 作った後は変えられない
  memo: string
  lines: Line[]
  approvedBy?: string      // 無くてもよい → 型は string | undefined
}
```

`interface` と `type` はどちらでもオブジェクトの形を書ける。このノートでは、オブジェクトは `interface`、それ以外（ユニオンなど）は `type` とする。

### Step 3: リテラル型とユニオン型

TypeScript らしさの中心。「この値のどれか」を型にする。

```ts
type Side = "debit" | "credit"
type AccountType = "asset" | "liability" | "equity" | "revenue" | "expense"

const s: Side = "debt"
// error TS2322: "debt" は型 Side に割り当てられない
```

### Step 4: 絞り込みと網羅性の検査

`if` や `switch` で調べると、その中では型が狭まる。

```ts
/** その科目が増えるとき、借方と貸方のどちらに書くか */
function normalSide(type: AccountType): Side {
  switch (type) {
    case "asset":
    case "expense":
      return "debit"
    case "liability":
    case "equity":
    case "revenue":
      return "credit"
    default: {
      const unreachable: never = type   // 区分を足して case を忘れると、ここがエラーになる
      return unreachable
    }
  }
}
```

形の違うデータは、目印のプロパティを付けたユニオンで表す（判別可能なユニオン）。

```ts
type Result<T> =
  | { ok: true; value: T }
  | { ok: false; errors: string[] }

function show(r: Result<Journal>) {
  if (r.ok) console.log(r.value.memo)   // ここでは value がある
  else console.log(r.errors)            // ここでは errors がある
}
```

### Step 5: ジェネリクスと、型から型を作る

```ts
function groupBy<T>(items: readonly T[], keyOf: (item: T) => string): Map<string, T[]> {
  const groups = new Map<string, T[]>()
  for (const item of items) {
    const key = keyOf(item)
    groups.set(key, [...(groups.get(key) ?? []), item])
  }
  return groups
}

type JournalHeader = Omit<Journal, "lines">     // 明細を除いた型
type Draft = Partial<Journal>                   // 全部が省略可能（入力途中の仕訳）
type NamesByCode = Record<string, string>       // コード → 名前
```

`T` は「呼ぶときに決まる型」。`groupBy(lines, (l) => l.code)` なら `T` は `Line` になる。

### Step 6: 外から来た値は `unknown` で受ける

```ts
const data = JSON.parse(text) as Journal   // 危険: 「Journal だと思って」と言っているだけ
```

`as` は検査ではなく**宣言**。中身が違っても何も起きず、離れた場所で壊れる。まず `unknown` で受けて調べる。

```ts
function isLine(v: unknown): v is Line {
  if (typeof v !== "object" || v === null) return false
  const l = v as Record<string, unknown>
  return (
    typeof l.code === "string" &&
    (l.side === "debit" || l.side === "credit") &&
    typeof l.amount === "number"
  )
}
```

`v is Line` は「true を返したら `Line` とみなしてよい」という印（型ガード）。実務では手で書かず、[Zod](20-express.md#4-会計の例) のようなライブラリに任せることが多い。

---

## 4. 会計の例

**以後のノートはこのファイルを `import` する。** `ledger.ts` として保存する。

```ts
export type Side = "debit" | "credit"
export type AccountType = "asset" | "liability" | "equity" | "revenue" | "expense"

export interface Account {
  code: string
  name: string
  type: AccountType
}
export interface Line {
  code: string
  side: Side
  amount: number
}
export interface Journal {
  date: string
  memo: string
  lines: Line[]
}
export interface BalanceRow {
  code: string
  name: string
  side: Side
  amount: number
}

export const ACCOUNTS: readonly Account[] = [
  { code: "100", name: "現金", type: "asset" },
  { code: "110", name: "普通預金", type: "asset" },
  { code: "200", name: "未払金", type: "liability" },
  { code: "300", name: "資本金", type: "equity" },
  { code: "400", name: "売上", type: "revenue" },
  { code: "510", name: "支払家賃", type: "expense" },
]

const debit = (code: string, amount: number): Line => ({ code, side: "debit", amount })
const credit = (code: string, amount: number): Line => ({ code, side: "credit", amount })

export const JOURNALS: readonly Journal[] = [
  { date: "2026-12-01", memo: "元入れ", lines: [debit("110", 500_000), credit("300", 500_000)] },
  { date: "2026-12-05", memo: "現金売上", lines: [debit("100", 30_000), credit("400", 30_000)] },
  {
    date: "2026-12-25",
    memo: "家賃（4 分の 1 は未払い）",
    lines: [debit("510", 80_000), credit("110", 60_000), credit("200", 20_000)],
  },
]

export const yen = (n: number): string => n.toLocaleString("ja-JP")

export const sumOf = (rows: readonly { side: Side; amount: number }[], side: Side): number =>
  rows.filter((r) => r.side === side).reduce((sum, r) => sum + r.amount, 0)

/** 業務ルールに反する点を返す。空なら正しい仕訳 */
export function findErrors(journal: Journal): string[] {
  const errors: string[] = []
  for (const { code, side, amount } of journal.lines) {
    if (!ACCOUNTS.some((a) => a.code === code)) errors.push(`勘定科目がありません: ${code}`)
    if (!Number.isSafeInteger(amount) || amount <= 0) {
      errors.push(`${side === "debit" ? "借方" : "貸方"} ${code}: 金額は 1 以上の整数にしてください（${amount}）`)
    }
  }
  const d = sumOf(journal.lines, "debit")
  const c = sumOf(journal.lines, "credit")
  if (d !== c) errors.push(`貸借が一致しません（借方 ${yen(d)}円 / 貸方 ${yen(c)}円）`)
  return errors
}

export function trialBalance(journals: readonly Journal[]): BalanceRow[] {
  const balance = new Map<string, number>()
  for (const { code, side, amount } of journals.flatMap((j) => j.lines)) {
    const signed = side === "debit" ? amount : -amount
    balance.set(code, (balance.get(code) ?? 0) + signed)
  }
  return ACCOUNTS.filter((a) => balance.has(a.code)).map((a): BalanceRow => {
    const n = balance.get(a.code) ?? 0
    return { code: a.code, name: a.name, side: n >= 0 ? "debit" : "credit", amount: Math.abs(n) }
  })
}

/** 画面のフォーム用。借方 1 行・貸方 1 行だけの簡単な仕訳 */
export interface SimpleEntry {
  date: string
  memo: string
  debitCode: string
  debitAmount: number
  creditCode: string
  creditAmount: number
}

export const EMPTY_ENTRY: Readonly<SimpleEntry> = {
  date: "2026-12-28",
  memo: "",
  debitCode: "100",
  debitAmount: 0,
  creditCode: "400",
  creditAmount: 0,
}

export const toJournal = (e: SimpleEntry): Journal => ({
  date: e.date,
  memo: e.memo,
  lines: [debit(e.debitCode, e.debitAmount), credit(e.creditCode, e.creditAmount)],
})
```

使う側:

```ts
import { JOURNALS, findErrors, sumOf, toJournal, trialBalance, yen } from "./ledger.ts"

const bad = toJournal({
  date: "2026-12-28", memo: "現金売上（打ち間違い）",
  debitCode: "100", debitAmount: 10_000,
  creditCode: "400", creditAmount: 1_000,
})
console.log(findErrors(bad))   // ["貸借が一致しません（借方 10,000円 / 貸方 1,000円）"]

const rows = trialBalance(JOURNALS)
console.log(yen(sumOf(rows, "debit")), yen(sumOf(rows, "credit")))   // 550,000 550,000
```

読みどころ:

- **`sumOf` の引数**は `Line[]` ではなく「`side` と `amount` を持つものの配列」。構造で判断するので、`Line[]` も `BalanceRow[]` も渡せる
- **型で守れること**: 借方・貸方の綴り、必須項目の抜け、金額に文字列を入れること
- **型で守れないこと**: 貸借の一致、金額が正の整数であること。これは `findErrors` で実行時に調べる。**型があっても業務ルールの検査は要る**
- `enum` を使っていない。Node.js の型を消すだけの実行では、`enum` のように JS のコードを生み出す構文は動かないため

---

## 5. 比較と選びどころ

### 前後の技術と

| | JavaScript | TypeScript | [React](02-react.md) |
|---|---|---|---|
| 種類 | 言語 | 言語の拡張 | ライブラリ |
| 解決すること | ページを動かす | 間違いを実行前に見つける | 画面の更新を任せる |
| 実行時に残るか | 残る | 型は消える | 残る |

### `.ts` を動かす方法

| 方法 | 型の検査 | 特徴 |
|---|---|---|
| `tsc` で JS にする | する | 基本の形。CI では `tsc --noEmit` で検査だけ行うことも多い |
| [Node.js](10-nodejs.md) で直接 | しない | 型を消すだけ。`tsconfig.json` は読まない |
| [Deno](11-deno.md) / [Bun](12-bun.md) で直接 | 実行時は既定でしない | 検査は別コマンド |
| Vite などのビルドツール | しない | 検査は `tsc` に任せる |

「動いた = 型が正しい」ではない。検査は別に走らせる。

### 選ばれる場面 / 選ばれない場面

- **向く**: 複数人・長期の開発、公開ライブラリ、データの形が複雑な業務アプリ（会計はまさにこれ）
- **向かない**: 使い捨ての短いスクリプト。型だけ書いて `any` や `as` で逃げるなら、利点はほぼ無い

---

## 6. 理解度チェック

1. TypeScript の型は実行時にどうなるか。そこから、API の応答を `as Journal` とするのが危険な理由を説明せよ。
2. `type Side = "debit" | "credit"` と `type Side = string` で、見つけられる間違いはどう違うか。
3. `AccountType` に `"contra"` を足して `normalSide` を直し忘れると、どの行がエラーになるか。
4. 貸借の一致を TypeScript の型だけで保証できないのはなぜか。
5. `sumOf` に `Line[]` と `BalanceRow[]` の両方を渡せるのはなぜか。
6. `any` と `unknown` の違いは何か。

### Rust ではどうか

判別可能なユニオンは Rust の `enum` に、`default` の `never` による検査は `match` の網羅性検査に当たる（Rust では何も書かなくても検査される）。大きな違いは 2 つ。Rust は名前で型を区別する（形が同じでも別の型）こと、そして型を最適化にも使うこと。`Journal::new` が `Result` を返す形にすれば「存在する仕訳は必ず貸借一致」まで保証できる（[`rust-error-handling.md`](../../rust/notes/rust-error-handling.md)）。
