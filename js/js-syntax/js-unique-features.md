# JS だけの文法 — 他の言語にない挙動を先に押さえる

> マトリクスでいうと**言語固有層（S1〜S5）**を中心に、言語普遍層のうち JS だけ挙動が違うもの（L1 の数値型、L4 の `var`、L6 の配列）を扱う。
> 「他の言語と同じように書けるところ」は扱わない。**JS を書いていて「え？」となる箇所**だけを集めている。
> 各章の最後に「**実務では →**」として [`js-modern-practice.md`](js-modern-practice.md) の該当章へのリンクを置いた。このファイルでは純粋な JS の挙動を、向こうでは TypeScript・React・lint を使う今の書き方を説明する。
> 実行結果は ECMAScript の仕様どおりの値（Node.js 22 / Chrome で同じ結果になる）。手元に Node.js が入ったら、REPL（`node`）かブラウザの DevTools で**必ず自分で打って確かめる**こと。
> マトリクス（`js-3layer-matrix.md`）には**このファイルを写さず**、自分の言葉で書くこと。

---

## 目次

0. [前提: JS はなぜ「こう」なのか](#0-前提-js-はなぜこうなのか)
1. [暗黙の型変換と `==`（S5）](#1-暗黙の型変換と-s5)
2. [数値は 1 種類しかない（L1）](#2-数値は-1-種類しかないl1)
3. [「無い」が 2 つある: `null` と `undefined`](#3-無いが-2-つある-null-と-undefined)
4. [巻き上げ・TDZ・`var`（S3）](#4-巻き上げtdzvars3)
5. [`this` は呼び出し方で決まる（S4）](#5-this-は呼び出し方で決まるs4)
6. [プロトタイプ継承 — `class` の正体（S1）](#6-プロトタイプ継承--class-の正体s1)
7. [関数もオブジェクト](#7-関数もオブジェクト)
8. [配列の正体はオブジェクト（L6）](#8-配列の正体はオブジェクトl6)
9. [イベントループとマイクロタスク（S2）](#9-イベントループとマイクロタスクs2)
10. [自動セミコロン挿入とタグ付きテンプレート（L0）](#10-自動セミコロン挿入とタグ付きテンプレートl0)
11. [理解度チェック](#11-理解度チェック)

---

## 0. 前提: JS はなぜ「こう」なのか

JS の不思議な挙動は、ほぼすべて次の 3 つで説明がつく。

| 理由 | 内容 | 生まれた挙動 |
|---|---|---|
| **10 日で設計された**（1995） | ブラウザで「ちょっと動かす」ための言語として急いで作られた | 暗黙の型変換、`typeof null === "object"` |
| **エラーで止めない方針** | Web ページは素人が書く。止まるより何か表示した方がよい | `undefined` を返して続行、型変換で無理やり計算 |
| **後方互換を絶対に壊さない**（"Don't break the web"） | 一度ブラウザに入った挙動は、過去のサイトのために直せない | 古い挙動（`var`, `==`）は残したまま、新しい書き方（`let`, `===`）を**追加**する |

3 つ目が特に大事。JS は「悪い機能を消す」のではなく「良い機能を足す」ことで進化してきた。だから**同じことを書く方法が複数あり、そのうち古いほうは使わない**、という知識が必要になる。このファイルの各章は、ほとんどが「古い方の罠」と「新しい方の書き方」の組み合わせになっている。

---

## 1. 暗黙の型変換と `==`（S5）

### 演算子が勝手に型を変える

```js
1 + "2"        // "12"   ← + は片方が文字列なら文字列連結
"3" * "4"      // 12     ← * は数値にしかならないので数値に変換
"10" - 1       // 9
true + 1       // 2      ← true は 1 に変換
[] + []        // ""     ← 配列は文字列 "" に変換される
[] + {}        // "[object Object]"
```

`+` だけが「数値の足し算」と「文字列の連結」の 2 つの意味を持つ。片方が文字列（またはオブジェクト）なら連結、両方数値なら足し算。それ以外の算術演算子は常に数値に変換する。

### `==` は型を揃えてから比べる

```js
0 == ""            // true
0 == "0"           // true
"" == "0"          // false   ← 推移律が成り立たない
"0" == false       // true
[] == false        // true
null == undefined  // true
null == 0          // false
null >= 0          // true    ← 比較演算子は別のルールで null を 0 に変換する
```

`==` の変換ルールは仕様で 10 段階ほどあり、覚える価値はない。**`===`（厳密等価）だけを使う**のが答え。`===` は型が違えば必ず `false` になる。

唯一の例外として、`x == null` は「`null` か `undefined` か」を 1 回で判定するイディオムとして使われることがある（第 3 章）。

### truthy / falsy

`if` や `&&` / `||` は値を真偽値に変換する。**falsy（偽として扱われる値）は次の 8 つだけ**で、それ以外はすべて truthy。

```js
false, 0, -0, 0n, "", null, undefined, NaN
```

```js
if ([]) console.log("空配列は truthy")    // 表示される
if ({}) console.log("空オブジェクトも truthy") // 表示される
if ("0") console.log("文字列 '0' も truthy")  // 表示される
```

Python では空リストは偽だが、JS では真。他言語から来ると最もハマるところ。

### `NaN` と `Object.is`

```js
NaN === NaN           // false   ← 自分自身と等しくない唯一の値
Number.isNaN(NaN)     // true    ← NaN の判定はこれを使う
Object.is(NaN, NaN)   // true
Object.is(0, -0)      // false   ← === では true
```

`Object.is` は「本当に同じ値か」を判定する。`===` との違いはこの 2 点だけ。

### `typeof` の歴史的なバグ

```js
typeof 1            // "number"
typeof "a"          // "string"
typeof undefined    // "undefined"
typeof null         // "object"    ← 初期実装のバグ。互換性のため直せない
typeof []           // "object"    ← 配列の判定は Array.isArray
typeof function(){} // "function"
```

> **Rust では**: 型変換は `as` や `From` で必ず明示する。`1 + "2"` はコンパイルエラー。等価比較は `PartialEq` を実装した同じ型の間でしかできない。

**実務では →** [`js-modern-practice.md` §1](js-modern-practice.md#1-型変換と-)

---

## 2. 数値は 1 種類しかない（L1）

JS の `number` は**すべて 64 ビット浮動小数点数**（IEEE 754 倍精度）。整数型は無い。

```js
0.1 + 0.2              // 0.30000000000000004
0.1 + 0.2 === 0.3      // false
1 / 0                  // Infinity    ← エラーにならない
"abc" * 1              // NaN         ← エラーにならない
Number.MAX_SAFE_INTEGER // 9007199254740991  (2^53 - 1)
2 ** 53 + 1            // 9007199254740992  ← 1 足したのに変わらない
```

整数として正確に扱えるのは ±2^53 - 1 まで。それを超える整数には `bigint`（末尾に `n`）を使う。

```js
2n ** 53n + 1n         // 9007199254740993n
1n + 1                 // TypeError: Cannot mix BigInt and other types, use explicit conversions
```

`bigint` と `number` は混ぜられない（JS にしては珍しく、ここは暗黙変換しない）。

### 文字列 → 数値の変換も複数ある

```js
Number("42px")      // NaN      ← 全体が数値でないと NaN
parseInt("42px")    // 42       ← 先頭から読めるところまで
parseInt("0.5")     // 0
Number("")          // 0        ← 空文字は 0 になる（罠）
Number(" 12 ")      // 12       ← 前後の空白は無視
```

> **Rust では**: `i32` / `u64` / `f64` など幅と符号ごとに型があり、オーバーフローは debug ビルドで panic する。`"42px".parse::<i32>()` は `Err` を返す。

**実務では →** [`js-modern-practice.md` §2](js-modern-practice.md#2-数値)

---

## 3. 「無い」が 2 つある: `null` と `undefined`

| 値 | 意味 | 誰が入れるか |
|---|---|---|
| `undefined` | まだ値が決まっていない | **JS が自動で**入れる（未初期化の変数、存在しないプロパティ、`return` の無い関数） |
| `null` | 意図的に「無い」 | **プログラマが明示的に**入れる |

```js
let a;              // a は undefined
const obj = {};
obj.missing         // undefined   ← エラーにならない
obj.missing.x       // TypeError: Cannot read properties of undefined (reading 'x')
function f() {}
f()                 // undefined
```

存在しないプロパティを読んでもエラーにならず、**その次の `.` で初めて落ちる**。エラーの位置と原因の位置がずれるのが JS のデバッグを難しくしている。

### `?.` と `??`（ES2020）

```js
const user = { profile: null };

user.profile?.name          // undefined   ← null / undefined なら、その先を読まずに undefined
user.getName?.()            // undefined   ← メソッドが無ければ呼ばない

const count = 0;
count || 10                 // 10   ← || は falsy（0, "" も）を全部置き換える
count ?? 10                 // 0    ← ?? は null / undefined だけを置き換える
```

`||` でデフォルト値を入れると、`0` や `""` という**正しい値まで潰してしまう**。デフォルト値には `??` を使う。

> **Rust では**: `null` 自体が存在せず、`Option<T>` で「無いかもしれない」を型に書く。`?.` に相当するのは `Option::and_then` や `?` 演算子、`??` に相当するのは `unwrap_or`。

**実務では →** [`js-modern-practice.md` §3](js-modern-practice.md#3-null-と-undefined)

---

## 4. 巻き上げ・TDZ・`var`（S3）

### 宣言が「上に持ち上がる」

```js
console.log(x)   // undefined   ← エラーにならない
var x = 1

console.log(y)   // ReferenceError: Cannot access 'y' before initialization
let y = 1

hello()          // "hello"     ← 関数宣言は本体ごと持ち上がる
function hello() { console.log("hello") }
```

JS はコードを実行する前に、スコープ内の宣言をすべて先に登録する。これが**巻き上げ（hoisting）**。

| 宣言 | 登録時の状態 | 宣言より前に読むと |
|---|---|---|
| `var` | `undefined` で初期化 | `undefined` |
| `let` / `const` / `class` | 未初期化（TDZ） | `ReferenceError` |
| `function` 宣言 | 関数本体まで初期化 | 呼べる |

`let` / `const` も巻き上げられてはいる。宣言の行に到達するまでの「触るとエラーになる区間」を **TDZ（Temporal Dead Zone）** と呼ぶ。

### `var` は関数スコープ

```js
if (true) {
  var a = 1
  let b = 2
}
console.log(a)  // 1   ← var はブロック {} を無視する
console.log(b)  // ReferenceError: b is not defined
```

### ループとクロージャ — `var` の最も有名な罠

```js
for (var i = 0; i < 3; i++) {
  setTimeout(() => console.log(i))
}
// 3, 3, 3

for (let j = 0; j < 3; j++) {
  setTimeout(() => console.log(j))
}
// 0, 1, 2
```

`var i` はループ全体で 1 つの変数。3 つのクロージャが**同じ `i` を共有**し、実行される頃には `i` は 3 になっている。`let` は**周回ごとに新しい束縛を作る**という特別ルールがあるので、それぞれのクロージャが別の `j` を掴む。

> **Rust では**: 宣言より前の使用はコンパイルエラー。ループ変数をクロージャで掴むには `move` で値をコピーするので、この罠は起きない（`rust-closures.md` §3）。

**実務では →** [`js-modern-practice.md` §4](js-modern-practice.md#4-変数宣言とクロージャ)

---

## 5. `this` は呼び出し方で決まる（S4）

多くの言語では `this` / `self` は「そのメソッドを定義したクラスのインスタンス」で固定。JS では**関数をどう呼んだか**で毎回決まる。

```js
"use strict"   // ES Modules と class の中は自動で strict モード

const counter = {
  count: 0,
  inc() { this.count++; return this.count },
}

counter.inc()           // 1        ← obj.method() と呼ぶと this = obj

const inc = counter.inc
inc()                   // TypeError: Cannot read properties of undefined (reading 'count')
                        //          ← ただの関数として呼ぶと this = undefined
```

同じ関数なのに、**取り出して呼んだだけで `this` が消える**。

### 4 つの規則 + アロー関数

| 呼び方 | `this` |
|---|---|
| `f()` | `undefined`（strict モード。非 strict では グローバルオブジェクト） |
| `obj.f()` | `obj` |
| `new F()` | 新しく作られるオブジェクト |
| `f.call(x)` / `f.apply(x)` / `f.bind(x)()` | `x` |
| **アロー関数** | **自分の `this` を持たない。外側の `this` をそのまま使う** |

### コールバックで `this` が消える

```js
class Cart {
  items = [100, 200]
  taxRate = 0.1
  totals() {
    return this.items.map(function (price) {
      return price * (1 + this.taxRate)
      // TypeError: Cannot read properties of undefined (reading 'taxRate')
    })
  }
}
new Cart().totals()
```

`map` は渡された関数を `f(price)` の形で呼ぶので、`this` が `undefined` になる（`class` の中は strict モード）。直し方は 2 つ。

```js
// (a) アロー関数にする — 外側（totals の this = Cart インスタンス）を使う
return this.items.map((price) => price * (1 + this.taxRate))

// (b) bind で固定する
return this.items.map(function (price) { return price * (1 + this.taxRate) }.bind(this))
```

今は (a) が標準。

もっとたちが悪いのは `setTimeout` や `addEventListener` に `function` を渡した場合。これらは**自分で決めた `this`**（ブラウザの `setTimeout` なら `window`、Node.js なら `Timeout` オブジェクト、`addEventListener` なら要素）を渡して呼ぶので、エラーにならず**別のオブジェクトを黙って書き換える**。

> **Rust では**: `self` はメソッドの第 1 引数として明示され、`&self` / `&mut self` / `self` の型で借用の種類まで決まる。呼び出し方で変わることはない。

**実務では →** [`js-modern-practice.md` §5](js-modern-practice.md#5-this)

---

## 6. プロトタイプ継承 — `class` の正体（S1）

JS の `class`（ES2015）は、昔からある**プロトタイプ**の仕組みの書き方を変えただけ（シンタックスシュガー）。

```js
class Animal {
  constructor(name) { this.name = name }
  speak() { return `${this.name} が鳴く` }
}
class Dog extends Animal {
  speak() { return `${this.name} がワンと鳴く` }
}

const pochi = new Dog("ポチ")

typeof Animal                                   // "function"   ← クラスは関数
Object.hasOwn(pochi, "name")                    // true    ← name はインスタンス自身が持つ
Object.hasOwn(pochi, "speak")                   // false   ← speak はインスタンスに無い
Object.getPrototypeOf(pochi) === Dog.prototype  // true
Object.getPrototypeOf(Dog.prototype) === Animal.prototype  // true
```

`pochi.speak()` を呼ぶと、JS は次の順に `speak` を探す（**プロトタイプチェーン**）。

```
pochi（自分）→ Dog.prototype → Animal.prototype → Object.prototype → null
         なし        あった！ ここで止まる
```

メソッドはインスタンスにコピーされず、**プロトタイプに 1 つだけ置かれて共有される**。

### `class` を使わずに同じものを書く

```js
const animalProto = {
  speak() { return `${this.name} が鳴く` },
}
const tama = Object.create(animalProto)   // プロトタイプを指定してオブジェクトを作る
tama.name = "タマ"
tama.speak()                              // "タマ が鳴く"
```

クラスが無くても、**オブジェクトが別のオブジェクトを直接継承できる**。これが Java / C++ などの「クラスベース」との根本的な違い。

### 組み込み型も拡張できてしまう

```js
Array.prototype.last = function () { return this[this.length - 1] }
[1, 2, 3].last()   // 3
```

全配列に一斉にメソッドが生える。動くが、**ライブラリや将来の標準と名前が衝突するので絶対にやらない**（実際に `Array.prototype.flatten` が既存ライブラリと衝突し、標準は `flat` という名前に変えられた）。

> **Rust では**: 継承は無い。共通の振る舞いは trait で表し、`impl Trait for Type` で明示的に実装する。データの再利用は継承ではなく「構造体を持つ（合成）」で行う。

**実務では →** [`js-modern-practice.md` §6](js-modern-practice.md#6-クラスと継承)

---

## 7. 関数もオブジェクト

JS の関数はオブジェクトなので、プロパティを持てる。

```js
function greet(name, greeting) {}
greet.name      // "greet"
greet.length    // 2   ← 引数の数
greet.calls = 0 // 自由にプロパティを足せる
```

### `arguments` — 古い可変長引数

```js
function sum() {
  let total = 0
  for (const n of arguments) total += n   // 宣言していない引数も arguments に入る
  return total
}
sum(1, 2, 3)   // 6
```

`arguments` は配列に似ているが配列ではない（`map` などが無い）。アロー関数には存在しない。今は**残余引数**を使う。

```js
const sum = (...nums) => nums.reduce((a, b) => a + b, 0)   // nums は本物の配列
```

### 引数の数を検査しない

```js
function f(a, b) { return [a, b] }
f(1)          // [1, undefined]   ← 足りなければ undefined
f(1, 2, 3)    // [1, 2]           ← 多ければ無視
```

> **Rust では**: 引数の数と型はコンパイル時に検査される。可変長引数は（マクロを除き）無く、スライスを渡す。

**実務では →** [`js-modern-practice.md` §7](js-modern-practice.md#7-関数)

---

## 8. 配列の正体はオブジェクト（L6）

JS の配列は「数字の文字列をキーにした、`length` が自動で伸びるオブジェクト」。

```js
const a = [1, 2, 3]
a[10] = 0
a.length       // 11
a              // [1, 2, 3, <7 empty items>, 0]   ← 穴あき配列

a.length = 1
a              // [1]       ← length を減らすと切り捨てられる

Object.keys(["x", "y"])   // ["0", "1"]  ← キーは文字列
```

範囲外アクセスもエラーにならない。

```js
[1, 2, 3][99]   // undefined
[1, 2, 3].at(-1) // 3   ← 末尾から数える（ES2022）
```

### `sort` は文字列として並べる

```js
[10, 9, 1].sort()                  // [1, 10, 9]   ← "1" < "10" < "9" の辞書順
[10, 9, 1].sort((a, b) => a - b)   // [1, 9, 10]   ← 数値は比較関数が必要
```

しかも `sort` は**元の配列を書き換える**。

### 破壊的メソッドと非破壊的メソッド

| 元を書き換える | 新しい配列を返す（ES2023〜） |
|---|---|
| `sort` | `toSorted` |
| `reverse` | `toReversed` |
| `splice` | `toSpliced` |
| `arr[i] = x` | `arr.with(i, x)` |

`push` / `pop` / `shift` / `unshift` も書き換える側。`map` / `filter` / `slice` / `concat` は新しい配列を返す。どちらなのかは名前からは分からないので覚えるしかない。

> **Rust では**: `Vec` の範囲外アクセス `v[99]` は panic、`v.get(99)` は `None`。書き換えるメソッドは `&mut self` を取るので、シグネチャを見れば分かる。

**実務では →** [`js-modern-practice.md` §8](js-modern-practice.md#8-配列)

---

## 9. イベントループとマイクロタスク（S2）

JS は**シングルスレッド**で動く。同時に実行されるコードは常に 1 つだけ。待ち時間のある処理（タイマー、通信、ファイル）は「終わったらこの関数を呼んで」とキューに積み、手が空いたら順に実行する。この仕組みが**イベントループ**。

### キューは 2 種類ある

```js
console.log(1)
setTimeout(() => console.log(2))
Promise.resolve().then(() => console.log(3))
queueMicrotask(() => console.log(4))
console.log(5)

// 1, 5, 3, 4, 2
```

```
① 今のコード（同期処理）を最後まで実行        → 1, 5
② マイクロタスクキューを空になるまで全部実行  → 3, 4   （Promise の then、queueMicrotask）
③ タスクキューから 1 つだけ実行              → 2      （setTimeout、イベント、I/O）
④ ② に戻る
```

`setTimeout(f, 0)` でも、Promise の `then` より後になる。

### `await` は「残りをマイクロタスクに回す」

```js
async function f() {
  console.log("a")
  await null
  console.log("b")   // ← ここから先は、マイクロタスクとして後で実行される
}
f()
console.log("c")

// a, c, b
```

`async` 関数は最初の `await` までは同期的に実行され、そこで呼び出し元に制御を返す。

### 重い処理は全部を止める

```js
button.addEventListener("click", () => {
  const end = Date.now() + 3000
  while (Date.now() < end) {}   // 3 秒間、画面が固まる（クリックもスクロールも効かない）
})
```

シングルスレッドなので、同期的な重い計算の間はイベントループが回らず、ブラウザ全体が止まる。

> **Rust では**: OS スレッドで本当に並列に動かせる（`rust-concurrency.md`）。`async` / `.await` は言語にあるが、イベントループに当たる実行ランタイム（tokio など）は自分で選んで入れる。JS はランタイムが言語環境に内蔵されている。

**実務では →** [`js-modern-practice.md` §9](js-modern-practice.md#9-非同期処理)

---

## 10. 自動セミコロン挿入とタグ付きテンプレート（L0）

### ASI（Automatic Semicolon Insertion）

JS はセミコロンを省略すると、改行の位置に**自動で補う**。補い方が予想と違うと事故になる。

```js
function getConfig() {
  return
  {
    debug: true
  }
}
getConfig()   // undefined   ← return の直後にセミコロンが入り、{ } は別のブロックになる
```

逆に、補ってほしいのに補われないケースもある。

```js
const a = 1
[1, 2].forEach(n => console.log(n))
// → const a = 1[1, 2].forEach(...) と解釈されて TypeError
```

行頭が `(` `[` `` ` `` で始まると前の行とつながる。

### タグ付きテンプレート

テンプレートリテラルの前に関数名を置くと、**文字列部分と埋め込み値を分けて**その関数に渡せる。

```js
function tag(strings, ...values) {
  return { strings, values }
}
const name = "ポチ"
tag`こんにちは ${name} さん`
// { strings: ["こんにちは ", " さん"], values: ["ポチ"] }
```

埋め込み値だけを加工できるので、**HTML のエスケープや SQL のパラメータ化**を「普通の文字列っぽい見た目」のまま安全に書ける。

```js
const escape = (s) => String(s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`)
const html = (strings, ...values) =>
  strings.reduce((out, str, i) => out + str + (i < values.length ? escape(values[i]) : ""), "")

html`<p>${"<script>alert(1)</script>"}</p>`
// "<p>&#60;script&#62;alert(1)&#60;/script&#62;</p>"
```

> **Rust では**: 文（statement）の区切りとしてセミコロンは必須で、しかも「最後の式にセミコロンを付けるかどうか」で戻り値が変わる。似た仕組みとしては `format!` や `sqlx::query!` のようなマクロがある。

**実務では →** [`js-modern-practice.md` §10](js-modern-practice.md#10-セミコロンとテンプレート)

---

## 11. 理解度チェック

答えを見ずに、まず予想を書いてから実行して確かめる。

1. `[] == ![]` は `true` か `false` か。理由を変換の手順で説明せよ。
2. `0.1 + 0.2 === 0.3` が `false` になる理由と、金額計算でこれを避ける方法を 2 つ挙げよ。
3. `const port = config.port || 3000` の問題点は何か。`config.port` がどんな値のときに困るか。
4. 次のコードの出力を予想せよ。
   ```js
   for (var i = 0; i < 3; i++) setTimeout(() => console.log(i))
   ```
   `var` を変えずに `0, 1, 2` と出すには、どう書き換えればよいか。
5. `const f = obj.method; f()` で `this` が `undefined` になる理由を「呼び出し方の規則」で説明せよ。
6. `class` で定義したメソッドは、インスタンスとプロトタイプのどちらに置かれるか。それを確かめるコードを書け。
7. `[5, 25, 100].sort()` の結果を予想せよ。
8. 次の出力順を予想せよ。
   ```js
   setTimeout(() => console.log("A"))
   Promise.resolve().then(() => console.log("B"))
   ;(async () => { console.log("C"); await 0; console.log("D") })()
   console.log("E")
   ```
9. 8 の 3 行目の先頭にある `;` は何のためにあるか。
10. 第 0 章の「後方互換を壊さない」という方針は、この章で見たどの挙動に表れているか。3 つ挙げよ。
