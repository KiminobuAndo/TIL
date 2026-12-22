# Astro — 読み物のサイト向け。JS を極力送らない

> **位置**: 内容中心のサイト向けメタフレームワーク。「既定では HTML だけを送る」考え方が中心。
> **前提ノート**: [TypeScript](01-typescript.md)（`ledger.ts`）→ [React](02-react.md) → [Next.js](03-nextjs.md)（比較の基準）
> **注記**: 例文は未実行。Astro 7 系を想定。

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
| 分類 | 内容中心のサイト向けメタフレームワーク |
| 登場 | 2021 年に公開、1.0 は 2022 年 |
| 中心の考え | 既定ではブラウザに JS を送らない。動く部分だけ「島」として足す |
| 部品 | `.astro` のほか、React・Vue・Svelte などの部品も使える |

特徴:

1. **JS の量が既定でゼロ**: 書いた処理はビルド時かサーバーで動き、結果の HTML だけが届く
2. **アイランド**: 操作が必要な部品だけを個別に動かす
3. **UI フレームワークを選ばない**: 同じページに React と Svelte を混ぜることもできる
4. **文章の管理が得意**: Markdown のファイルを、型付きのデータとして扱える

---

## 2. 変遷

### なぜ生まれたか

[Next.js](03-nextjs.md) や [Nuxt](40-nuxt.md) は「アプリ」を作る道具として育った。しかし Web サイトの多くは、ブログ・ドキュメント・会社案内のような**読むだけのページ**である。

従来の SSR では、HTML を送った後に、同じ内容を組み立て直すための JS も送り、画面全体を「動き出させる」（ハイドレーション）。読むだけの記事にとって、この JS は無駄になる。

```
従来の SSR:  [HTML 全体] + [ページ全体を動かす JS]
アイランド:   [HTML 全体] + [動く部品だけの JS]
```

この「静かな海に、動く島が浮かぶ」という考え方（アイランドアーキテクチャ）を、使いやすい道具にしたのが Astro。

Next.js のサーバーコンポーネントも、同じ「送る JS を減らす」問題への別の答え。Astro は**動かないことを既定**にした点が徹底している。

### その後の流れ

| 時期 | 出来事 | 変わったこと |
|---|---|---|
| 2021 | 公開 | 静的なサイトの生成 |
| 2022 | 1.0 | |
| 2023 | 2〜4 | 型付きの文章管理（Content Collections）、画面遷移の演出 |
| 2024 | 4.15〜5 | フォーム処理などの Actions、一部だけ後から描画する Server Islands |
| 2026 | 開発元が Cloudflare に合流、6〜**7** | 7 でコンパイラを Rust 製に一本化し、Vite 8 を採用 |

7 のコンパイラは、閉じ忘れたタグなどをエラーにする。以前は黙って直していたため、古い例文をそのまま写すと止まることがある。

---

## 3. 文法

### Step 1: `.astro` ファイル

```astro
---
// ここはビルド時（またはサーバー）で動く。ブラウザには届かない
const company = "サンプル商店"
const today = new Date().toLocaleDateString("ja-JP")
---

<h1>{company} の決算報告</h1>
<p>作成日: {today}</p>

<style>
  h1 { font-size: 1.5rem; }   /* この部品の中だけに効く */
</style>
```

- 上の `---` で囲んだ部分（フロントマター）が処理、下が HTML
- 静的に作る場合、`today` は**ビルドした日**のまま変わらない
- テンプレートは JSX に似ているが、`class` は HTML のまま書く。`useState` のような状態は無い

### Step 2: props と繰り返し

```astro
---
import type { BalanceRow } from "../lib/ledger"
interface Props { rows: BalanceRow[] }
const { rows } = Astro.props
---

<ul>
  {rows.map((r) => <li>{r.name}</li>)}
</ul>
```

`key` は要らない。画面を後から比べて直すことがないため。

### Step 3: ルーティング

```
src/pages/
├── index.astro              /
├── reports/[month].astro    /reports/2026-12 など
└── notes/closing.md         /notes/closing（Markdown もページになる）
```

静的に作るとき、変わる部分を持つページは、どの URL を作るかを先に列挙する。

```astro
---
export function getStaticPaths() {
  return [{ params: { month: "2026-11" } }, { params: { month: "2026-12" } }]
}
const { month } = Astro.params
---
<h1>{month} の試算表</h1>
```

### Step 4: アイランド — `client:` を付けた部品だけ動く

