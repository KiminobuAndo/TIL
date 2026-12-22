# Vue — HTML に近いテンプレートと自動追跡

> **位置**: UI フレームワーク。「依存を自動で追いかける」リアクティビティが中心。
> **前提ノート**: [TypeScript](01-typescript.md)（`ledger.ts`）→ [React](02-react.md)（比較の基準）
> **注記**: 例文は未実行。Vue 3.5 系の Composition API と `<script setup>` を想定。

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
| 分類 | UI フレームワーク（段階的に導入できる、を掲げる） |
| 登場 | 2014 年、Evan You |
| 書き方 | `.vue` ファイル 1 つに、処理・HTML・CSS をまとめる |
| 公式の周辺ツール | Vue Router（画面遷移）、Pinia（状態の共有）、[Nuxt](40-nuxt.md)（関連プロジェクト） |

特徴:

1. **テンプレートが HTML に近い**: HTML と CSS を知っていれば読み始められる
2. **書き換えれば画面が変わる**: 値を直接変えてよい。Vue が気づく
3. **依存は自動で追跡**: 何に依存しているかを書かなくてよい
4. **少しずつ使える**: 既存ページの一部だけにも、アプリ全体にも使える

---

## 2. 変遷

### なぜ生まれたか

作者の Evan You は Google で AngularJS（初代 Angular）を使っていた。テンプレートと状態の結び付けは便利だったが、全体は重く、覚えることが多かった。「**好きな所だけを取り出した軽いもの**」として作ったのが Vue。

同じ頃の [React](02-react.md) は JSX という新しい書き方が必要だった。Vue は HTML のまま書けたため、[jQuery](30-jquery.md) から移る人やデザイナーにも受け入れられた。

### その後の流れ

| 時期 | 出来事 | 変わったこと |
|---|---|---|
| 2014 | 公開 | |
| 2016 | 2.0 | 仮想 DOM を採用 |
| 2020 | **3.0** | 追跡の仕組みを `Proxy` で書き直し。**Composition API** を追加 |
| 2022 | 3 系が既定の版に | `<script setup>` と Vite が標準的な形に |
| 2024〜 | 3.5 系 | `useTemplateRef`、props の分割代入など |

2026 年 12 月時点で次の 3.6 は公開前の段階にあり、仮想 DOM を使わない「Vapor Mode」の開発が進んでいる。

### 2 つの書き方がある

```js
// Options API（Vue 2 からの書き方）
export default {
  data() { return { memo: "" } },
  computed: { isEmpty() { return this.memo === "" } },
}
```

```ts
// Composition API（このノートで使う）
const memo = ref("")
const isEmpty = computed(() => memo.value === "")
```

Options API は「種類ごと」に置き場所が決まっている。部品が大きくなると、1 つの機能の処理が `data`・`computed`・`methods` に散らばる。Composition API は**機能ごとにまとめられ**、関数として切り出して再利用もできる。Options API も引き続き使える。

---

## 3. 文法

### Step 1: 単一ファイルコンポーネント

```vue
<script setup lang="ts">
const company = "サンプル商店"
</script>

<template>
  <h1 class="title">{{ company }} の仕訳帳</h1>
</template>

<style scoped>
.title { font-size: 1.5rem; }   /* scoped: この部品の中だけに効く */
</style>
```

`{{ }}` に式を書く。React と違い、`class` は HTML のまま書ける。

### Step 2: `ref` と `computed`

```ts
import { computed, ref } from "vue"

const journals = ref<Journal[]>([])
const rows = computed(() => trialBalance(journals.value))

journals.value.push(newJournal)     // 直接書き換えてよい → rows も画面も変わる
```

- `ref` は値を入れる**箱**。`<script>` の中では `.value` で中身に触る
- `<template>` の中では `.value` を書かない（自動で外れる）
- `computed` は、使った値が変わったときだけ計算し直す。それ以外は前回の結果を使い回す

箱が要るのは、JS では「変数への代入」を外から検知できないから。オブジェクトのプロパティ（`.value`）なら読み書きに割り込める。

### Step 3: ディレクティブ

`v-` で始まる、テンプレート専用の指示。

| 書き方 | 意味 | React では |
|---|---|---|
| `v-if="..."` / `v-else` | 条件で出し分け | 三項演算子・`&&` |
| `v-for="r in rows" :key="r.code"` | 繰り返し | `rows.map(...)` |
| `:disabled="..."`（`v-bind` の略） | 属性に式の値を入れる | `disabled={...}` |
| `@click="..."`（`v-on` の略） | イベント | `onClick={...}` |
| `v-model="memo"` | 入力欄と値を両方向で結ぶ | `value` + `onChange` |

`@submit.prevent` のように、後ろに修飾子を付けられる（`preventDefault` を呼ぶ）。

### Step 4: `reactive` — オブジェクト用

```ts
import { reactive } from "vue"

const entry = reactive({ memo: "", amount: 0 })
entry.memo = "現金売上"             // .value が要らない

let { memo } = entry               // ✗ 取り出した時点で、ただの文字列になり追跡が切れる
```

分割代入で追跡が切れるのが落とし穴。迷ったら `ref` に揃えてよい（公式も `ref` を主に勧めている）。

### Step 5: 親子のやり取り

```vue
<script setup lang="ts">
const props = defineProps<{ journals: readonly Journal[] }>()   // 親 → 子
const emit = defineEmits<{ add: [journal: Journal] }>()         // 子 → 親

function submit(j: Journal) { emit("add", j) }
</script>
```

