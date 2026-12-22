# Bun — 道具を全部 1 つにまとめて速くする

> **位置**: ランタイム。Node.js との互換を保ちながら、速さと「1 つで済む」ことを追う。
> **前提ノート**: [TypeScript](01-typescript.md)（`ledger.ts`）→ [Node.js](10-nodejs.md)（`csv.ts` と `journals.csv` を使う）
> **注記**: 例文は未実行。Bun 1.5（2026 年 12 月公開）を想定。公開直後の版なので、新機能は特に公式ドキュメントで確かめること。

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
| 分類 | JS / TS ランタイム + パッケージ管理 + ビルド + テスト |
| 登場 | 2022 年に公開、1.0 は 2023 年。作者は Jarred Sumner |
| 中身 | JavaScriptCore（Safari の JS エンジン）。本体は Zig 言語で書かれて登場した |
| 運営 | 2025 年 12 月に Anthropic が買収。オープンソースのまま開発が続く |

特徴:

1. **1 つで済む**: `node` + `npm` + ビルドツール + テストランナーの役目を `bun` が持つ
2. **速さを最優先**: 起動、パッケージの導入、テストの実行など
3. **Node.js の置き換えを狙う**: `package.json` も `node_modules` もそのまま使う
4. **よく使う機能を内蔵**: SQLite などのデータベース接続、`.env` の読み込みなど

---

## 2. 変遷

### なぜ生まれたか

2020 年頃の JS 開発では、1 つのプロジェクトにこれだけの道具が必要だった。

```
実行: node    導入: npm / yarn    TS の変換: tsc / babel
結合: webpack    テスト: jest    監視: nodemon    環境変数: dotenv
```

それぞれに設定ファイルがあり、つなぎ合わせるだけで一苦労。しかも多くは JS 製で、同じソースを何度も読み直すため遅かった。作者は、自分の開発中の待ち時間の長さから Bun を作り始めた。

Deno と Bun は、どちらも Node.js への不満から生まれたが、答えが違う。

| | [Deno](11-deno.md) | Bun |
|---|---|---|
| 主な不満 | 設計（安全性・独自仕様） | 遅さ・道具の多さ |
| 最初の戦略 | 互換を捨ててやり直す → 後で互換に寄せる | 最初から Node.js 互換 |

### その後の流れ

| 時期 | 出来事 |
|---|---|
| 2022 | 公開版。速さで話題に |
| 2023 | 1.0 |
| 2024〜 | Windows 対応、Node.js 互換の向上、DB 接続の内蔵 |
| 2025 | Anthropic が買収 |
| 2026 | 1.5。型検査（`bun check`）と lint を内蔵し、機械語への事前コンパイル（`bun compile`）を追加 |

---

## 3. 文法

### Step 1: 基本のコマンド

```bash
bun init              # プロジェクトを作る
bun add zod           # 依存を追加（npm install zod に当たる）
bun install           # package.json のとおりに入れる
bun main.ts           # 実行。TypeScript も TSX もそのまま
bun --watch main.ts   # 保存のたびに再実行
bun test              # テスト
bun check             # 型の検査（tsc に当たる）
```

`bun main.ts` は型を取り除いて動かすだけで、検査はしない。検査は `bun check` か `tsc`。

### Step 2: ファイル

```ts
const file = Bun.file("journals.csv")     // この時点ではまだ読まない
await file.exists()
const text = await file.text()            // ここで読む
const data = await Bun.file("a.json").json()

await Bun.write("out.json", JSON.stringify(data))
```

`Bun.file` はブラウザの `File` / `Blob` と同じ形なので、`.text()` や `.json()` がそのまま使える。

### Step 3: HTTP サーバー

```ts
Bun.serve({
  port: 3000,
  routes: {
    "/health": new Response("OK"),
    "/journals/:id": (req) => Response.json({ id: req.params.id }),
  },
  fetch() {                                // どれにも合わなかったとき
    return new Response("Not Found", { status: 404 })
  },
})
```

URL の振り分けが内蔵されている。Node.js では [Express](20-express.md) などが受け持つ部分。