```astro
---
import TaxCalculator from "../components/TaxCalculator.tsx"   // React の部品
---

<TaxCalculator />                 <!-- HTML になるだけ。クリックしても動かない -->
<TaxCalculator client:load />     <!-- 読み込み後すぐ動く -->
<TaxCalculator client:visible />  <!-- 画面に入ったら JS を取りに行く -->
```

| 指定 | いつ動き出すか |
|---|---|
| なし | 動かない（HTML だけ） |
| `client:load` | すぐ |
| `client:idle` | ブラウザの手が空いたら |
| `client:visible` | 画面に見えたら |

「ボタンを押しても反応しない」ときは、まずこの指定の付け忘れを疑う。

### Step 5: ページ単位でサーバー描画に切り替える

```astro
---
export const prerender = false     // このページは、アクセスのたびにサーバーで作る
---
```

使うには、動かす環境に合わせたアダプター（Node.js・Cloudflare など）を追加する。

---

## 4. 会計の例

`src/lib/ledger.ts` に [01 のファイル](01-typescript.md#4-会計の例)を置く。Astro が得意な「**読むための報告書**」から始め、少しずつ動きを足していく。

### (1) 静的な試算表 — ブラウザに送る JS はゼロ

```astro
---
// src/components/TrialBalance.astro
import { sumOf, yen, type BalanceRow } from "../lib/ledger"
interface Props { rows: BalanceRow[] }
const { rows } = Astro.props
---

<table>
  <caption>残高試算表</caption>
  <tbody>
    {rows.map((r) => (
      <tr>
        <td>{r.side === "debit" ? yen(r.amount) : ""}</td>
        <td>{r.name}</td>
        <td>{r.side === "credit" ? yen(r.amount) : ""}</td>
      </tr>
    ))}
  </tbody>
  <tfoot>
    <tr><td>{yen(sumOf(rows, "debit"))}</td><td>合計</td><td>{yen(sumOf(rows, "credit"))}</td></tr>
  </tfoot>
</table>
```

```astro
---
// src/pages/index.astro
import TrialBalance from "../components/TrialBalance.astro"
import { JOURNALS, findErrors, trialBalance } from "../lib/ledger"

const problems = JOURNALS.flatMap((j) => findErrors(j))
if (problems.length > 0) throw new Error(problems.join(" / "))   // 不正な仕訳があればビルドが止まる
---

<html lang="ja">
  <head><meta charset="utf-8" /><title>決算報告</title></head>
  <body>
    <h1>2026 年 12 月 決算報告</h1>
    <TrialBalance rows={trialBalance(JOURNALS)} />
  </body>
</html>
```

集計はビルド時に終わり、届くのは 550,000 / 550,000 と書かれた HTML だけ。`trialBalance` のコードもブラウザには行かない。

貸借の合わない仕訳が混ざると**公開そのものが失敗する**。間違った報告書が世に出ない。

### (2) 動く部品を 1 つ足す — アイランド

```tsx
// src/components/TaxCalculator.tsx（React の部品。@astrojs/react を追加して使う）
import { useState } from "react"
import { yen } from "../lib/ledger"

export default function TaxCalculator() {
  const [amount, setAmount] = useState(30_000)
  const tax = Math.floor((amount * 10) / 100)
  return (
    <p>
      税抜 <input type="number" value={amount} onChange={(e) => setAmount(Number(e.target.value))} />
      円 → 消費税（10%） {yen(tax)}円
    </p>
  )
}
```

```astro
<TrialBalance rows={trialBalance(JOURNALS)} />
<TaxCalculator client:visible />
```

React の JS は、計算機が画面に入って初めて読み込まれる。試算表は HTML のまま。

### (3) 仕訳を登録する — Actions

```ts
// src/lib/store.ts
import { JOURNALS, type Journal } from "./ledger"
export const journals: Journal[] = [...JOURNALS]     // 学習用。本番では DB
```

```ts
// src/actions/index.ts
import { ActionError, defineAction } from "astro:actions"
import { z } from "astro/zod"
import { findErrors, toJournal } from "../lib/ledger"
import { journals } from "../lib/store"

export const server = {
  addJournal: defineAction({
    accept: "form",
    input: z.object({
      date: z.string(),
      memo: z.string(),
      debitCode: z.string(),
      debitAmount: z.number(),          // フォームの文字列は、ここで数値になる
      creditCode: z.string(),
      creditAmount: z.number(),
    }),
    handler: async (input) => {
      const journal = toJournal(input)
      const errors = findErrors(journal)
      if (errors.length > 0) {
        throw new ActionError({ code: "UNPROCESSABLE_CONTENT", message: errors.join(" / ") })
      }
      journals.push(journal)
      return { memo: journal.memo }
    },
  }),
}
```

```astro
---
// src/pages/journals.astro
import { actions } from "astro:actions"
import TrialBalance from "../components/TrialBalance.astro"
import { ACCOUNTS, trialBalance } from "../lib/ledger"
import { journals } from "../lib/store"

export const prerender = false                        // 登録のたびに変わるので、サーバーで作る
const result = Astro.getActionResult(actions.addJournal)
---

<form method="POST" action={actions.addJournal}>
  <input type="date" name="date" value="2026-12-28" required />
  <input name="memo" placeholder="摘要" required />
  <select name="debitCode" aria-label="借方">
    {ACCOUNTS.map((a) => <option value={a.code}>{a.name}</option>)}
  </select>
  <input type="number" name="debitAmount" aria-label="借方金額" required />
  <select name="creditCode" aria-label="貸方">
    {ACCOUNTS.map((a) => <option value={a.code}>{a.name}</option>)}
  </select>
  <input type="number" name="creditAmount" aria-label="貸方金額" required />
  <button>登録</button>
</form>

{result?.error && <p role="alert">{result.error.message}</p>}
{result?.data && <p>「{result.data.memo}」を登録しました</p>}

<TrialBalance rows={trialBalance(journals)} />
```

昔ながらのフォーム送信なので、ブラウザ側の JS は 1 行も無い。代わりに、送信のたびにページ全体を読み込み直す。入力中に貸借差額を出し続けるような画面を作りたくなったら、フォームをアイランドにするか、[Next.js](03-nextjs.md) や [Nuxt](40-nuxt.md) を検討する合図。

---

## 5. 比較と選びどころ

### メタフレームワークの中で

| | Astro | [Next.js](03-nextjs.md) | [Nuxt](40-nuxt.md) |
|---|---|---|---|
| 主な対象 | 読み物のサイト | Web アプリ全般 | Web アプリ全般 |
| 部品 | `.astro` + 好きな UI | React | Vue |
| 既定で送る JS | 0 | React 本体とクライアント部品 | Vue 本体とページの部品 |
| 動く部分の指定 | `client:` を使う側が付ける | `"use client"` を部品側が付ける | 指定不要（全部動く） |
| 状態を共有する複雑な画面 | 苦手 | 得意 | 得意 |

### 会計の題材で考える使い分け

| 作るもの | 向いている技術 |
|---|---|
| 公開する決算報告・用語集・使い方の説明 | Astro |
| 毎日入力する仕訳の画面 | Next.js / Nuxt / [Angular](32-angular.md) など |
| 他のシステムから呼ばれる仕訳 API | [Hono](23-hono.md) / [NestJS](22-nestjs.md) など |

1 つに絞る必要はない。説明のサイトは Astro、アプリは Next.js、と分けることも多い。

### 選ばれる場面 / 選ばれない場面

- **向く**: ブログ、ドキュメント、会社や製品の紹介。この TIL のような Markdown の集まりをサイトにする用途にも合う
- **向かない**: ほとんどの部品が互いに影響し合う業務画面。島だらけになると、Astro を使う利点が無くなる

---

## 6. 理解度チェック

1. 従来の SSR で、読むだけのページに無駄な JS が送られていたのはなぜか。
2. `<TaxCalculator />` のボタンが反応しないとき、まず何を確かめるか。
3. 4 章 (1) で、貸借の合わない仕訳を混ぜるとどうなるか。その利点は何か。
4. `prerender = false` を忘れて `journals.astro` を静的に作ると、何が困るか。
5. Next.js の `"use client"` と Astro の `client:load` は、書く場所がどう違うか。
6. 仕訳の入力画面を Astro だけで作り込むのが向かないのはなぜか。

### Rust ではどうか

Rust の世界で近いのは、静的サイトを作る Zola や mdBook。どちらも Markdown から HTML を作る 1 つの実行ファイルで、mdBook は Rust の公式ドキュメントにも使われている。「ビルド時に検査して、問題があれば公開しない」という (1) の考え方は、コンパイルが通らなければ動かせない Rust の姿勢と重なる。
