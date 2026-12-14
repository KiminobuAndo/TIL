# 今の実務での書き方 — 「JS ではこう書けるが、実務ではこう書く」

> [`js-unique-features.md`](js-unique-features.md) の**副読本**。向こうの各章（§1〜§10）と章番号を揃えてある。
> 向こうでは「JS という言語がどう動くか」を扱い、こちらでは「**その挙動を、今の現場ではどう避けているか / どう活かしているか**」を扱う。
> 今は文法の学習中なので、TypeScript や React を**書けるようになる**ことは目的にしない。「純粋な JS の知識が、実務のどこにつながっているか」の地図として読む。
> ツールの名前は 2026 年時点でよく使われているもの。ツールは入れ替わるが、**何を防ぐために使っているか**は変わらないので、そちらを覚える。

---

## 目次

0. [今の実務の全体像](#0-今の実務の全体像)
1. [型変換と `==`](#1-型変換と-)
2. [数値](#2-数値)
3. [`null` と `undefined`](#3-null-と-undefined)
4. [変数宣言とクロージャ](#4-変数宣言とクロージャ)
5. [`this`](#5-this)
6. [クラスと継承](#6-クラスと継承)
7. [関数](#7-関数)
8. [配列](#8-配列)
9. [非同期処理](#9-非同期処理)
10. [セミコロンとテンプレート](#10-セミコロンとテンプレート)
11. [まとめ: 学習の順番への影響](#11-まとめ-学習の順番への影響)

---

## 0. 今の実務の全体像

### 素の JS をそのまま書くことは少ない

実務の Web フロントエンドは、だいたい次の層を重ねて書く。

```
┌──────────────────────────────────────────────┐
│ フレームワーク   Next.js など（ルーティング・SSR）│
├──────────────────────────────────────────────┤
│ UI ライブラリ    React（画面を関数で書く）        │
├──────────────────────────────────────────────┤
│ 言語            TypeScript（JS + 型）           │
├──────────────────────────────────────────────┤
│ 品質ツール       ESLint / Prettier / Vitest     │
├──────────────────────────────────────────────┤
│ 実行環境         ブラウザ / Node.js              │
│                 ← 最終的に動くのは、すべて JS    │
└──────────────────────────────────────────────┘
```

| 道具 | 何をしてくれるか | JS のどの罠を防ぐか |
|---|---|---|
| **TypeScript** | 変数・引数・戻り値に型を書き、実行前に検査する。ビルドすると型を消して JS になる | 型変換（§1）、`undefined` の読み出し（§3）、引数の数（§7） |
| **ESLint**（+ typescript-eslint） | 危ない書き方を警告する | `==`（§1）、`var`（§4）、Promise の放置（§9） |
| **Prettier** | 書式を自動で揃える | セミコロンの有無で悩まない（§10） |
| **React** | 画面を「状態 → 見た目」の関数として書く | `this` の混乱（§5）、DOM の手作業更新 |
| **Vite / Next.js** | 開発サーバ・ビルド・ルーティング | モジュールの扱い、TS → JS の変換 |
| **Vitest** | テストランナー | — |

**大事なのは、TypeScript も React も最終的には JS として実行される**こと。型は実行時には消えるし、React のコンポーネントもただの JS の関数。だから JS 自体の挙動（クロージャ、`this`、イベントループ）を知らないと、TS や React のバグの原因が読めない。今 JS を学んでいることは遠回りではない。

### 同じものを 2 通りで書く

クリックで数が増えるボタン。

**素の JS（DOM を直接操作）**

```html
<button id="btn">0</button>
<script>
  let count = 0
  const btn = document.querySelector("#btn")
  btn.addEventListener("click", () => {
    count++
    btn.textContent = count        // 見た目を自分で更新する
  })
</script>
```

**TypeScript + React**

```tsx
import { useState } from "react"

export function Counter({ initial = 0 }: { initial?: number }) {
  const [count, setCount] = useState(initial)   // 状態を宣言する
  return (
    <button onClick={() => setCount(count + 1)}>
      {count}                                    {/* 見た目は状態から自動で決まる */}
    </button>
  )
}
```

| 観点 | 素の JS | React |
|---|---|---|
| 考え方 | 「クリックされたら、この要素の文字をこう書き換える」（**命令的**） | 「状態が `count` のとき、画面はこう見える」（**宣言的**） |
| 画面の更新 | 自分で DOM を書き換える | 状態を変えると React が差分を反映する |
| 規模が大きくなると | 「どこで何を書き換えたか」を追えなくなる | 状態から見た目が一意に決まるので追える |

画面が小さいうちは素の JS で十分。React が効いてくるのは、状態と画面の対応が複雑になってから。`dom/` で素の DOM 操作を先にやっておくと、React が**何を肩代わりしているのか**が分かる。

---

## 1. 型変換と `==`

→ 元の章: [`js-unique-features.md` §1](js-unique-features.md#1-暗黙の型変換と-s5)

**JS ではこう書けるが**

```js
if (input == 0) { ... }               // "" でも "0" でも通る
const total = price + tax             // tax が文字列なら連結になる
```

**実務では**

- `==` は **ESLint の `eqeqeq` ルールで禁止**するのが標準。人が気をつけるのではなく、機械に止めさせる
- TypeScript は型の合わない比較をエラーにする
  ```ts
  const n: number = 1
  if (n === "1") {}
  // error TS2367: This comparison appears to be unintentional
  //   because the types 'number' and 'string' have no overlap.
  ```
- ただし **TS は `number + string` を許す**（結果は `string` 型になる）。型変換の罠がすべて消えるわけではない
- 外から来る値（フォーム入力、API のレスポンス、URL パラメータ）は**すべて文字列か不明な型**。境界で一度だけ検証・変換し、内側では正しい型だけを扱う。検証には Zod などのスキーマライブラリを使うことが多い
  ```ts
  import { z } from "zod"
  const Query = z.object({ page: z.coerce.number().int().min(1) })
  const { page } = Query.parse({ page: "3" })   // page は number の 3
  ```

---

## 2. 数値

→ 元の章: [`js-unique-features.md` §2](js-unique-features.md#2-数値は-1-種類しかないl1)

**JS ではこう書けるが**

```js
const total = 0.1 + 0.2       // 0.30000000000000004
const price = 1980 * 1.1      // 2178.0000000000005
```

**実務では**

- **金額は最小単位の整数で持つ**（円ならそのまま整数、ドルならセント）。端数処理は計算の最後に 1 回だけ、`Math.round` などで明示する
- 小数のまま正確に計算したいときは decimal.js / big.js などのライブラリを使う
- TypeScript でも `number` は 1 種類で、整数と小数を型で区別できない。「この値は整数」という保証は Zod の `.int()` などの実行時検査で補う
- 表示は `Intl.NumberFormat` に任せる
  ```js
  new Intl.NumberFormat("ja-JP", { style: "currency", currency: "JPY" }).format(1980)
  // "￥1,980"
  ```
- ID などの大きな整数（Twitter の ID など 2^53 を超えるもの）は、API では**文字列で受け渡す**のが慣習

---

## 3. `null` と `undefined`

→ 元の章: [`js-unique-features.md` §3](js-unique-features.md#3-無いが-2-つある-null-と-undefined)

**JS ではこう書けるが**

```js
function getName(user) {
  return user.profile.name        // profile が無ければ実行時に TypeError
}
```

**実務では**

- TypeScript の `strict`（中の `strictNullChecks`）を有効にすると、「無いかもしれない値」をそのまま使うとコンパイルエラーになる
  ```ts
  type User = { profile?: { name: string } }   // ? は「undefined かもしれない」
  function getName(user: User) {
    return user.profile.name
    // error TS18048: 'user.profile' is possibly 'undefined'.
  }
  function getNameSafe(user: User) {
    return user.profile?.name ?? "名無し"      // こう書かせられる
  }
  ```
  これは Rust の `Option<T>` に近い発想を、後付けで JS に入れたもの
- `null` と `undefined` のどちらを使うかはチーム内で揃える。「無い」は `undefined` に寄せ、`null` は API や DB 由来のものだけ、とするプロジェクトが多い
- **React の有名な罠**: `&&` で条件付き表示をすると、`0` がそのまま画面に出る
  ```tsx
  {items.length && <List items={items} />}     // items が空だと画面に "0" と表示される
  {items.length > 0 && <List items={items} />} // 真偽値にしてから && する
  ```
  §1 の falsy の知識（`0 && x` は `0` を返す）がそのまま効いてくる例

---

## 4. 変数宣言とクロージャ

→ 元の章: [`js-unique-features.md` §4](js-unique-features.md#4-巻き上げtdzvars3)

**JS ではこう書けるが**

```js
var total = 0
```

**実務では**

- `var` は書かない。ESLint の `no-var` / `prefer-const` で機械的に禁止し、**基本は `const`、再代入が必要なときだけ `let`**
- TypeScript は宣言前の使用をコンパイルエラーにする（`error TS2448: Block-scoped variable 'x' used before its declaration.`）
- ファイルは ES Modules（`import` / `export`）で書くので、グローバル変数を作る場面自体がほぼ無い
- **クロージャは React の中心にある**。React の関数コンポーネントは描画のたびに呼び直され、その中のイベントハンドラは「その回の描画時点の値」を掴んだクロージャになる。これを忘れると**古い値を掴み続けるバグ（stale closure）**になる
  ```tsx
  function Timer() {
    const [sec, setSec] = useState(0)
    useEffect(() => {
      const id = setInterval(() => setSec(sec + 1), 1000)   // sec は最初の 0 のまま → 1 で止まる
      // const id = setInterval(() => setSec((s) => s + 1), 1000)  // 最新の値を受け取る書き方
      return () => clearInterval(id)
    }, [])
    return <p>{sec}</p>
  }
  ```
  §4 の「`var` のループで全員が同じ `i` を掴む」とは逆向きの問題（**それぞれが古い `sec` を掴む**）だが、原因は同じ「クロージャが何を掴んでいるか」。eslint-plugin-react-hooks がこの種のミスを警告してくれる

---

## 5. `this`

→ 元の章: [`js-unique-features.md` §5](js-unique-features.md#5-this-は呼び出し方で決まるs4)

**JS ではこう書けるが**

```js
class Cart {
  totals() { return this.items.map(function (p) { return p * this.rate }) }
}
```

**実務では**

- **今の React は `this` を使わない**。昔の React はクラスでコンポーネントを書き、コンストラクタで `this.handleClick = this.handleClick.bind(this)` を並べるのが定番の儀式だった。`this` の混乱が大きな理由の一つで、関数コンポーネント + フック（`useState` など）に移行した
  ```tsx
  // 昔（クラスコンポーネント）
  class Counter extends React.Component {
    constructor(props) {
      super(props)
      this.state = { count: 0 }
      this.handleClick = this.handleClick.bind(this)   // これを忘れると this が undefined
    }
    handleClick() { this.setState({ count: this.state.count + 1 }) }
    render() { return <button onClick={this.handleClick}>{this.state.count}</button> }
  }

  // 今（関数コンポーネント）— this が出てこない
  function Counter() {
    const [count, setCount] = useState(0)
    return <button onClick={() => setCount(count + 1)}>{count}</button>
  }
  ```
- クラスを書く場合も、コールバックには**アロー関数**を渡す
- TypeScript の `strict`（中の `noImplicitThis`）は、型の分からない `this` の使用をエラーにする

---

## 6. クラスと継承

→ 元の章: [`js-unique-features.md` §6](js-unique-features.md#6-プロトタイプ継承--class-の正体s1)

**JS ではこう書けるが**

```js
Object.create(proto)
Array.prototype.last = function () { ... }
```

**実務では**

- `prototype` を直接触るコードは、アプリケーションではまず書かない。書くのは `class` か、**ただのオブジェクトと関数**
- 組み込み型の拡張は ESLint の `no-extend-native` で禁止
- React の世界では継承をほぼ使わない。コンポーネントの再利用は**合成**（コンポーネントの中にコンポーネントを入れる、`children` を渡す）とカスタムフックで行う。Rust の「継承が無く、合成と trait で組み立てる」と発想が近い
- TypeScript の `class` には `private` / `readonly` / `implements` が加わり、Java に近い書き味になる。ただし TS の `private` は**コンパイル時だけ**の制限で、実行時にも隠したいなら JS 標準の `#field` を使う
- 「データの形」を表すだけなら、クラスではなく **TypeScript の `type` / `interface` + ただのオブジェクト**で済ませることが多い
  ```ts
  type Entry = { debit: string; credit: string; amount: number }
  const e: Entry = { debit: "現金", credit: "売上", amount: 1000 }
  ```

---

## 7. 関数

→ 元の章: [`js-unique-features.md` §7](js-unique-features.md#7-関数もオブジェクト)

**JS ではこう書けるが**

```js
function sum() { /* arguments を使う */ }
f(1)          // 引数が足りなくても動く
```

**実務では**

- `arguments` は使わず残余引数 `...args`（ESLint の `prefer-rest-params`）
- TypeScript は引数の数と型を検査する。省略できる引数は `?` かデフォルト値で明示する
  ```ts
  function greet(name: string, greeting = "こんにちは") {
    return `${greeting}、${name}`
  }
  greet()   // error TS2554: Expected 1-2 arguments, but got 0.
  ```
- 引数が 3 つ以上になったら、**オブジェクト 1 つで受け取って分割代入**するのが定番（呼び出し側で引数の意味が読める）
  ```ts
  function createUser({ name, age, admin = false }: { name: string; age: number; admin?: boolean }) {}
  createUser({ name: "ポチ", age: 3 })
  ```
  React のコンポーネントが `props` をこの形で受け取るのも同じ理由

---

## 8. 配列

→ 元の章: [`js-unique-features.md` §8](js-unique-features.md#8-配列の正体はオブジェクトl6)

**JS ではこう書けるが**

```js
items.sort()
items.push(newItem)
items[99]          // undefined
```

**実務では**

- **React の状態は書き換えてはいけない**（新しい配列を作って渡す）。React は「前と同じ配列か」を参照で比べるので、`push` で中身だけ変えると変更に気づかず画面が更新されない
  ```tsx
  setItems([...items, newItem])                    // 追加
  setItems(items.filter((it) => it.id !== id))     // 削除
  setItems(items.map((it) => (it.id === id ? { ...it, done: true } : it)))  // 更新
  setItems(items.toSorted((a, b) => a.price - b.price))                    // 並べ替え
  ```
  §8 の「破壊的 / 非破壊的メソッドの区別」が、React ではバグに直結する
- `sort` には必ず比較関数を渡す。文字列の並べ替えは `a.localeCompare(b, "ja")`
- TypeScript の `noUncheckedIndexedAccess` を有効にすると、`items[i]` の型が `T | undefined` になり、範囲外アクセスの可能性を無視できなくなる
- 一覧を描画するときは、各要素に安定した `key`（ID）を付ける。配列の添字を `key` にすると、並べ替えや削除で表示が崩れる

---

## 9. 非同期処理

→ 元の章: [`js-unique-features.md` §9](js-unique-features.md#9-イベントループとマイクロタスクs2)

**JS ではこう書けるが**

```js
fetch("/api/items").then((res) => res.json()).then((data) => { ... })
saveData()          // async 関数を await せずに呼ぶ（失敗しても誰も気づかない）
```

**実務では**

- `then` の連鎖ではなく `async` / `await` で書く。エラーは `try` / `catch`
- **`await` し忘れた Promise** は、失敗しても例外がどこにも届かない。typescript-eslint の `no-floating-promises` で検出する
- 独立した処理は並べて待つ
  ```ts
  const [user, posts] = await Promise.all([fetchUser(id), fetchPosts(id)])   // 同時に投げる
  ```
- 不要になった通信は `AbortController` で取り消す（画面を離れたのに古いレスポンスで状態を上書きする事故を防ぐ）
- React でのデータ取得は、`useEffect` の中で `fetch` を手書きするより、**TanStack Query などのライブラリ**や、Next.js のサーバーコンポーネント（サーバ側で `await` してから HTML を返す）に任せることが多い。キャッシュ・再取得・読み込み中の表示・競合状態の処理を自前で書かずに済む
- 重い計算は Web Worker（ブラウザ）や worker_threads（Node.js）で別スレッドに逃がす。§9 の「シングルスレッドだから止まる」への実務の答え

---

## 10. セミコロンとテンプレート

→ 元の章: [`js-unique-features.md` §10](js-unique-features.md#10-自動セミコロン挿入とタグ付きテンプレートl0)

**JS ではこう書けるが**

```js
return
{ ok: true }
el.innerHTML = `<p>${userInput}</p>`
```

**実務では**

- セミコロンを付けるか付けないかは **Prettier に任せる**（設定で選ぶだけ）。人は考えない。Prettier は ASI で意味が変わる箇所を正しく整形するので、`return` の直後の改行のような事故も起きにくくなる
- HTML を文字列で組み立てて `innerHTML` に入れるのは **XSS（スクリプト埋め込み攻撃）の原因**。React の JSX は埋め込んだ値を**自動でエスケープ**するので、この問題が起きない。わざわざ生の HTML を入れたいときは `dangerouslySetInnerHTML` という、名前で警告している API を使わせる
  ```tsx
  <p>{userInput}</p>    // "<script>" と入力されても、文字としてそのまま表示される
  ```
- タグ付きテンプレートは**ライブラリの API として**よく見かける。自分で書くことは少ないが、§10 の仕組みを知っていれば「なぜ安全なのか」が分かる
  ```ts
  // SQL: 埋め込み値は文字列連結ではなく、パラメータとして別に送られる
  const rows = await sql`SELECT * FROM entries WHERE account = ${account}`
  ```

---

## 11. まとめ: 学習の順番への影響

| JS で学ぶこと | 実務で活きる場所 |
|---|---|
| 型変換・truthy / falsy | TS でも残る罠、React の `&&` |
| `null` / `undefined`、`?.`、`??` | TS の `strictNullChecks` を読むための前提 |
| クロージャ | React のフック（stale closure） |
| 破壊的 / 非破壊的メソッド | React の状態更新 |
| イベントループ・`async` / `await` | データ取得、`no-floating-promises` |
| `this`・プロトタイプ | 直接は使わないが、古いコード・ライブラリ・エラーを読むときに必要 |

次の順で進めると、知識が無駄にならない。

1. **今: 素の JS**（`js-unique-features.md` → マトリクス）— TS も React もここの上に乗っている
2. **素の DOM**（`js/dom/`）— React が何を肩代わりしているかを体感する
3. **TypeScript** — 「JS の罠のうち、どれが型で防げて、どれが防げないか」を確かめながら入る
4. **React** — 状態・クロージャ・非破壊的更新が分かっていれば、フックの規則に理由が付く