### Step 4: SQLite

```ts
import { Database } from "bun:sqlite"

const db = new Database("ledger.db")
db.run("CREATE TABLE IF NOT EXISTS memo (id INTEGER PRIMARY KEY, body TEXT NOT NULL)")
db.query("INSERT INTO memo (body) VALUES (?)").run("月次締め")
const rows = db.query("SELECT * FROM memo").all()
```

- `?` に値を渡す。**文字列をつなげて SQL を作らない**（SQL インジェクションを防ぐ）
- `await` が無い。手元のファイルを直接読む SQLite なので同期で十分、という設計

### Step 5: テスト

```ts
import { expect, test } from "bun:test"

test("足し算", () => {
  expect(1 + 2).toBe(3)
})
```

書き方は Jest と同じ形。

---

## 4. 会計の例

CSV を読み、SQLite に保存し、**試算表を SQL で作る**。`ledger.ts` の `trialBalance` と同じ答えになることを確かめる。

### 保存と集計: `db.ts`

```ts
import { Database } from "bun:sqlite"
import { ACCOUNTS, findErrors, type BalanceRow, type Journal } from "./ledger.ts"

export function openLedger(path = ":memory:") {
  const db = new Database(path)
  db.run("PRAGMA foreign_keys = ON")
  db.run(`CREATE TABLE IF NOT EXISTS account (
    code TEXT PRIMARY KEY,
    name TEXT NOT NULL
  )`)
  db.run(`CREATE TABLE IF NOT EXISTS journal (
    id   INTEGER PRIMARY KEY,
    date TEXT NOT NULL,
    memo TEXT NOT NULL
  )`)
  db.run(`CREATE TABLE IF NOT EXISTS line (
    journal_id INTEGER NOT NULL REFERENCES journal(id),
    code       TEXT    NOT NULL REFERENCES account(code),
    side       TEXT    NOT NULL CHECK (side IN ('debit', 'credit')),
    amount     INTEGER NOT NULL CHECK (amount > 0)
  )`)

  const addAccount = db.query("INSERT OR IGNORE INTO account (code, name) VALUES (?, ?)")
  for (const a of ACCOUNTS) addAccount.run(a.code, a.name)

  const addJournal = db.query("INSERT INTO journal (date, memo) VALUES (?, ?)")
  const addLine = db.query("INSERT INTO line (journal_id, code, side, amount) VALUES (?, ?, ?, ?)")

  /** 途中で失敗したら、仕訳も明細も全部なかったことにする */
  const save = db.transaction((journal: Journal) => {
    const errors = findErrors(journal)
    if (errors.length > 0) throw new Error(errors.join(" / "))
    const { lastInsertRowid } = addJournal.run(journal.date, journal.memo)
    for (const l of journal.lines) addLine.run(lastInsertRowid, l.code, l.side, l.amount)
  })

  const trialBalance = (): BalanceRow[] =>
    db
      .query(`
        SELECT a.code, a.name,
          CASE WHEN SUM(CASE l.side WHEN 'debit' THEN l.amount ELSE -l.amount END) >= 0
               THEN 'debit' ELSE 'credit' END AS side,
          ABS(SUM(CASE l.side WHEN 'debit' THEN l.amount ELSE -l.amount END)) AS amount
        FROM line l JOIN account a ON a.code = l.code
        GROUP BY a.code, a.name
        ORDER BY a.code
      `)
      .all() as BalanceRow[]

  return { save, trialBalance }
}
```

### 本体: `main.ts`

```ts
import { parseJournals } from "./csv.ts"
import { openLedger } from "./db.ts"
import { sumOf, yen } from "./ledger.ts"

const [path = "journals.csv"] = Bun.argv.slice(2)
const ledger = openLedger()

for (const j of parseJournals(await Bun.file(path).text())) ledger.save(j)

const rows = ledger.trialBalance()
console.table(rows)
console.log(`借方 ${yen(sumOf(rows, "debit"))} / 貸方 ${yen(sumOf(rows, "credit"))}`)
// 最後の行: 借方 550,000 / 貸方 550,000
```

