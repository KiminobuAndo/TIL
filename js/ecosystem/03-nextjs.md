# Next.js — React にサーバーとルーティングを足す

> **位置**: React を土台にしたメタフレームワーク。P3（非同期）と「どこで動くコードか」の区別が中心になる。
> **前提ノート**: [JavaScript](00-javascript.md) → [TypeScript](01-typescript.md)（`ledger.ts` を使う）→ [React](02-react.md)
> **注記**: 例文は未実行。Next.js 16 系の App Router と、`cacheComponents: true`（`create-next-app` の推奨設定）を想定。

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
| 分類 | React のメタフレームワーク（フロントエンドとサーバーの両方を扱う） |
| 登場 | 2016 年、Vercel（当時は ZEIT） |
| 足しているもの | ルーティング、サーバーでの描画、データの取得と更新、キャッシュ、ビルド |

特徴:

1. **ファイルの場所が URL になる**: `app/journals/page.tsx` → `/journals`
2. **コンポーネントは既定でサーバーで動く**: DB を直接読め、その JS はブラウザに送られない
3. **更新も関数で書ける**: API を自分で作らず、フォームからサーバーの関数を呼ぶ（Server Actions）
4. **ページの一部だけキャッシュできる**: 変わらない部分は使い回し、変わる部分だけ計算する

---

## 2. 変遷

### なぜ生まれたか

React だけのアプリ（SPA）は、サーバーからほぼ空の HTML を受け取り、JS が動いてから画面を作る。

```
SPA:   空の HTML → JS を取得 → 実行 → API を呼ぶ → 表示
SSR:   サーバーで表示済みの HTML を作る → すぐ表示 → JS で操作可能にする
```

SPA には「最初の表示が遅い」「検索エンジンや SNS が中身を読みにくい」「ルーティングやビルドの設定が毎回大変」という問題があった。Next.js は「設定なしで SSR できる React」として登場した。

面白いのは、PHP や Rails のような**昔ながらの「サーバーで HTML を作る」方式への部分的な回帰**であること。ただし、操作が必要な所は React のまま残せる。

### その後の流れ

| 時期 | 出来事 | 変わったこと |
|---|---|---|
| 2016 | 公開 | ページ単位の SSR（`pages/`） |
| 2020 | 静的生成の強化 | ビルド時に HTML を作り、後から更新もできる（ISR） |
| 2023 | **App Router** が安定（13.4） | `app/` とサーバーコンポーネント。部品ごとにサーバー / ブラウザを選ぶ |
| 2025 | 16 | `"use cache"` による明示的なキャッシュ、`middleware` を `proxy` に改名 |

13〜15 の頃は「いつキャッシュされるか分かりにくい」という批判が多く、16 では**キャッシュしたい所に自分で書く**方式に寄せた。古い記事を読むときは、`pages/` か `app/` か、どの版の話かを必ず確認する。

---

## 3. 文法

### Step 1: ファイルでルーティング

```
app/
├── layout.tsx               全ページ共通の枠（<html> と <body>）
├── page.tsx                 /
├── trial-balance/
│   └── page.tsx             /trial-balance
├── journals/
│   ├── loading.tsx          読み込み中の表示
│   └── [id]/page.tsx        /journals/3 など
└── api/journals/route.ts    /api/journals（JSON を返す API）
```

`[id]` は変わる部分。`params` は Promise なので `await` する。

```tsx
export default async function Page({ params }: { params: Promise<{ id: string }> }) {
  const { id } = await params
  return <h1>仕訳 {id}</h1>
}
```

### Step 2: サーバーコンポーネント（既定）

```tsx
import { listJournals } from "@/lib/store"

export default async function Page() {
  const journals = await listJournals()     // useEffect も fetch も要らない
  return <p>{journals.length} 件</p>
}
```

- `async` にして、その場でデータを待てる
- パスワードなどの秘密を使ってもブラウザに渡らない（表示した値と、クライアントに渡した props は渡る）
- `useState` や `onClick` は**使えない**。サーバーで 1 回計算されるだけだから

### Step 3: クライアントコンポーネント — `"use client"`

