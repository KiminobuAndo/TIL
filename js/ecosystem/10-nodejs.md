# Node.js — JS をブラウザの外で動かす

> **位置**: ランタイム（実行環境）。言語は JS のまま、使える道具（ファイル・通信・プロセス）が増える。S2（イベントループ）と P3（非同期）の実践の場。
> **前提ノート**: [JavaScript](00-javascript.md) → [TypeScript](01-typescript.md)（`ledger.ts` を使う）
> **注記**: 例文は未実行。Node.js 26（2026 年 12 月時点の LTS）を想定。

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
| 分類 | JS ランタイム |
| 登場 | 2009 年、Ryan Dahl |
| 中身 | V8（Chrome の JS エンジン）+ libuv（非同期 I/O）+ 標準ライブラリ |
| 付属 | npm（世界最大級のパッケージ置き場につながる道具） |

特徴:

1. **ブロックしない I/O**: 1 つのスレッドで、多くの接続の「待ち」を同時に抱えられる
2. **ブラウザの機能はない**: `document` や `window` がない。代わりに `node:fs` などがある
3. **パッケージの多さ**: この後のほぼすべての技術が npm で配られ、開発の道具も Node.js の上で動く

「ブラウザの JS」と「Node.js の JS」は、言語（ECMAScript）が共通で、周りの道具が違う。

| | ブラウザ | Node.js |
|---|---|---|
| 画面 | `document`、イベント | なし |
| ファイル | 利用者が選んだものだけ | 自由に読み書き |
| 通信 | `fetch`（送る側） | `fetch` + サーバーとして待ち受け |
| 全体を指す名前 | `window` / `globalThis` | `globalThis` |

---

## 2. 変遷

### なぜ生まれたか

2009 年当時のサーバーは、接続 1 つにスレッドを 1 つ割り当てるのが主流だった。スレッドは DB やファイルの応答を**待っているだけ**でもメモリを使うので、同時接続が増えると行き詰まる（C10K 問題）。

Ryan Dahl は「待つ間に別の仕事をする」方式を基本にしたかった。JS が選ばれたのは、

- もともと「イベントが起きたら呼ばれる」書き方の言語だった
- サーバー用の標準ライブラリが無く、**すべての I/O を最初から非同期で設計できた**
- V8 が登場して速くなっていた

という理由による。結果として「画面もサーバーも同じ言語」という利点も生まれた。

### その後の流れ

| 時期 | 出来事 |
|---|---|
| 2010 | npm、[Express](20-express.md) が登場し、普及が始まる |
| 2014〜15 | 開発の進め方への不満から io.js に分裂し、翌年に合流。以後は財団が運営 |
| 2017 | `async` / `await` が使えるように。コールバック地獄が解消へ |
| 2019〜 | ES Modules に対応。CommonJS との併存が続く |
| 2022〜 | `fetch`・テストランナー・`--watch` など、外部の道具に頼っていたものを内蔵 |
| 2025 | `.ts` を型を消して直接実行する機能が既定で有効になり、安定版に |
| 2026 | 26 が奇数・偶数方式の最後。27 からは年 1 回のメジャー版がすべて LTS になる予定 |

近年の機能追加は、[Deno](11-deno.md) と [Bun](12-bun.md) が「最初から入っている」と示したものが多い。競争が Node.js を良くしている。

---

## 3. 文法

言語は JS なので、新しく覚えるのは**標準モジュールとプロジェクトの作り方**。

### Step 1: `package.json` とモジュール

```json
{
  "name": "bookkeeping",
  "type": "module",
  "scripts": {
    "start": "node main.ts",
    "test": "node --test"
  }
}
```

`"type": "module"` で `import` / `export`（ESM）を使う。無いときの `.js` は、古い方式の CommonJS（`require` / `module.exports`）として扱われるのが基本。

```js
const fs = require("node:fs")          // CommonJS: 古いコードで見かける
import fs from "node:fs"               // ESM: 今から書くならこちら
```

`node:` は標準モジュールの目印。同じ名前の npm パッケージと取り違えない。

### Step 2: TypeScript をそのまま動かす

```bash
node main.ts          # 型を空白に置き換えて実行する。型の検査はしない
npx tsc --noEmit      # 検査は別に行う（typescript を npm で入れておく）
```

