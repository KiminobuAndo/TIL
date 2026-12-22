# Svelte — コンパイル時に仕事を済ませる

> **位置**: UI フレームワーク兼コンパイラ。「実行時のライブラリを減らし、ビルド時に専用のコードを作る」考え方が中心。
> **前提ノート**: [TypeScript](01-typescript.md)（`ledger.ts`）→ [React](02-react.md)（比較の基準）
> **注記**: 例文は未実行。Svelte 5 系（runes）を想定。SvelteKit は 3 系。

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
| 分類 | UI フレームワーク（実体はコンパイラ） |
| 登場 | 2016 年、Rich Harris |
| 書き方 | `.svelte` ファイル。HTML に処理と CSS を足した形 |
| メタフレームワーク | SvelteKit（公式） |

特徴:

1. **コンパイラが働く**: `.svelte` を、DOM を直接操作する JS に変換する
2. **仮想 DOM がない**: 新旧の画面を比べず、変わった所を直接直す
3. **書く量が少ない**: 普通の変数への代入で画面が変わる
4. **小さい**: ブラウザに送る JS が少なくなりやすい

---

## 2. 変遷

### なぜ生まれたか

作者の Rich Harris は報道機関で、記事に載せる動くグラフなどを作っていた。読者のスマートフォンに、記事 1 本のために大きなライブラリを送りたくない。

[React](02-react.md) は、実行時に画面の設計図（仮想 DOM）を作って前回と比べる。Svelte は「**何が変わるとどこが変わるかは、コードを見れば分かる**。ならばビルドのときに調べておけばよい」と考えた。

```
React:   状態が変わる → 部品を再実行 → 新旧を比較 → DOM を直す
Svelte:  状態が変わる → その状態を使っている DOM を直す
          （どこを直すかは、ビルド時に決めてある）
```

### その後の流れ

| 時期 | 出来事 | 変わったこと |
|---|---|---|
| 2016 | 公開 | |
| 2019 | 3 | 代入するだけで画面が変わる書き方に |
| 2022 | SvelteKit 1.0 | サーバーとルーティングを公式に提供 |
| 2024 | **5** | **runes**（`$state` など）を導入 |
| 2026 | SvelteKit 3 | 設定を Vite に統合し、古い機能を整理 |

### なぜ runes にしたか

3〜4 では、部品の先頭で宣言した `let` が自動で「状態」になり、`$:` と書いた行が自動で再計算された。

```svelte
<script>
  let count = 0            // 4 まで: これだけで状態になる
  $: double = count * 2    // 4 まで: count が変わると再計算
</script>
```

短い反面、`.svelte` の外の普通のファイルでは同じ書き方が使えない、どれが状態か見分けにくい、という問題があった。5 では `$state` と**明示する**代わりに、`.svelte.ts` ファイルでも同じように使える。古い記事で `$:` や `export let` を見たら、4 以前の書き方だと判断する。

---

## 3. 文法

### Step 1: 部品

```svelte
<script lang="ts">
  const company = "サンプル商店"
</script>

<h1>{company} の仕訳帳</h1>

<style>
  h1 { font-size: 1.5rem; }   /* 自動でこの部品の中だけに効く */
</style>
```

`<template>` で囲む必要もなく、`return` も無い。

### Step 2: `$state` と `$derived`

```svelte
<script lang="ts">
  let journals = $state<Journal[]>([])
  const rows = $derived(trialBalance(journals))

  function add(j: Journal) {
    journals.push(j)          // 書き換えるだけでよい → rows も画面も変わる
  }
</script>
```

- `$state` などは **rune** と呼ばれる。関数に見えるが、`import` 不要の**コンパイラへの指示**
- 読むのも書くのも普通の変数と同じ。Vue の `.value` も Angular の `()` も要らない。コンパイラが裏で書き換えてくれるため
- 配列やオブジェクトは中身まで追跡される（`push` も効く）
- 計算が 1 つの式で書けないときは `$derived.by(() => { … })`

### Step 3: テンプレートの構文