```tsx
"use client"
import { useState } from "react"

export function MemoInput() {
  const [memo, setMemo] = useState("")
  return <input value={memo} onChange={(e) => setMemo(e.target.value)} />
}
```

ファイルの先頭に書くと、そこから先はブラウザでも動く。最初の HTML はサーバーでも作られるので、「ブラウザだけで動く」わけではない。操作が必要な**小さな部品だけ**に付けるのが基本。

### Step 4: Server Actions — `"use server"`

```ts
"use server"

export async function addJournal(formData: FormData) {
  const memo = formData.get("memo")
  // ここはサーバーで動く。DB に保存できる
}
```

`<form action={addJournal}>` と渡すだけで、送信時にサーバーの関数が呼ばれる。裏では POST の通信になる。**画面を通さず誰でも直接呼べる**ので、入力の検査とログインの確認は関数の中で必ず行う。

### Step 5: キャッシュ — `"use cache"`

```ts
import { cacheLife, cacheTag } from "next/cache"

export async function getTrialBalance() {
  "use cache"
  cacheLife("hours")            // どのくらい使い回すか
  cacheTag("journals")          // 後で「これを捨てて」と言うための名札
  return trialBalance(await listJournals())
}
```

更新した後、名札を指定して捨てる。

| 関数 | 挙動 | 使う場面 |
|---|---|---|
| `updateTag("journals")` | すぐ捨てる。登録した本人が直後に新しい値を見られる | 仕訳の登録 |
| `revalidateTag("journals", "max")` | 古い値を見せつつ、裏で作り直す | 少し古くてもよい一覧 |

会計では「登録したのに試算表が変わらない」は不具合に見えるので、`updateTag` が合う。

### Step 6: `Suspense` — 遅い部分だけ後から出す

```tsx
<h1>試算表</h1>
<Suspense fallback={<p>集計中…</p>}>
  <SlowReport />
</Suspense>
```

見出しは先に送られ、`SlowReport` は用意ができ次第、同じ応答の続きとして送られる。

---

## 4. 会計の例

