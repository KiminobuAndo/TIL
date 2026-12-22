# Nuxt — Vue 版の Next.js

> **位置**: Vue を土台にしたメタフレームワーク。「規約で決めて、書く量を減らす」考え方が中心。
> **前提ノート**: [TypeScript](01-typescript.md)（`ledger.ts`）→ [Vue](31-vue.md) → [Next.js](03-nextjs.md)（比較の基準）
> **注記**: 例文は未実行。Nuxt 4 系（4.6 以降の `nuxt/server` を使う書き方）を想定。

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
| 分類 | Vue のメタフレームワーク |
| 登場 | 2016 年、Alexandre Chopin と Sébastien Chopin ら |
| 足しているもの | ルーティング、サーバーでの描画、API、データ取得、自動 import |
| 中身 | Vue + Vite + Nitro（サーバー部分） |

特徴:

1. **ファイルの場所が URL になる**: Next.js と同じ考え方
2. **自動 import**: `ref` も自作の部品も、`import` を書かずに使える
3. **API も同じ場所に書ける**: `server/api/` に置くだけ
4. **ページ単位で描画方法を選べる**: サーバー描画・静的生成・ブラウザのみ

---

## 2. 変遷

### なぜ生まれたか

2016 年 10 月に [Next.js](03-nextjs.md) が公開され、「設定なしで SSR できる React」を示した。その直後に、同じことを [Vue](31-vue.md) で実現しようと作られたのが Nuxt。名前も Next をもじっている。

解決したい問題は Next.js と同じ。SPA は最初の表示が遅く、検索エンジンにも弱い。Vue だけで SSR を組むには、サーバーとブラウザで 2 通りのビルドを用意するなど、手間が大きかった。

### その後の流れ

| 時期 | 出来事 | 変わったこと |
|---|---|---|
| 2016 | 公開 | |
| 2018 | 2 | 長く使われた版。Vue 2 が土台 |
| 2022 | **3** | Vue 3・Vite・Nitro で全面的に書き直し |
| 2025 | **4** | アプリのコードを `app/` に集める構成に。同年、開発元の NuxtLabs が Vercel に合流 |
| 2026 | 4.6〜4.7 | サーバー用の共通の入口 `nuxt/server` を追加 |

Next.js がサーバーコンポーネントへ大きく舵を切ったのに対し、Nuxt は「**サーバーで描画し、ブラウザで同じ部品が動き出す**」という従来の形を軸にしている。新しく覚えることが少ない。

---

## 3. 文法

### Step 1: ディレクトリ

```
app/
├── app.vue              全体の枠
├── pages/
│   ├── index.vue        /
│   └── journals/[id].vue  /journals/3 など
├── components/          自動 import される部品
└── composables/         自動 import される useXxx
server/
└── api/
    ├── trial-balance.get.ts   GET  /api/trial-balance
    └── journals.post.ts       POST /api/journals
shared/                  アプリとサーバーの両方で使うコード
```

サーバー用のファイルは、名前の `.get` や `.post` で受け付けるメソッドが決まる。

### Step 2: 自動 import

```vue
<script setup lang="ts">
const count = ref(0)              // import { ref } from "vue" が要らない
const route = useRoute()
</script>

<template>
  <TrialBalance :rows="[]" />     <!-- components/TrialBalance.vue -->
</template>
```

書く量は減るが、「これはどこから来たのか」がコードから見えにくい。エディタの補完と「定義へ移動」に頼る。学習中は、Vue のものか Nuxt のものかを意識して区別するとよい。

### Step 3: API を作る

```ts
// server/api/hello.get.ts
import { defineHandler } from "nuxt/server"

export default defineHandler(() => {
  return { message: "こんにちは" }      // そのまま JSON になる
})
```

少し前の記事では `defineEventHandler` を import なしで使っている。今も動く書き方で、考え方は同じ。

### Step 4: `useFetch` と `$fetch`

