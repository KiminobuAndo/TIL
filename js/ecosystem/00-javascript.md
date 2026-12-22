# JavaScript — すべての土台

> **位置**: 言語そのもの（L0〜L7、P1〜P3、S1〜S5 のすべて）。このノートでは会計の処理を 1 本書き切るのに必要な範囲だけを通して見る。
> **前提ノート**: 変わった挙動の詳細は [`js-unique-features.md`](../js-syntax/js-unique-features.md)、実務での書き方は [`js-modern-practice.md`](../js-syntax/js-modern-practice.md)。
> **注記**: 例文は未実行。結果は ECMAScript の仕様どおりの値（Node.js 26 / 現行ブラウザ想定）。題材の説明は [README](README.md#共通の題材)。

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
| 分類 | プログラミング言語（仕様の名前は ECMAScript） |
| 登場 | 1995 年。Netscape の Brendan Eich が短期間で設計 |
| 動く場所 | すべてのブラウザ、Node.js / Deno / Bun |
| 仕様の更新 | 2015 年以降は毎年（ES2015, ES2016, …） |

特徴は 4 つ。

1. **動的型付け**: 変数に型はなく、値に型がある。実行するまで間違いに気づけない
2. **関数が値**: 関数を変数に入れたり、引数で渡したりできる（P2 の土台）
3. **プロトタイプ継承**: `class` はあるが、中身はオブジェクト同士のつながり（S1）
4. **シングルスレッド + イベントループ**: 待ち時間のある処理を、止まらずに順番待ちさせる（S2）

ブラウザが直接実行できる言語は、事実上 JS だけ（WebAssembly は別の仕組み）。だからこの後の TypeScript も React も Vue も、**最後は JS になって動く**。

---

## 2. 変遷

### なぜ生まれたか

1995 年の Web ページは、表示したら動かない「紙」だった。入力の間違いを確かめるだけでもサーバーに送る必要があった。「ページの中でちょっと動かす」ために作られたのが JS。

### その後の流れ

| 時期 | 出来事 | 解決したこと / 残った問題 |
|---|---|---|
| 1995 | 誕生 | ページが動く。ただしブラウザごとに挙動が違う |
| 1997 | ECMAScript として標準化 | 仕様は 1 つに。実装の差は残る |
| 2005 頃 | Ajax の普及 | ページを再読み込みせずにデータを取れる → DOM 操作が増えて大変に |
| 2006 | [jQuery](30-jquery.md) | ブラウザの差を隠す |
| 2009 | ES5、[Node.js](10-nodejs.md) | `strict` モード・`map` / `filter`。サーバーでも動く |
| 2015 | **ES2015（ES6）** | `let` / `const`・アロー関数・`class`・`Promise`・モジュール。今の JS の形がほぼ揃う |
| 2017 | `async` / `await` | 非同期が上から下に読める |
| 2020 | `?.` / `??` / `BigInt` | 「無い」値の扱いが安全に |
| 2023 | `toSorted` など | 元の配列を壊さない並べ替え |

大事なのは「**古い書き方が消えない**」こと。過去のサイトを壊さないため、`var` も `==` も残ったまま新しい書き方が足されてきた。だから新旧の見分けが必要になる。

### 残った問題 → 次の技術へ

- 実行するまで間違いに気づけない → [TypeScript](01-typescript.md)
- データが変わるたびに DOM を手で直すのが大変 → [React](02-react.md)

---

## 3. 文法

仕訳を扱うのに必要な構文を、6 つの Step で見る。

### Step 1: 変数と値

```js
const memo = "現金売上"      // 再代入しない。まずこれを使う
let total = 0                // 後で変わるものだけ let
total += 30000

const amount = 30_000        // 桁区切り。値は 30000
const message = `${memo}: ${amount.toLocaleString("ja-JP")}円`
// "現金売上: 30,000円"
```

- `const` は「再代入できない」だけで、中身の変更は止めない（Step 2）
- バッククォートの文字列（テンプレートリテラル）は `${ }` に式を書ける

**金額は整数で持つ**。`number` は 2 進の小数なので、0.1 のような値を正確に表せない。

```js
0.1 + 0.2                    // 0.30000000000000004
Math.floor(19.99 * 100)      // 1998  ← 19.99 * 100 が 1998.9999999999998 になるため
Math.floor(1999 * 110 / 100) // 2198  ← 整数で掛けてから割り、端数の処理を明示する
```

### Step 2: オブジェクトと配列

仕訳 1 件は「オブジェクトの中に、明細の配列がある」形になる。

```js
const journal = {
  date: "2026-12-05",
  memo: "現金売上",
  lines: [
    { code: "100", side: "debit", amount: 30_000 },   // 借方
    { code: "400", side: "credit", amount: 30_000 },  // 貸方
  ],
}

journal.lines[0].amount      // 30000
journal.approvedBy           // undefined ← 無いプロパティを読んでもエラーにならない
journal.approver?.name       // undefined ← ?. は途中が無ければそこで止まる
```

### Step 3: 分割代入とスプレッド

```js
const { date, lines } = journal            // 必要なものだけ取り出す
const [first, ...rest] = lines             // 先頭と残り

const copy = { ...journal, memo: "訂正" }  // 一部だけ変えた新しいオブジェクト
copy.lines === journal.lines               // true ← 中の配列は共有（浅いコピー）
```

スプレッドは 1 段しかコピーしない。`copy.lines.push(...)` とすると元の仕訳も変わる。中まで複製するなら `structuredClone(journal)`。

### Step 4: 関数と配列メソッド

`for` で書く集計は、`filter`（絞る）→ `map`（変える）→ `reduce`（まとめる）に分けられる。

```js
// ループ版
function debitTotalLoop(lines) {
  let sum = 0
  for (const line of lines) {
    if (line.side === "debit") sum += line.amount
  }
  return sum
}

// 関数型の書き方
const sumOf = (lines, side) =>
  lines
    .filter((l) => l.side === side)
    .reduce((sum, l) => sum + l.amount, 0)
```

- `(l) => l.side === side` がアロー関数。`{ }` を書かなければ、式の値がそのまま戻り値になる
- `reduce` の最後の `0` は初期値。省くと空の配列でエラーになる

### Step 5: 例外と `class`

```js
class JournalError extends Error {
  constructor(errors) {
    super(errors.join(" / "))
    this.name = "JournalError"
    this.errors = errors
  }
}

try {
  throw new JournalError(["貸借が一致しません"])
} catch (e) {
  if (e instanceof JournalError) console.error(e.errors)
  else throw e               // 知らないエラーは握りつぶさず投げ直す
}
```

### Step 6: モジュールと非同期

```js
// ledger.js
export const yen = (n) => n.toLocaleString("ja-JP")

// main.js
import { yen } from "./ledger.js"

const res = await fetch("/api/journals")   // 届くまで待つ（その間、他の処理は動ける）
if (!res.ok) throw new Error(`HTTP ${res.status}`)
const journals = await res.json()
```

`fetch` は 404 や 500 でも**例外を投げない**。`res.ok` を見るのは呼ぶ側の責任。

---

## 4. 会計の例

仕訳の検証 → 試算表までを 1 ファイルで書く。`ledger.js` として保存し、`node ledger.js` で動かす想定（`package.json` に `"type": "module"` があるか、拡張子を `.mjs` にする）。

```js
const ACCOUNTS = [
  { code: "100", name: "現金" },
  { code: "110", name: "普通預金" },
  { code: "200", name: "未払金" },
  { code: "300", name: "資本金" },
  { code: "400", name: "売上" },
  { code: "510", name: "支払家賃" },
]

const debit = (code, amount) => ({ code, side: "debit", amount })
const credit = (code, amount) => ({ code, side: "credit", amount })

const JOURNALS = [
  { date: "2026-12-01", memo: "元入れ", lines: [debit("110", 500_000), credit("300", 500_000)] },
  { date: "2026-12-05", memo: "現金売上", lines: [debit("100", 30_000), credit("400", 30_000)] },
  {
    date: "2026-12-25",
    memo: "家賃（4 分の 1 は未払い）",
    lines: [debit("510", 80_000), credit("110", 60_000), credit("200", 20_000)],
  },
]
const BAD_JOURNAL = {
  date: "2026-12-28",
  memo: "現金売上（打ち間違い）",
  lines: [debit("100", 10_000), credit("400", 1_000)],
}

const yen = (n) => n.toLocaleString("ja-JP")
const sumOf = (lines, side) =>
  lines.filter((l) => l.side === side).reduce((sum, l) => sum + l.amount, 0)

/** 問題点を文字列の配列で返す。空なら正しい仕訳 */
function findErrors({ lines }) {
  const errors = []
  for (const { code, side, amount } of lines) {
    if (!ACCOUNTS.some((a) => a.code === code)) errors.push(`勘定科目がありません: ${code}`)
    if (!Number.isSafeInteger(amount) || amount <= 0) {
      errors.push(`${side === "debit" ? "借方" : "貸方"} ${code}: 金額は 1 以上の整数にしてください（${amount}）`)
    }
  }
  const d = sumOf(lines, "debit")
  const c = sumOf(lines, "credit")
  if (d !== c) errors.push(`貸借が一致しません（借方 ${yen(d)}円 / 貸方 ${yen(c)}円）`)
  return errors
}

/** 科目ごとに 借方 − 貸方 を集計する。プラスなら借方残、マイナスなら貸方残 */
function trialBalance(journals) {
  const balance = new Map()
  for (const { code, side, amount } of journals.flatMap((j) => j.lines)) {
    const signed = side === "debit" ? amount : -amount
    balance.set(code, (balance.get(code) ?? 0) + signed)
  }
  return ACCOUNTS.filter((a) => balance.has(a.code)).map((a) => {
    const n = balance.get(a.code)
    return { ...a, side: n >= 0 ? "debit" : "credit", amount: Math.abs(n) }
  })
}

for (const j of [...JOURNALS, BAD_JOURNAL]) {
  const errors = findErrors(j)
  console.log(errors.length === 0 ? `OK  ${j.memo}` : `NG  ${j.memo}: ${errors.join(" / ")}`)
}

const rows = trialBalance(JOURNALS)
for (const r of rows) {
  console.log(`${r.side === "debit" ? "借方" : "貸方"} ${yen(r.amount).padStart(10)} ${r.name}`)
}
console.log(`合計 借方 ${yen(sumOf(rows, "debit"))} / 貸方 ${yen(sumOf(rows, "credit"))}`)
```

想定される出力:

```
OK  元入れ
OK  現金売上
OK  家賃（4 分の 1 は未払い）
NG  現金売上（打ち間違い）: 貸借が一致しません（借方 10,000円 / 貸方 1,000円）
借方     30,000 現金
借方    440,000 普通預金
貸方     20,000 未払金
貸方    500,000 資本金
貸方     30,000 売上
借方     80,000 支払家賃
合計 借方 550,000 / 貸方 550,000
```

読みどころ:

- **`Map` を使う理由**: 勘定科目コードをキーにする。`{}` でも書けるが、`"100"` のような整数に見えるキーは数値順に並べ替えられるなど、予想しにくい挙動がある
- **`?? 0`**: その科目が初めて出てきたとき `get` は `undefined` を返す。`undefined + 30000` は `NaN` になり、以後ずっと `NaN` のまま進んでしまう
- **`sumOf` が試算表にも使える**: `{ side, amount }` を持ってさえいれば、仕訳の明細でも試算表の行でも渡せる。動的型付けの柔軟さで、同時に間違ったものも渡せてしまう

---

## 5. 比較と選びどころ

### 次の技術が JS の何を変えるか

| JS で困ること（上の例で言うと） | どの技術が助けるか |
|---|---|
| `side: "debt"` と打ち間違えても黙って動く | [TypeScript](01-typescript.md) が実行前に指摘する |
| 仕訳を足すたびに、試算表の HTML を自分で書き直す | [React](02-react.md) などが状態から画面を作り直す |
| 仕訳をファイルや DB に残せない（ブラウザの場合） | [Node.js](10-nodejs.md) などのランタイムで動かす |

### 他の言語と

| 観点 | JavaScript | Python | Java |
|---|---|---|---|
| 型の検査 | 実行時 | 実行時（型ヒントは任意） | コンパイル時 |
| 数値 | `number`（小数）と `bigint` | 任意精度の整数と小数 | `int` / `long` / `BigDecimal` |
| 型が合わない計算 | 勝手に変換して続ける | 例外で止まる | コンパイルエラー |
| 並行処理 | イベントループ | スレッド / `asyncio` | スレッド / 仮想スレッド |

### 素の JS を選ぶ場面

- **向く**: 小さなスクリプト、ビルドなしで動かしたいページ、言語そのものの学習
- **向かない**: 複数人で長く直し続けるコード（TypeScript を選ぶ）、入力のたびに画面の何か所も変わる UI

---

## 6. 理解度チェック

1. TypeScript や React を使っていても JS の知識が必要なのはなぜか。
2. 金額を `number` の小数（例: 1,100.5 円）で持つと、貸借一致の検査で何が起きうるか。
3. `const` で宣言した仕訳の `lines` に明細を追加できるのはなぜか。
4. 4 章の `balance.get(code) ?? 0` の `?? 0` を消すと、試算表はどうなるか。
5. `sumOf` を `for` ループだけで書き直せ。
6. `fetch` でサーバーが 500 を返したとき、`await fetch(...)` は例外を投げるか。

### Rust ではどうか

`side` は `enum Side { Debit, Credit }` になり、打ち間違いはコンパイルエラーになる。科目が無いときは `undefined` ではなく `Option` が返るので、`?? 0` に当たる処理（`unwrap_or(0)` など）を書かない限り先に進めない。JS が「動かしてから気づく」所を、Rust は「動かす前に書かせる」。