```svelte
{#if errors.length > 0}
  <p role="alert">{errors[0]}</p>
{:else}
  <p>問題ありません</p>
{/if}

{#each rows as r (r.code)}        <!-- ( ) の中が React の key に当たる -->
  <li>{r.name}</li>
{:else}
  <li>まだ仕訳がありません</li>
{/each}
```

`{#` で始め、`{:` で続け、`{/` で閉じる。

### Step 4: イベントと入力

```svelte
<button onclick={() => add(j)}>登録</button>
<input bind:value={memo} />
<input type="number" bind:value={amount} />   <!-- 数値になる。空欄なら undefined -->
```

イベントは HTML の属性名（小文字の `onclick`）に関数を渡す。4 以前は `on:click` だった。

### Step 5: 親子のやり取り

```svelte
<script lang="ts">
  let { journals, onadd }: {
    journals: readonly Journal[]
    onadd: (j: Journal) => void
  } = $props()
</script>
```

子から親へは、React と同じく**関数を渡して**呼んでもらう。

### Step 6: `$effect` — 外の世界とつなぐ

```svelte
<script lang="ts">
  $effect(() => {
    document.title = `仕訳 ${journals.length} 件`   // 読んだ値は自動で追跡される
  })
</script>
```

React の `useEffect` と違い、依存の一覧を書かない。**計算には使わず** `$derived` を使うのは、どのフレームワークも同じ。

---

## 4. 会計の例

### 画面: `App.svelte`

```svelte
<script lang="ts">
  import {
    ACCOUNTS, EMPTY_ENTRY, JOURNALS,
    findErrors, sumOf, toJournal, trialBalance, yen,
    type Journal, type SimpleEntry,
  } from "./ledger"

  let journals = $state<Journal[]>([...JOURNALS])
  let entry = $state<SimpleEntry>({ ...EMPTY_ENTRY })

  const journal = $derived(toJournal(entry))
  const errors = $derived(findErrors(journal))
  const rows = $derived(trialBalance(journals))

  function submit(e: SubmitEvent) {
    e.preventDefault()
    if (errors.length > 0) return
    journals.push(journal)
    entry = { ...EMPTY_ENTRY }
  }
</script>

{#snippet accountSelect(label: string, key: "debitCode" | "creditCode")}
  <label>
    {label}
    <select bind:value={entry[key]}>
      {#each ACCOUNTS as a (a.code)}
        <option value={a.code}>{a.name}</option>
      {/each}
    </select>
  </label>
{/snippet}

<h1>仕訳帳（{journals.length} 件）</h1>

<form onsubmit={submit}>
  <input type="date" bind:value={entry.date} required />
  <input bind:value={entry.memo} placeholder="摘要" required />
  {@render accountSelect("借方", "debitCode")}
  <input type="number" bind:value={entry.debitAmount} aria-label="借方金額" />
  {@render accountSelect("貸方", "creditCode")}
  <input type="number" bind:value={entry.creditAmount} aria-label="貸方金額" />
  <button disabled={errors.length > 0}>登録</button>
  <ul>
    {#each errors as msg}<li>{msg}</li>{/each}
  </ul>
</form>

<table>
  <caption>残高試算表</caption>
  <tbody>
    {#each rows as r (r.code)}
      <tr>
        <td>{r.side === "debit" ? yen(r.amount) : ""}</td>
        <td>{r.name}</td>
        <td>{r.side === "credit" ? yen(r.amount) : ""}</td>
      </tr>
    {/each}
  </tbody>
  <tfoot>
    <tr><td>{yen(sumOf(rows, "debit"))}</td><td>合計</td><td>{yen(sumOf(rows, "credit"))}</td></tr>
  </tfoot>
</table>
```

最初の合計は 550,000 / 550,000。