| | `useFetch` | `$fetch` |
|---|---|---|
| 使う場所 | 部品の準備（`<script setup>` の直下） | クリックや送信の処理の中 |
| 役目 | 最初の表示に必要なデータを取る | 操作に応じて 1 回送る |
| 二重取得 | 防ぐ | 防がない |

```ts
const { data, error, refresh } = await useFetch("/api/hello")
// data.value?.message は string 型 ← API の戻り値から推論される
```

サーバーで描画するとき、部品は**サーバーとブラウザで 2 回**準備される。直下で `$fetch` を呼ぶと、通信も 2 回になる。`useFetch` はサーバーで取った結果を HTML に添えて渡し、ブラウザでは使い回す。

### Step 5: `useState` — 部品をまたぐ状態

```ts
const month = useState("month", () => 12)
```

React の `useState` とは**別物**。鍵（`"month"`）が同じなら、どの部品からも同じ値が見える。

部品の外に `const month = ref(12)` と書いて共有してはいけない。サーバーでは 1 つの変数を**全利用者で共有**してしまい、他人のデータが見える事故になる。会計アプリでは致命的。

### Step 6: ページごとの描画方法

```ts
// nuxt.config.ts
export default defineNuxtConfig({
  routeRules: {
    "/about": { prerender: true },       // ビルド時に HTML を作る
    "/admin/**": { ssr: false },         // ブラウザだけで描画
  },
})
```

---

## 4. 会計の例

`ledger.ts` は両方で使うので `shared/ledger.ts` に置き、`#shared/ledger` として読み込む。

### 保存場所: `server/utils/store.ts`

```ts
import { JOURNALS, type Journal } from "#shared/ledger"

export const journals: Journal[] = [...JOURNALS]     // 学習用にメモリ上。本番では DB
```

（Step 5 の「共有してはいけない」は利用者ごとの状態の話。帳簿は全員で共有するものなので、置き方としてはこれでよい。ただし再起動で消える。）

### 試算表: `server/api/trial-balance.get.ts`

```ts
import { defineHandler } from "nuxt/server"
import { trialBalance } from "#shared/ledger"
import { journals } from "../utils/store"

export default defineHandler(() => trialBalance(journals))
```

### 登録: `server/api/journals.post.ts`

```ts
import { defineHandler, readBody } from "nuxt/server"
import { findErrors, toJournal, type SimpleEntry } from "#shared/ledger"
import { journals } from "../utils/store"

export default defineHandler(async (event) => {
  const entry = await readBody<SimpleEntry>(event)   // 型は宣言だけ。形の検査は省略
  const journal = toJournal(entry)

  const errors = findErrors(journal)
  if (errors.length > 0) {
    event.res.status = 422
    return { errors }
  }

  journals.push(journal)
  event.res.status = 201
  return { errors: [] as string[] }
})
```