### テスト: `db.test.ts`

```ts
import { expect, test } from "bun:test"
import { openLedger } from "./db.ts"
import { JOURNALS, toJournal, trialBalance } from "./ledger.ts"

test("SQL の試算表は、TypeScript で集計した試算表と一致する", () => {
  const ledger = openLedger()
  for (const j of JOURNALS) ledger.save(j)
  expect(ledger.trialBalance()).toEqual(trialBalance(JOURNALS))
})

test("貸借が合わない仕訳は保存されない", () => {
  const ledger = openLedger()
  const bad = toJournal({
    date: "2026-12-28", memo: "打ち間違い",
    debitCode: "100", debitAmount: 10_000, creditCode: "400", creditAmount: 1_000,
  })
  expect(() => ledger.save(bad)).toThrow("貸借が一致しません")
  expect(ledger.trialBalance()).toEqual([])
})
```

読みどころ:

- **トランザクション**: 借方だけ保存されて貸方が失敗する、という状態を作らない。複式簿記の「必ず両側を同時に書く」と同じ要求
- **検査が二重**: 金額が正であることは `findErrors` と `CHECK` の両方で守る。別のプログラムが直接 DB に書いても、`CHECK` は効く
- **貸借一致は `CHECK` では書けない**: 複数の行にまたがる条件だから。アプリ側で守っている
- 同じ計算を 2 通りで行い、突き合わせるテストは会計の検算と同じ発想

---

## 5. 比較と選びどころ

### ランタイムとして

| | [Node.js](10-nodejs.md) | [Deno](11-deno.md) | Bun |
|---|---|---|---|
| 一番の売り | 実績と互換性 | 安全性と標準 | 速さと一体感 |
| 権限の制限 | 既定では無し | 既定で全部禁止 | 既定では無し |
| SQLite | `node:sqlite` | `node:sqlite` 互換 | `bun:sqlite` |
| JS エンジン | V8 | V8 | JavaScriptCore |

Node.js の `node:sqlite` にも、26 系のドキュメントでは同じ `Database` という名前のクラスがある（以前の版では `DatabaseSync`）。使い方は `exec` や `prepare` で、`bun:sqlite` とは少し違う。

速さの比較は、多くが開発元によるもの。自分の用途で測ると、DB や通信の待ち時間が大半で、差が出ないことも多い。

### 基本の流れ 4 本との関係

- [TypeScript](01-typescript.md): 実行も検査も内蔵
- [React](02-react.md): TSX をそのまま扱え、画面のビルドもできる
- [Next.js](03-nextjs.md): パッケージの導入やスクリプトの実行に使える。**道具としてだけ Bun を使い、本番は Node.js** という組み合わせもよくある

### 選ばれる場面 / 選ばれない場面

- **向く**: 新しい小〜中規模のプロジェクト、CI の時間を縮めたいとき、1 つの実行ファイルで配りたいコマンド
- **向かない**: Node.js の細かい挙動に依存した大きな既存システム、枯れた技術だけで組みたいとき

---

## 6. 理解度チェック

1. Bun が 1 つで置き換えようとしている道具を 4 つ挙げよ。
2. Deno と Bun の「Node.js への不満」はどう違ったか。
3. `db.transaction` を使わないと、どんな壊れたデータが残りうるか。
4. 貸借一致の条件を、`line` 表の `CHECK` 制約に書けないのはなぜか。
5. SQL を文字列の連結で作ると何が危険か。
6. `bun main.ts` がエラーなく動けば、型も正しいと言えるか。

### Rust ではどうか

「実行・依存の管理・テスト・検査が 1 つのコマンド」は、Rust の利用者にとっては `cargo` で当たり前のもの。JS の世界は道具が別々に育ったため、Bun や Deno がまとめ直している。トランザクションも、Rust のライブラリでは「確定せずに破棄されたら自動で取り消す」のように、`Drop` を使って表すことが多い（[`rust-smart-pointers.md`](../../rust/notes/rust-smart-pointers.md)）。