```vue
<JournalForm :journals="journals" @add="(j) => journals.push(j)" />
```

React では「関数を props で渡す」。Vue では「イベントを発する」。

### Step 6: `watch` — 変化に応じて外へ働きかける

```ts
watch(() => journals.value.length, (n) => {
  document.title = `仕訳 ${n} 件`
})
```

React の `useEffect` に近いが、**計算できる値を求めるには使わず** `computed` を使う点も同じ。

---

## 4. 会計の例

### 親: `App.vue`

```vue
<script setup lang="ts">
import { ref } from "vue"
import JournalForm from "./JournalForm.vue"
import TrialBalance from "./TrialBalance.vue"
import { JOURNALS, type Journal } from "./ledger"

const journals = ref<Journal[]>([...JOURNALS])
</script>

<template>
  <main>
    <h1>仕訳帳（{{ journals.length }} 件）</h1>
    <JournalForm @add="(journal) => journals.push(journal)" />
    <TrialBalance :journals="journals" />
  </main>
</template>
```

### 入力: `JournalForm.vue`

```vue
<script setup lang="ts">
import { computed, ref } from "vue"
import {
  ACCOUNTS, EMPTY_ENTRY, findErrors, toJournal,
  type Journal, type SimpleEntry,
} from "./ledger"

const emit = defineEmits<{ add: [journal: Journal] }>()

const entry = ref<SimpleEntry>({ ...EMPTY_ENTRY })
const journal = computed(() => toJournal(entry.value))
const errors = computed(() => findErrors(journal.value))

function submit() {
  if (errors.value.length > 0) return
  emit("add", journal.value)
  entry.value = { ...EMPTY_ENTRY }
}
</script>

<template>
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

    <button :disabled="errors.length > 0">登録</button>
    <ul>
      <li v-for="msg in errors" :key="msg">{{ msg }}</li>
    </ul>
  </form>
</template>
```

### 表示: `TrialBalance.vue`

```vue
<script setup lang="ts">
import { computed } from "vue"
import { sumOf, trialBalance, yen, type Journal } from "./ledger"

const props = defineProps<{ journals: readonly Journal[] }>()
const rows = computed(() => trialBalance(props.journals))
</script>

<template>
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
        <td>{{ yen(sumOf(rows, "debit")) }}</td>
        <td>合計</td>
        <td>{{ yen(sumOf(rows, "credit")) }}</td>
      </tr>
    </tfoot>
  </table>
</template>
```

最初の合計は 550,000 / 550,000。

読みどころ:

- **`journals.push` で画面が変わる**。React なら新しい配列に置き換える必要があった
- `computed` が 3 段つながっている（`entry` → `journal` → `errors`）。摘要を 1 文字打つだけでも、必要な分だけ計算し直される
- `v-model.number` で数値にする。空欄のときは空文字のまま残るが、`findErrors` が「整数でない」と見つける
- `{ ...EMPTY_ENTRY }` とコピーしている。そのまま入れると、入力のたびに共通の初期値を書き換えてしまう

---

## 5. 比較と選びどころ

### React との対応表

| 考え方 | [React](02-react.md) | Vue |
|---|---|---|
| 状態 | `useState` | `ref` / `reactive` |
| 計算した値 | そのまま計算（または `useMemo`） | `computed` |
| 更新 | 新しい値に置き換え | 直接書き換え |
| 部品の関数の実行 | 描画のたびに毎回 | **最初の 1 回だけ** |
| 画面 | JSX | テンプレート |
| 子から親へ | 関数を渡す | `emit` |
| 処理の再利用 | カスタム Hook | コンポーザブル（`useXxx`） |
| メタフレームワーク | [Next.js](03-nextjs.md) | [Nuxt](40-nuxt.md) |

「実行が最初の 1 回だけ」が大きな違い。`<script setup>` は準備を 1 度行い、以後は追跡された部分だけが動く。Hook の「条件分岐の中で呼ばない」という規則や、古い値を捕まえてしまう問題が起きにくい。代わりに `.value` と「追跡が切れる」ことに気を付ける。

### 選ばれる場面 / 選ばれない場面

- **向く**: HTML / CSS に慣れた人が多いチーム、公式のツールで揃えたいとき、既存ページの一部だけを動かすとき。日本では採用例も日本語の情報も多い
- **向かない**: React 専用のライブラリや React Native が必要なとき

---

## 6. 理解度チェック

1. Vue が AngularJS から受け継いだものと、捨てたものは何か。
2. `ref` に `.value` が必要なのはなぜか。
3. `const { memo } = reactive({ memo: "" })` の `memo` を画面に出しても更新されないのはなぜか。
4. 試算表を `watch` ではなく `computed` で作るのはなぜか。
5. React では `journals.push` が不具合になり、Vue では正しく動くのはなぜか。
6. `EMPTY_ENTRY` をコピーせずに `ref(EMPTY_ENTRY)` とすると、2 回目の入力で何が起きうるか。

### Rust ではどうか

「読んだ値を自動で追跡し、変わったら計算し直す」仕組みは、Rust の Leptos が signal として備えている。ただし Rust では、共有しながら書き換えることを所有権が制限するため、signal を通して読み書きする形になる。`Proxy` のように、普通の代入へ後から割り込む機能は Rust に無い。