- `import` には拡張子を書く: `import { yen } from "./ledger.ts"`
- 型だけの import には `type` を付ける: `import type { Journal } from "./ledger.ts"`
- `enum` のように、型を消すだけでは JS にならない構文は使えない
- `tsconfig.json` の設定は実行時には読まれない

### Step 3: ファイルを読む

```ts
import { readFile } from "node:fs/promises"

const text = await readFile("journals.csv", "utf8")   // "utf8" を忘れると Buffer（バイト列）が返る
```

相対パスは**コマンドを実行した場所**が基準で、ファイルのある場所ではない。ファイル基準にするには:

```ts
const url = new URL("./journals.csv", import.meta.url)
const text = await readFile(url, "utf8")
```

### Step 4: 引数・環境変数・終了コード

```ts
const [path = "journals.csv"] = process.argv.slice(2)   // node main.ts a.csv → "a.csv"
const port = Number(process.env.PORT ?? 3000)            // 環境変数は必ず文字列
process.exitCode = 1                                      // 失敗を呼び出し元に伝える
```

### Step 5: HTTP サーバー

```ts
import { createServer } from "node:http"

createServer((req, res) => {
  res.setHeader("Content-Type", "application/json; charset=utf-8")
  res.end(JSON.stringify({ method: req.method, url: req.url }))
}).listen(3000)
```

これだけで動くが、URL ごとの振り分けや本文の読み取りは自分で書く。その面倒を引き受けるのが [Express](20-express.md) などのフレームワーク。

### Step 6: イベントループを止めない

```ts
import { readFileSync } from "node:fs"
readFileSync("huge.csv")     // ✗ サーバーでは、読み終わるまで全員の処理が止まる
await readFile("huge.csv")   // ○ 待つ間、他のリクエストを処理できる
```

起動時に 1 回だけ、あるいは単独で動くコマンドなら `Sync` でも問題ない。重い**計算**は `await` を付けても止まる。その場合は `worker_threads` に分ける。

---

## 4. 会計の例

仕訳の CSV を読み、試算表を出すコマンドを作る。

### 入力: `journals.csv`

```csv
id,date,memo,code,side,amount
1,2026-12-01,元入れ,110,debit,500000
1,2026-12-01,元入れ,300,credit,500000
2,2026-12-05,現金売上,100,debit,30000
2,2026-12-05,現金売上,400,credit,30000
3,2026-12-25,家賃（4 分の 1 は未払い）,510,debit,80000
3,2026-12-25,家賃（4 分の 1 は未払い）,110,credit,60000
3,2026-12-25,家賃（4 分の 1 は未払い）,200,credit,20000
```

1 行が 1 明細。同じ `id` の行をまとめると 1 つの仕訳になる。

### 読み取り: `csv.ts`

ランタイムに依存しない部品として分ける。[Deno](11-deno.md) と [Bun](12-bun.md) のノートでも**このまま使う**。

```ts
import type { Journal } from "./ledger.ts"

export function parseJournals(text: string): Journal[] {
  const [, ...rows] = text.trim().split(/\r?\n/)          // 見出しを捨てる
  const journals = new Map<string, Journal>()

  rows.forEach((row, i) => {
    const cells = row.split(",")
    const [id, date, memo, code, side, amount] = cells
    if (cells.length !== 6 || (side !== "debit" && side !== "credit")) {
      throw new Error(`${i + 2} 行目を読めません: ${row}`)   // 見出しがあるので +2
    }
    const journal = journals.get(id) ?? { date, memo, lines: [] }
    journal.lines.push({ code, side, amount: Number(amount) })
    journals.set(id, journal)
  })
  return [...journals.values()]
}
```

`side` を調べた後なので、型は `string` から `"debit" | "credit"` に狭まっている。数字でない金額は `Number` が `NaN` を返し、次の `findErrors` が見つける。

> 摘要に `,` や改行が入る CSV はこの方法では読めない。実務では CSV 用のライブラリを使う。

### 本体: `main.ts`