- [React](02-react.md#4-会計の例) や [Vue](31-vue.md#4-会計の例) と同じ画面が、部品に分けなければ 1 ファイルに収まる
- `{#snippet}` は、同じ部品の中で使い回すテンプレートのかけら。別ファイルにするほどでもない繰り返しに使う
- エラー一覧の `{#each}` には鍵を付けていない。文面を鍵にすると、同じ文面が 2 件出たときに鍵の重複でエラーになるため。並べ替えも入力欄もない一覧なら、鍵なしで問題ない

### サーバーに保存する: SvelteKit

画面の部品はそのままに、保存をサーバーへ移すと次の形になる。

```ts
// src/routes/+page.server.ts
import { fail } from "@sveltejs/kit"
import { JOURNALS, findErrors, toJournal, trialBalance, type Journal } from "#lib/ledger.ts"
import type { Actions, PageServerLoad } from "./$types"

const journals: Journal[] = [...JOURNALS]              // 学習用。本番では DB

export const load: PageServerLoad = () => ({ rows: trialBalance(journals) })

export const actions: Actions = {
  default: async ({ request }) => {
    const f = await request.formData()
    const text = (k: string) => String(f.get(k) ?? "")
    const journal = toJournal({
      date: text("date"), memo: text("memo"),
      debitCode: text("debitCode"), debitAmount: Number(text("debitAmount")),
      creditCode: text("creditCode"), creditAmount: Number(text("creditAmount")),
    })
    const errors = findErrors(journal)
    if (errors.length > 0) return fail(422, { errors })
    journals.push(journal)
  },
}
```

```svelte
<!-- src/routes/+page.svelte -->
<script lang="ts">
  import { enhance } from "$app/forms"
  let { data, form } = $props()      // data は load の戻り値、form は action の戻り値
</script>

<form method="POST" use:enhance>…</form>
{#each form?.errors ?? [] as msg}<p>{msg}</p>{/each}
```

`use:enhance` を外しても、普通のフォーム送信として動く。JS が無くても使え、あれば快適になる。

`#lib` は `package.json` の `imports` に自分で書く別名。SvelteKit 2 までは `$lib` だった。

---

## 5. 比較と選びどころ

### 対応表

| 考え方 | Svelte | [React](02-react.md) | [Vue](31-vue.md) | [Angular](32-angular.md) |
|---|---|---|---|---|
| 状態 | `$state` | `useState` | `ref` | `signal` |
| 計算した値 | `$derived` | そのまま計算 | `computed` | `computed` |
| 外との同期 | `$effect` | `useEffect` | `watch` / `watchEffect` | `effect` |
| 入力欄 | `bind:value` | `value` + `onChange` | `v-model` | `[formField]` |
| 仮想 DOM | 無し | 有り | 有り | 無し |
| メタフレームワーク | SvelteKit | [Next.js](03-nextjs.md) | [Nuxt](40-nuxt.md) | 本体に含む |

React 以外の 3 つは、どれも「読んだ値を追跡する」方向に集まってきている。違いは、追跡の印をどう書くか（`.value`・`()`・コンパイラ任せ）に表れる。

### 選ばれる場面 / 選ばれない場面

- **向く**: 送る JS を小さくしたいサイト、記事に埋め込む動く部品、少人数で素早く作るとき
- **向かない**: 部品ライブラリや採用人数の多さが重要なとき、React Native のように他の環境まで広げたいとき

---

## 6. 理解度チェック

1. Svelte が仮想 DOM を使わずに済むのはなぜか。
2. `$state` は普通の関数と何が違うか。
3. 4 以前の `$:` には、どんな問題があったか。
4. `journals.push(journal)` で画面が変わるのは、4 つの UI フレームワークのうちどれか。
5. 試算表の `{#each}` には鍵 `(r.code)` を付け、エラー一覧には付けていない。それぞれの理由は何か。
6. `use:enhance` を外しても仕訳を登録できるのはなぜか。

### Rust ではどうか

「実行時の仕組みを減らし、コンパイル時に専用のコードを作る」姿勢は、Rust の**ゼロコスト抽象化**とよく似ている。`$state` のように、見た目は普通のコードでもコンパイラが別の形に広げる点は、Rust のマクロに近い（[`rust-macros.md`](../../rust/notes/rust-macros.md)）。
