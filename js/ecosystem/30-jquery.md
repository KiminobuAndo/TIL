# jQuery — ブラウザの差を隠して DOM を短く書く

> **位置**: DOM 操作のライブラリ。今から新規に選ぶことは少ないが、**なぜ React や Vue が必要になったか**を理解する鍵になる。
> **前提ノート**: [JavaScript](00-javascript.md)。DOM の基本は `js/dom/browser/` の step1〜5
> **注記**: 例文は未実行。jQuery 4 系を想定。TypeScript ではなく素の JS で書く。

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
| 分類 | DOM 操作・イベント・通信のライブラリ |
| 登場 | 2006 年、John Resig |
| 合言葉 | "write less, do more"（少なく書いて、多くをこなす） |
| 使い方 | `<script>` で読み込むだけ。ビルド不要 |

特徴:

1. **`$` で選んで、つなげて操作する**
2. **まとめて扱う**: 選ばれた要素が 0 個でも 100 個でも、同じ書き方
3. **ブラウザの差を吸収**: 同じコードがどのブラウザでも動く
4. **状態の仕組みはない**: データと画面を合わせるのは自分の仕事

---

## 2. 変遷

### なぜ生まれたか

2006 年頃は、Internet Explorer と Firefox などで JS の書き方が違った。クリックの処理を登録するだけでこうなる。

```js
if (el.addEventListener) el.addEventListener("click", handler)   // 標準
else el.attachEvent("onclick", handler)                          // 当時の IE
```

通信（Ajax）も要素の選択も同じ状況だった。CSS と同じ書き方で要素を選ぶ `querySelector` もまだ無い。jQuery は次の 1 行で、この差をすべて隠した。

```js
$("#register").on("click", handler)
```

### 標準になって役目を終える

jQuery の便利さは、後にブラウザの標準機能として取り込まれていく。

| jQuery | 今の標準 |
|---|---|
| `$(".row")` | `document.querySelectorAll(".row")` |
| `.addClass("ng")` | `el.classList.add("ng")` |
| `.on("click", f)` | `el.addEventListener("click", f)` |
| `$.ajax` / `$.getJSON` | `fetch` |
| `.animate()` | CSS の `transition` / Web Animations API |

| 時期 | 出来事 |
|---|---|
| 2006 | 公開。数年で事実上の標準に |
| 2009〜15 | ブラウザの標準機能が追いつく |
| 2013〜 | React・Vue などが「状態から画面を作る」考え方を広める |
| 2026 | **4.0**。約 10 年ぶりのメジャー版。IE 10 以前の対応や古い API を削除 |

**成功しすぎて、標準に吸収された**ライブラリと言える。それでも WordPress をはじめ、動いているサイトは今も非常に多い。

### 残った問題 → 次の技術へ

差を隠すことは解決したが、「データが変わるたびに DOM を手で直す」ことは残った。4 章でそれを体験する。

---

## 3. 文法

### Step 1: 選ぶ

```js
$("#memo")              // id
$(".line")              // class
$("table tbody tr")     // CSS と同じ
$row.find("td")         // 見つけた要素の中から
```

返るのは DOM 要素ではなく **jQuery オブジェクト**（要素の集まりを包んだもの）。変数名の先頭に `$` を付けて区別する習慣がある。

**見つからなくてもエラーにならない**。0 個に対する操作は何も起きずに終わるので、綴りの間違いに気づきにくい。

### Step 2: 読む・書く

同じメソッドが、引数なしなら読み取り、ありなら書き込みになる。

```js
$("#memo").val()                 // 入力欄の値を読む（必ず文字列）
$("#memo").val("現金売上")        // 書く
$("#total").text("550,000")      // 文字として入れる
$("#total").html("<b>…</b>")     // HTML として入れる
```

利用者の入力を `.html()` に渡すと、`<script>` などが動いてしまう（XSS）。**文字は必ず `.text()`**。React や Vue は既定で文字として扱うため、この事故が起きにくい。

### Step 3: つなげる

```js
$("#error")
  .text("貸借が一致しません")
  .addClass("ng")
  .show()
```

書き込みのメソッドは自分自身を返すので、続けて呼べる（メソッドチェーン）。

### Step 4: イベント

```js
$("#journal-form").on("submit", (e) => {
  e.preventDefault()              // ページの再読み込みを止める
})

// 委譲: 後から追加された行にも効く
$("#journals").on("click", ".delete", function () {
  $(this).closest("tr").remove()  // this はクリックされた要素
})
```

委譲の例ではアロー関数を**使わない**。`this` を jQuery に決めてもらうため（S4）。`e.currentTarget` を使えばアロー関数でも書ける。

### Step 5: 作って足す

```js
const $tr = $("<tr>").append(
  $("<td>").text("現金"),
  $("<td>").text("30,000"),
)
$("tbody").append($tr)
```

### Step 6: 通信

```js
const rows = await $.getJSON("/trial-balance")   // await できる
```

`fetch` と違い、404 や 500 のときは失敗（例外）になる。

---

## 4. 会計の例