```ts
import { readFile } from "node:fs/promises"
import { parseJournals } from "./csv.ts"
import { findErrors, sumOf, trialBalance, yen } from "./ledger.ts"

const [path = "journals.csv"] = process.argv.slice(2)

try {
  const journals = parseJournals(await readFile(path, "utf8"))

  for (const j of journals) {
    const errors = findErrors(j)
    if (errors.length > 0) throw new Error(`${j.date} ${j.memo}: ${errors.join(" / ")}`)
  }

  const rows = trialBalance(journals)
  console.table(rows)
  console.log(`借方 ${yen(sumOf(rows, "debit"))} / 貸方 ${yen(sumOf(rows, "credit"))}`)
} catch (e) {
  console.error(e instanceof Error ? e.message : e)
  process.exitCode = 1
}
```

`node main.ts journals.csv` を実行すると、最後の行は `借方 550,000 / 貸方 550,000` になる。

### テスト: `ledger.test.ts`

```ts
import assert from "node:assert/strict"
import { test } from "node:test"
import { JOURNALS, findErrors, sumOf, toJournal, trialBalance } from "./ledger.ts"

test("試算表の借方合計と貸方合計は一致する", () => {
  const rows = trialBalance(JOURNALS)
  assert.equal(sumOf(rows, "debit"), 550_000)
  assert.equal(sumOf(rows, "credit"), 550_000)
})

test("貸借が合わない仕訳は 1 件のエラーになる", () => {
  const bad = toJournal({
    date: "2026-12-28", memo: "打ち間違い",
    debitCode: "100", debitAmount: 10_000, creditCode: "400", creditAmount: 1_000,
  })
  assert.equal(findErrors(bad).length, 1)
})
```

`node --test` が、名前が `.test.ts` で終わるファイルなどを探して実行する。外部のライブラリは要らない。

---

## 5. 比較と選びどころ

### ランタイム 3 つ

| | Node.js | [Deno](11-deno.md) | [Bun](12-bun.md) |
|---|---|---|---|
| 登場 | 2009 | 2018（1.0 は 2020） | 2022（1.0 は 2023） |
| JS エンジン | V8 | V8 | JavaScriptCore（Safari と同じ） |
| TypeScript | 型を消して実行 | そのまま実行、検査も内蔵 | そのまま実行、検査も内蔵 |
| 権限 | 既定で何でもできる | 既定で何もできない | 既定で何でもできる |
| 付属の道具 | npm、テスト | 整形・lint・テスト・検査など | パッケージ管理・ビルド・テストなど |
| 強み | 実績・互換性・情報量 | 安全性・Web 標準 | 速さ・一体感 |

### 基本の流れ 4 本との関係

- [TypeScript](01-typescript.md): 検査の `tsc` は npm で入れる。実行は Node.js が型を消して行う
- [React](02-react.md): 開発サーバーやビルド（Vite など）が Node.js の上で動く。できたものはブラウザで動く
- [Next.js](03-nextjs.md): サーバーコンポーネントや Server Actions が動く場所が Node.js

### 選ばれる場面 / 選ばれない場面

- **向く**: 迷ったらこれ。長く使う業務システム、対応ライブラリの多さが要るとき
- **向かない**: 長い計算が中心の処理（Rust・Go・Java など）、信用できないコードを権限を絞って動かしたいとき（Deno）

---

## 6. 理解度チェック

1. Node.js が 1 つのスレッドで多くの接続を扱えるのはなぜか。逆に苦手な処理は何か。
2. `document.querySelector` が Node.js で動かないのはなぜか。
3. `node main.ts` がエラーなく動いたとき、型も正しいと言えるか。
4. `readFile` で `"utf8"` を書き忘れると、`parseJournals` で何が起きるか。
5. CSV の金額が `12x` だった場合、この例ではどの段階で、どんなエラーになるか。
6. `parseJournals` を `main.ts` に直接書かず、`csv.ts` に分けた利点を 2 つ挙げよ。

### Rust ではどうか

Rust の非同期は言語が `async` / `await` を用意し、実行の仕組み（tokio など）はライブラリとして選ぶ。Node.js はイベントループが最初から組み込まれている。また、Rust は複数のスレッドで本当に並列に計算でき、データ競合はコンパイラが防ぐ（[`rust-async.md`](../../rust/notes/rust-async.md)、[`rust-concurrency.md`](../../rust/notes/rust-concurrency.md)）。