実務では `readValidatedBody` に [Zod](20-express.md#4-会計の例) のスキーマなどを渡し、形も確かめる。

### ページ: `app/pages/index.vue`

```vue
<script setup lang="ts">
import { ACCOUNTS, EMPTY_ENTRY, sumOf, yen, type SimpleEntry } from "#shared/ledger"

const { data: rows, refresh } = await useFetch("/api/trial-balance", { default: () => [] })

const entry = ref<SimpleEntry>({ ...EMPTY_ENTRY })
const errors = ref<string[]>([])
const pending = ref(false)

async function submit() {
  pending.value = true
  try {
    const result = await $fetch("/api/journals", {
      method: "POST",
      body: entry.value,
      ignoreResponseError: true,        // 422 でも例外にせず、本文を受け取る
    })
    errors.value = result.errors
    if (errors.value.length > 0) return

    entry.value = { ...EMPTY_ENTRY }
    await refresh()                     // 試算表を取り直す
  } finally {
    pending.value = false
  }
}
</script>

<template>
  <main>
    <h1>仕訳帳</h1>
    <form @submit.prevent="submit">
      <input v-model="entry.date" type="date" required />
      <input v-model="entry.memo" placeholder="摘要" required />
      <label>借方
        <select v-model="entry.debitCode">
          <option v-for="a in ACCOUNTS" :key="a.code" :value="a.code">{{ a.name }}</option>
        </select>
      </label>
      <input v-model.number="entry.debitAmount" type="number" aria-label="借方金額" />
      <label>貸方
        <select v-model="entry.creditCode">
          <option v-for="a in ACCOUNTS" :key="a.code" :value="a.code">{{ a.name }}</option>
        </select>
      </label>
      <input v-model.number="entry.creditAmount" type="number" aria-label="貸方金額" />
      <button :disabled="pending">登録</button>
      <p v-for="msg in errors" :key="msg" role="alert">{{ msg }}</p>
    </form>

    <table>
      <caption>残高試算表</caption>
      <tbody>
        <tr v-for="r in rows" :key="r.code">
          <td>{{ r.side === "debit" ? yen(r.amount) : "" }}</td>
          <td>{{ r.name }}</td>
          <td>{{ r.side === "credit" ? yen(r.amount) : "" }}</td>
        </tr>
      </tbody>
      <tfoot>
        <tr>
          <td>{{ yen(sumOf(rows, "debit")) }}</td><td>合計</td><td>{{ yen(sumOf(rows, "credit")) }}</td>
        </tr>
      </tfoot>
    </table>
  </main>
</template>
```

最初の合計は 550,000 / 550,000。この表は**サーバーが返す HTML に既に入っている**ので、JS が動く前から見える。

流れ:

```
最初の表示:  サーバーで useFetch → 表入りの HTML → ブラウザで動き出す
登録:        $fetch で POST → 検査・保存 → refresh で試算表を取り直す
```

---

## 5. 比較と選びどころ

### Next.js との対応表

| したいこと | [Next.js](03-nextjs.md) | Nuxt |
|---|---|---|
| ページ | `app/trial-balance/page.tsx` | `app/pages/trial-balance.vue` |
| API | `app/api/journals/route.ts` | `server/api/journals.post.ts` |
| 最初のデータ | サーバーコンポーネントで `await` | `useFetch` |
| 更新 | Server Actions（関数を呼ぶ） | `$fetch` で API を呼ぶ |
| 更新後の再取得 | `updateTag` など | `refresh()` |
| サーバーだけのコード | 部品ごとに分ける | `server/` に置く |
| import | 書く | 自動（書いてもよい） |

境界の引き方が違う。Next.js は**部品単位**でサーバーとブラウザを分け、送る JS を減らす。Nuxt は**ディレクトリ単位**で分け、部品は両方で動く。後者のほうが「どこで動くか」を考える場面が少ない。

### 他の技術と

- [Vue](31-vue.md) だけ（Vite）で足りるか: ログイン後にしか使わない社内ツールなら足りることが多い
- [Astro](41-astro.md): 読み物が中心で、動く部分が少しならこちら
- SvelteKit（[Svelte](33-svelte.md)）: 立場は同じで、土台が Svelte

### 選ばれる場面 / 選ばれない場面

- **向く**: Vue を使うチームの Web サイト・アプリ全般、画面と API を 1 つにまとめたいとき
- **向かない**: React の資産が必要なとき、Vue をまだ知らないとき（自動 import が多く、Vue と Nuxt の区別が付きにくい）

---

## 6. 理解度チェック

1. Nuxt が Next.js の直後に作られたのはなぜか。
2. `<script setup>` の直下で `$fetch` を使うと、なぜ通信が 2 回になるか。
3. 部品の外に書いた `const user = ref(null)` が、サーバーで危険なのはなぜか。
4. Nuxt の `useState` と React の `useState` の違いは何か。
5. 登録の後に `refresh()` を呼ばないと、画面はどうなるか。
6. サーバーとブラウザの境界の引き方は、Next.js と Nuxt でどう違うか。

### Rust ではどうか

Step 5 の「うっかり全利用者で共有してしまう」事故は、Rust では起こしにくい。サーバーで共有する状態は `Arc<Mutex<_>>` のように**共有することを型に書く**必要があり、書き換えられる全体共通の変数を普通には作れないため（[`rust-concurrency.md`](../../rust/notes/rust-concurrency.md)）。
