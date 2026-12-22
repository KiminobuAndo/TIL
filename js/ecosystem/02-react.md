# React — 画面を「状態 → 見た目」の関数で書く

> **位置**: UI ライブラリ。P2（関数型）の考え方を画面に持ち込んだもの。クロージャ（L5）と不変更新（L6）の理解が前提。
> **前提ノート**: [JavaScript](00-javascript.md) → [TypeScript](01-typescript.md)（4 章の `ledger.ts` を使う）
> **注記**: 例文は未実行。React 19 系と TypeScript を想定。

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
| 分類 | UI ライブラリ（フレームワークではなく、画面を作る部分だけ） |
| 登場 | 2013 年に公開。Facebook（現 Meta）が開発 |
| 中心の考え | `UI = f(state)`。同じ状態なら、必ず同じ画面になる |
| 書き方 | JSX（JS の中に HTML に似た構文を書く） |

特徴:

1. **宣言的**: 「どう書き換えるか」ではなく「この状態ならこう見える」を書く
2. **コンポーネント**: 画面を関数に分け、組み合わせる
3. **単方向のデータの流れ**: データは親から子へ。子は親からもらった関数を呼んで変更を頼む
4. **守備範囲が狭い**: ルーティングやデータ取得は別のライブラリか [Next.js](03-nextjs.md) に任せる

---

## 2. 変遷

### なぜ生まれたか

[jQuery](30-jquery.md) の時代は、データが変わるたびに**対応する DOM を自分で書き換えて**いた。仕訳を 1 件足すと、次のすべてを直す必要がある。

- 仕訳の一覧に行を足す
- 試算表の該当する科目を直す
- 合計を直す
- エラー表示を消す

1 つでも忘れると画面とデータがずれる。Facebook でも同じ種類の問題（通知の数と中身が合わないなど）に悩まされていた。React の答えは「**データが変わったら、画面全体をもう一度計算する**」。毎回 DOM を全部作り直すと遅いので、画面の設計図（仮想 DOM）を前回と比べ、違う所だけを実際の DOM に反映する。

### その後の流れ

| 時期 | 出来事 | 変わったこと |
|---|---|---|
| 2013 | 公開 | JS の中に HTML を書く JSX は、当初は賛否が割れた |
| 2015 | React Native | 同じ考え方でスマホアプリも作れる |
| 2019 | **Hooks**（16.8） | `class` をやめ、関数だけで状態を持てる。`this` の混乱から解放 |
| 2022 | 18 | 優先度を付けた描画（`Suspense`・transition） |
| 2024 | 19 | フォームの Actions、サーバーコンポーネントの安定化 |
| 2025 | React Compiler 1.0 | `useMemo` などの手作業の最適化を自動化 |

### 残った問題 → 次の技術へ

React だけのアプリは、ブラウザが JS を読み込んで動かすまで画面が空になる。URL ごとの画面分けも、サーバーとのやり取りも自分で決める必要がある → [Next.js](03-nextjs.md)。

---

## 3. 文法

### Step 1: コンポーネントと JSX

コンポーネントは **JSX を返す関数**。名前は大文字で始める。

```tsx
function Greeting() {
  const company = "サンプル商店"
  return <h1 className="title">{company} の仕訳帳</h1>
}
```

- `{ }` の中には JS の**式**を書ける（文は書けない）
- `class` は JS の予約語なので `className`、`for` は `htmlFor`
- JSX はビルドすると関数呼び出しになる。HTML の文字列ではないので、値は自動でエスケープされる

### Step 2: props — 親から受け取る値

```tsx
import { yen, type BalanceRow } from "./ledger"

function BalanceLine({ row }: { row: BalanceRow }) {
  return (
    <tr>
      <td>{row.side === "debit" ? yen(row.amount) : ""}</td>
      <td>{row.name}</td>
      <td>{row.side === "credit" ? yen(row.amount) : ""}</td>
    </tr>
  )
}
```

props は読み取り専用。子が書き換えてはいけない。

### Step 3: 一覧と条件

専用の構文はなく、JS の `map` と三項演算子・`&&` を使う。