[JavaScript のノート](00-javascript.md#4-会計の例)の `ACCOUNTS`・`JOURNALS`・`findErrors`・`trialBalance`・`sumOf`・`yen` を `ledger.js` にまとめ、`export` しておく。

```html
<!doctype html>
<html lang="ja">
<meta charset="utf-8">
<title>仕訳帳</title>

<h1>仕訳帳（<span id="count"></span> 件）</h1>
<form id="journal-form">
  <input type="date" id="date" value="2026-12-28" required>
  <input id="memo" placeholder="摘要" required>
  <label>借方 <select id="debit-code" class="account"></select></label>
  <input type="number" id="debit-amount" value="0" aria-label="借方金額">
  <label>貸方 <select id="credit-code" class="account"></select></label>
  <input type="number" id="credit-amount" value="0" aria-label="貸方金額">
  <button>登録</button>
</form>
<ul id="errors"></ul>

<table>
  <caption>残高試算表</caption>
  <tbody id="rows"></tbody>
  <tfoot><tr><td id="debit-total"></td><td>合計</td><td id="credit-total"></td></tr></tfoot>
</table>

<script src="https://code.jquery.com/jquery-4.0.0.min.js"></script>
<script type="module" src="./app.js"></script>
</html>
```

```js
// app.js（$ は上の <script> が用意した全体共通の変数）
import { ACCOUNTS, JOURNALS, findErrors, sumOf, trialBalance, yen } from "./ledger.js"

const journals = [...JOURNALS]

for (const a of ACCOUNTS) {
  $(".account").append($("<option>").val(a.code).text(a.name))
}
$("#debit-code").val("100")
$("#credit-code").val("400")

// 画面 → データ
function readForm() {
  return {
    date: $("#date").val(),
    memo: $("#memo").val(),
    lines: [
      { code: $("#debit-code").val(), side: "debit", amount: Number($("#debit-amount").val()) },
      { code: $("#credit-code").val(), side: "credit", amount: Number($("#credit-amount").val()) },
    ],
  }
}

// データ → 画面。どこを書き換えるかを全部自分で並べる
function render() {
  const rows = trialBalance(journals)
  $("#count").text(journals.length)
  $("#rows").empty().append(
    rows.map((r) =>
      $("<tr>").append(
        $("<td>").text(r.side === "debit" ? yen(r.amount) : ""),
        $("<td>").text(r.name),
        $("<td>").text(r.side === "credit" ? yen(r.amount) : ""),
      ),
    ),
  )
  $("#debit-total").text(yen(sumOf(rows, "debit")))
  $("#credit-total").text(yen(sumOf(rows, "credit")))
}

function showErrors(errors) {
  $("#errors").empty().append(errors.map((msg) => $("<li>").text(msg)))
}

$("#journal-form").on("submit", (e) => {
  e.preventDefault()
  const journal = readForm()
  const errors = findErrors(journal)
  showErrors(errors)
  if (errors.length > 0) return

  journals.push(journal)
  render()                         // ← 忘れると、データだけ増えて画面は古いまま
  $("#memo").val("")
})

render()                           // 最初の表示。合計は 550,000 / 550,000
```

`import` を使うので、ファイルを直接開くのではなく、簡単な HTTP サーバーを通して開く。

### ここから React の必要性が見える

この例は `render()` で全部を作り直すという工夫をしている。実際の jQuery のコードでは、処理ごとに必要な所だけを直す書き方が多かった。

```js
$("#count").text(Number($("#count").text()) + 1)   // DOM の文字を読んで、1 足して、書き戻す
```

こうなると**正しいデータが DOM の中にしか無い**。削除・訂正・取り込みと機能が増えるたびに、件数・一覧・試算表・合計の直し忘れが起きる。

`render()` で全部を作り直す方式を突き詰め、しかも「入力中の文字や位置が消えない」「速い」ようにしたものが [React](02-react.md) だと考えると、つながりが分かりやすい。

---

## 5. 比較と選びどころ

### 同じ画面を作るときの違い

| | jQuery | [React](02-react.md) | [Vue](31-vue.md) | [Angular](32-angular.md) | [Svelte](33-svelte.md) |
|---|---|---|---|---|---|
| 書くこと | どう書き換えるか | 状態ならどう見えるか | 同左 | 同左 | 同左 |
| 入力欄の値 | `.val()` で読みに行く | 状態と結ぶ | `v-model` | `[formField]` | `bind:value` |
| 画面の更新 | 自分で呼ぶ | 自動 | 自動 | 自動 | 自動 |
| 部品化 | プラグイン | コンポーネント | コンポーネント | コンポーネント | コンポーネント |
| ビルド | 不要 | 普通は必要 | 普通は必要（無しでも可） | 必要 | 必要 |

### 混ぜるときの注意

React などが管理している DOM を jQuery で書き換えると、React の知らない変更になり、次の描画で消えたり壊れたりする。移行の途中では、**ページの中で担当する範囲を分ける**。

### 選ばれる場面 / 選ばれない場面

- **向く**: 既に jQuery で動いているサイトの保守、WordPress のテーマ、jQuery のプラグインを使う小さな機能
- **向かない**: 新規の開発全般。小さな動きなら素の JS で足り、大きな画面なら React や Vue を使う

---

## 6. 理解度チェック

1. jQuery が 2006 年に必要とされた理由は何か。今その理由が弱くなったのはなぜか。
2. 利用者の入力を `.html()` で表示すると何が危険か。
3. `$("#memmo").val()` のように id を間違えたとき、何が起きるか。
4. 4 章で `render()` の呼び出しを忘れると、画面とデータはどうなるか。
5. 委譲（`.on("click", ".delete", ...)`）を使わないと、後から足した行で何が起きるか。
6. 「正しいデータが DOM の中にしか無い」状態の問題を、帳簿のたとえで説明せよ。

### Rust ではどうか

Rust から DOM を触るには `web-sys` を使う。`query_selector` は `Result<Option<Element>, JsValue>` を返すので、「見つからなかった」場合を書かないと先へ進めない。jQuery の「0 個でも黙って何もしない」とは正反対の設計で、短さと気づきやすさのどちらを取るかの違いがよく表れている。