`lib/ledger.ts` に [01 のファイル](01-typescript.md#4-会計の例)を置く。

### 保存場所（学習用にメモリ上）

```ts
// lib/store.ts
import "server-only"                        // ブラウザ側から import するとビルドエラーになる
import { cacheLife, cacheTag } from "next/cache"
import { JOURNALS, trialBalance, type Journal } from "./ledger"

const journals: Journal[] = [...JOURNALS]   // 本番では DB にする

export async function saveJournal(journal: Journal) {
  journals.push(journal)
}

export async function getTrialBalance() {
  "use cache"
  cacheLife("hours")
  cacheTag("journals")
  return trialBalance(journals)
}
```

メモリ上の配列は、再起動で消え、サーバーが複数台あると中身もずれる。流れを見るためだけの仮のもの。

### 登録の処理

```ts
// app/actions.ts
"use server"
import { updateTag } from "next/cache"
import { findErrors, toJournal } from "@/lib/ledger"
import { saveJournal } from "@/lib/store"

export interface FormState {
  errors: string[]
}

export async function addJournal(_prev: FormState, form: FormData): Promise<FormState> {
  const text = (key: string) => String(form.get(key) ?? "")
  const journal = toJournal({
    date: text("date"),
    memo: text("memo"),
    debitCode: text("debitCode"),
    debitAmount: Number(text("debitAmount")),
    creditCode: text("creditCode"),
    creditAmount: Number(text("creditAmount")),
  })

  const errors = findErrors(journal)
  if (errors.length > 0) return { errors }

  await saveJournal(journal)
  updateTag("journals")                     // 試算表のキャッシュを捨てる
  return { errors: [] }
}
```

### 入力フォーム（ブラウザで操作する部分）

```tsx
// app/journal-form.tsx
"use client"
import { useActionState } from "react"
import { ACCOUNTS } from "@/lib/ledger"
import { addJournal } from "./actions"

const options = ACCOUNTS.map((a) => <option key={a.code} value={a.code}>{a.name}</option>)

export function JournalForm() {
  const [state, action, pending] = useActionState(addJournal, { errors: [] })

  return (
    <form action={action}>
      <input type="date" name="date" defaultValue="2026-12-28" required />
      <input name="memo" placeholder="摘要" required />
      <label>借方 <select name="debitCode" defaultValue="100">{options}</select></label>
      <input type="number" name="debitAmount" aria-label="借方金額" required />
      <label>貸方 <select name="creditCode" defaultValue="400">{options}</select></label>
      <input type="number" name="creditAmount" aria-label="貸方金額" required />
      <button disabled={pending}>{pending ? "登録中…" : "登録"}</button>
      {state.errors.map((msg) => <p key={msg} role="alert">{msg}</p>)}
    </form>
  )
}
```

### ページ（サーバーで動く部分）

```tsx
// app/page.tsx
import { sumOf, yen } from "@/lib/ledger"
import { getTrialBalance } from "@/lib/store"
import { JournalForm } from "./journal-form"

export default async function Page() {
  const rows = await getTrialBalance()
  return (
    <main>
      <h1>仕訳帳</h1>
      <JournalForm />
      <table>
        <caption>残高試算表</caption>
        <tbody>
          {rows.map((r) => (
            <tr key={r.code}>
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
    </main>
  )
}
```

登録したときの流れ:

```
[ブラウザ] フォームを送信
   ↓ POST（Next.js が自動で行う）
[サーバー] addJournal: 検査 → 保存 → updateTag
   ↓ 新しい画面のデータを同じ応答で返す
[ブラウザ] 試算表の部分だけが変わる
```

[React 版](02-react.md#4-会計の例)との違いは、**仕訳の持ち主がブラウザからサーバーに移った**こと。React 版は再読み込みすると消えるが、こちらはサーバーに残る（DB にすれば再起動しても残る）。

---

## 5. 比較と選びどころ

### 基本の流れ 4 本のまとめ

| | JavaScript | TypeScript | React | Next.js |
|---|---|---|---|---|
| 層 | 言語 | 言語 + 型 | UI ライブラリ | フレームワーク |
| 前の段階の不満 | ページが動かない | 間違いに実行後に気づく | DOM の手作業の更新 | 初期表示・ルーティング・サーバー |
| 新しく覚えること | 値・関数・非同期 | 型 | 状態・props | サーバー / ブラウザの境界、キャッシュ |

### 似た立場の技術と

| | Next.js | [Nuxt](40-nuxt.md) | [Astro](41-astro.md) | [Express](20-express.md) など |
|---|---|---|---|---|
| 土台 | React | Vue | 何でも（React / Vue / Svelte も使える） | なし（API のみ） |
| 得意 | 操作の多い Web アプリ | 同左 | 読み物中心のサイト | 画面を持たない API |
| ブラウザに送る JS | クライアント部品の分 | 基本はページ全体の分 | 指定した部品だけ | — |

### 選ばれる場面 / 選ばれない場面

- **向く**: 検索からの流入と操作性の両方が要るサイト、画面とサーバーを 1 つのチームで作る場合
- **向かない**: ログイン後にしか使わない社内ツール（React + Vite で足りることも多い）、画面のない API、複数の種類のクライアントに提供する大きなバックエンド
- **注意**: 覚えることが多く、変化も速い。React を理解してから進む

---

## 6. 理解度チェック

1. SPA と SSR で、利用者が最初の内容を見るまでの流れはどう違うか。
2. サーバーコンポーネントで `useState` が使えないのはなぜか。
3. `"use client"` を付けた部品は、サーバーではまったく動かないか。
4. Server Actions の中で、画面側と同じ入力検査をもう一度行う必要があるのはなぜか。
5. 仕訳の登録後に `updateTag` を呼び忘れると、利用者にはどう見えるか。
6. 4 章の `store.ts` をそのまま本番で使うと、どんな問題が起きるか。

### Rust ではどうか

「サーバーのコードとブラウザのコードを同じ関数呼び出しでつなぐ」考え方は、Rust の Leptos や Dioxus の server functions にもある。Rust では送る値の型に `Serialize` / `Deserialize` が必要で、境界を越えられない値はコンパイル時に分かる。