```tsx
<tbody>
  {rows.map((row) => <BalanceLine key={row.code} row={row} />)}
</tbody>

{errors.length > 0 && <p role="alert">{errors.join(" / ")}</p>}
```

- `key` は「前回のどの行と同じか」を見分ける印。行を識別できる値（科目コードなど）を使う。並び順が変わる一覧で配列の添字を使うと、入力欄の中身が別の行に移るなどの不具合になる
- `{errors.length && ...}` と書くと、0 件のとき画面に `0` と出る。必ず真偽値にする

### Step 4: `useState` — 状態

```tsx
import { useState } from "react"

function Counter() {
  const [count, setCount] = useState(0)
  return <button onClick={() => setCount(count + 1)}>{count} 件</button>
}
```

- `setCount` を呼ぶと React が関数をもう一度実行し、新しい `count` で画面を計算する
- `count` はその描画の間は変わらない（クロージャが捕まえた値）。直前の値をもとに何度も更新するなら `setCount((c) => c + 1)`

**状態は書き換えず、新しい値に置き換える**。

```tsx
journals.push(newJournal)                  // ✗ 同じ配列なので、変化に気づかない
setJournals([...journals, newJournal])     // ○ 新しい配列
```

### Step 5: 計算できるものは状態にしない

```tsx
const [journals, setJournals] = useState<Journal[]>([])
const rows = trialBalance(journals)        // ○ 描画のたびに計算するだけ
```

試算表を別の `useState` に入れると、仕訳と試算表がずれる可能性が生まれる。会計で言えば、**転記を手作業にするのと同じ**。元になるデータだけを状態にする。

### Step 6: `useEffect` — React の外とつなぐ

```tsx
useEffect(() => {
  document.title = `仕訳 ${journals.length} 件`
}, [journals.length])                      // この値が変わったときだけ実行
```

使うのは、DOM の API・タイマー・通信など **React の管理外**と同期するときだけ。「状態 A が変わったら状態 B を計算」には使わない（Step 5）。

---

## 4. 会計の例

仕訳を入力すると試算表がすぐ変わる画面。

```tsx
// App.tsx
import { useState, type ChangeEvent, type FormEvent } from "react"
import {
  ACCOUNTS, EMPTY_ENTRY, JOURNALS,
  findErrors, sumOf, toJournal, trialBalance, yen,
  type Journal, type SimpleEntry,
} from "./ledger"

export default function App() {
  const [journals, setJournals] = useState<readonly Journal[]>(JOURNALS)

  return (
    <main>
      <h1>仕訳帳</h1>
      <JournalForm onAdd={(j) => setJournals((prev) => [...prev, j])} />
      <TrialBalance journals={journals} />
    </main>
  )
}

function JournalForm({ onAdd }: { onAdd: (journal: Journal) => void }) {
  const [entry, setEntry] = useState<SimpleEntry>(EMPTY_ENTRY)

  const journal = toJournal(entry)
  const errors = findErrors(journal)       // 状態から計算する。状態には入れない

  const setText = (e: ChangeEvent<HTMLInputElement | HTMLSelectElement>) =>
    setEntry({ ...entry, [e.target.name]: e.target.value })
  const setAmount = (e: ChangeEvent<HTMLInputElement>) =>
    setEntry({ ...entry, [e.target.name]: Number(e.target.value) })

  function handleSubmit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault()                     // ページの再読み込みを止める
    if (errors.length > 0) return
    onAdd(journal)
    setEntry(EMPTY_ENTRY)
  }

  return (
    <form onSubmit={handleSubmit}>
      <input type="date" name="date" value={entry.date} onChange={setText} required />
      <input name="memo" value={entry.memo} onChange={setText} placeholder="摘要" required />

      <AccountSelect label="借方" name="debitCode" value={entry.debitCode} onChange={setText} />
      <input type="number" name="debitAmount" aria-label="借方金額"
        value={entry.debitAmount} onChange={setAmount} />

      <AccountSelect label="貸方" name="creditCode" value={entry.creditCode} onChange={setText} />
      <input type="number" name="creditAmount" aria-label="貸方金額"
        value={entry.creditAmount} onChange={setAmount} />

      <button disabled={errors.length > 0}>登録</button>
      <ul>{errors.map((msg, i) => <li key={i}>{msg}</li>)}</ul>
    </form>
  )
}

function AccountSelect(props: {
  label: string
  name: string
  value: string
  onChange: (e: ChangeEvent<HTMLSelectElement>) => void
}) {
  return (
    <label>
      {props.label}
      <select name={props.name} value={props.value} onChange={props.onChange}>
        {ACCOUNTS.map((a) => <option key={a.code} value={a.code}>{a.name}</option>)}
      </select>
    </label>
  )
}

function TrialBalance({ journals }: { journals: readonly Journal[] }) {
  const rows = trialBalance(journals)
  return (
    <table>
      <caption>残高試算表</caption>
      <thead><tr><th>借方</th><th>勘定科目</th><th>貸方</th></tr></thead>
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
  )
}
```

最初の表示では、合計が借方・貸方とも 550,000 になる。

データの流れ:

```
App（仕訳の一覧を持つ）
 ├─ JournalForm   ← onAdd を受け取る。登録時に呼んで親に頼む
 └─ TrialBalance  ← journals を受け取る。計算して表示するだけ
```

- **状態はどこに置くか**: 仕訳の一覧は、フォームと試算表の両方が使うので共通の親 `App` に置く。入力途中の値はフォームしか使わないので `JournalForm` に置く
- **登録後の処理**が「一覧に足す」だけで済む。試算表と合計は書き換えていないのに変わる
- `[e.target.name]: ...` は計算されたキー名。入力欄の `name` を `SimpleEntry` のキーと揃えている（綴りの間違いは型では見つからない）

---

## 5. 比較と選びどころ

### jQuery との対比

| 仕訳を 1 件足すとき | [jQuery](30-jquery.md) | React |
|---|---|---|
| 書くこと | 一覧・試算表・合計の DOM をそれぞれ更新 | `setJournals` を 1 回 |
| データの置き場所 | DOM に散らばりやすい | 状態 1 か所 |
| ずれる可能性 | 更新を忘れるとずれる | 状態から計算するのでずれない |

### 他の UI フレームワークと

| | React | [Vue](31-vue.md) | [Angular](32-angular.md) | [Svelte](33-svelte.md) |
|---|---|---|---|---|
| 画面の書き方 | JSX（JS の中に） | テンプレート | テンプレート | テンプレート |
| 状態の更新 | 新しい値に置き換え | 直接書き換え | signal の `set` / `update` | 直接書き換え |
| 変化の見つけ方 | コンポーネントを再実行して比較 | 読んだ場所を自動追跡 | signal で追跡 | コンパイル時の変換 + 追跡 |
| 守備範囲 | 画面のみ | 画面 + 公式の周辺ツール | 全部入り | 画面（全体は SvelteKit） |

### 選ばれる場面 / 選ばれない場面

- **向く**: 操作の多い業務画面、人とライブラリの多さを重視する開発、スマホアプリ（React Native）とも知識を共有したい場合
- **向かない**: ほぼ読むだけのページ（[Astro](41-astro.md) や素の HTML で足りる）、ライブラリ選びに時間をかけたくないチーム（Angular や Vue のほうが決まっている）

---

## 6. 理解度チェック

1. `UI = f(state)` を、試算表の画面を例に説明せよ。
2. `journals.push(j)` のあと `setJournals(journals)` としても画面が変わらないことがあるのはなぜか。
3. 試算表を `useState` で持つと何が問題か。
4. `key` に配列の添字を使うと困るのはどんなときか。
5. 仕訳の一覧の状態を `JournalForm` ではなく `App` に置くのはなぜか。
6. React が登場する前、同じ画面を作るときに起きやすかった不具合は何か。

### Rust ではどうか

「書き換えずに新しい値を作る」は React では**約束**で、破ってもエラーにならない。Rust は `mut` が無ければ書き換えられず、共有しながらの変更も借用規則が禁じる。Rust で画面を書く Leptos や Dioxus などのフレームワークもあり、JSX に似たマクロと signal を使う。
