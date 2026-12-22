# Angular — 大規模向けに全部入り

> **位置**: UI フレームワーク。P1（クラス）・依存の注入・signal が中心。
> **前提ノート**: [TypeScript](01-typescript.md)（`ledger.ts`）→ [React](02-react.md)（比較の基準）
> **注記**: 例文は未実行。Angular 22 系（signal と Signal Forms を使う書き方）を想定。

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
| 分類 | UI フレームワーク（全部入り） |
| 登場 | 2016 年（前身の AngularJS は 2010 年）、Google |
| 言語 | TypeScript が前提 |
| 入っているもの | 画面・フォーム・画面遷移・通信・テスト・ビルド・コード生成 |

特徴:

1. **選ばなくてよい**: ルーティングもフォームも通信も公式のものがある
2. **書き方が揃う**: 誰が書いても似た形になる
3. **依存の注入（DI）**: 部品の受け渡しを仕組みが行う
4. **計画的な更新**: 半年ごとにメジャー版。`ng update` が書き換えを手伝う

---

## 2. 変遷

### なぜ生まれたか

**AngularJS（2010）** は、HTML に `ng-model` と書くだけで入力と画面が結び付く、という体験で広まった。しかし規模が大きくなると、値が変わったかを全部調べ直す仕組みが重くなり、データの流れも追いにくくなった。

そこで Google は、互換性を捨てて **Angular（2016、バージョン 2 以降）** を作り直した。TypeScript を採用し、部品（コンポーネント）を中心にした。名前は似ているが**別物**で、移行の難しさから離れた利用者も多かった。古い記事を読むときは、まず AngularJS かどうかを確かめる。

### その後の流れ — 軽くなっていく Angular

| 時期 | 出来事 | 変わったこと |
|---|---|---|
| 2016 | 2 | TypeScript・コンポーネント・DI |
| 2020 頃 | Ivy | 生成されるコードを小さく |
| 2022〜23 | スタンドアロンコンポーネント | まとまりを宣言する `NgModule` が不要に |
| 2023 | 16〜17 | **signal**、`@if` / `@for` の新しい構文 |
| 2025 | 20〜21 | Zone.js を使わない方式へ。新規プロジェクトの既定に |
| 2026 | **22** | Signal Forms が安定版に。変更検知は `OnPush` が既定に |

以前の Angular は Zone.js というライブラリで、クリックや通信のたびに「何か変わったかもしれない」と画面全体を調べていた。今は signal によって「**何が変わったか**」が分かるので、必要な所だけを更新できる。Vue や Svelte とも近い考え方になった。

---

## 3. 文法

### Step 1: コンポーネント

```ts
import { Component } from "@angular/core"

@Component({
  selector: "app-greeting",                 // <app-greeting /> として使う
  template: `<h1>{{ company }} の仕訳帳</h1>`,
})
export class Greeting {
  protected readonly company = "サンプル商店"
}
```

クラスに `@Component` という印（デコレーター）を付ける。テンプレートから使うフィールドは `protected` で足りる。

### Step 2: signal

```ts
import { computed, signal } from "@angular/core"

const journals = signal<Journal[]>([])
const rows = computed(() => trialBalance(journals()))   // 読むときは () を付ける

journals.set([])                                        // 置き換える
journals.update((list) => [...list, newJournal])        // 前の値から作る
```

- 読むとき `()` を付ける。付け忘れると、値ではなく signal そのものを渡してしまう
- 更新は**新しい値を渡す**。`journals().push(x)` では変化に気づかない（ここは Vue と違い React に近い）

### Step 3: テンプレートの構文

| 書き方 | 意味 |
|---|---|
| `{{ yen(total()) }}` | 値の表示 |
| `[disabled]="hasError()"` | 属性やプロパティに値を入れる |
| `(click)="add()"` | イベント |
| `@if (cond) { … } @else { … }` | 条件 |
| `@for (r of rows(); track r.code) { … } @empty { … }` | 繰り返し。`track` は必須（React の `key` に当たる） |

`[ ]` は中へ入れる、`( )` は外へ出る、と覚える。

テンプレートから呼べるのは**クラスのメンバー**なので、`import` した関数はフィールドに置いておく。

### Step 4: 親子のやり取り

```ts
import { input, output } from "@angular/core"

export class TrialBalance {
  readonly journals = input.required<readonly Journal[]>()   // 親 → 子。signal として読む
}
export class JournalForm {
  readonly add = output<Journal>()                           // 子 → 親
}
```

```html
<app-trial-balance [journals]="journals()" />
<app-journal-form (add)="onAdd($event)" />
```

### Step 5: サービスと DI

```ts
import { Injectable, inject } from "@angular/core"

@Injectable({ providedIn: "root" })          // アプリ全体で 1 つ
export class LedgerStore { /* … */ }

export class App {
  private readonly store = inject(LedgerStore)   // new しない
}
```

画面に関係しない処理と状態は、サービスに置く。[NestJS](22-nestjs.md) の Service と同じ考え方で、NestJS のほうが Angular を手本にしている。

### Step 6: Signal Forms

```ts
import { form, FormField, required } from "@angular/forms/signals"

readonly model = signal({ memo: "" })                  // 元になるデータ
readonly entryForm = form(this.model, (path) => {      // 検査のルール
  required(path.memo, { message: "摘要は必須です" })
})
```

```html
<input [formField]="entryForm.memo" />
```

`entryForm.memo` が欄そのもの、`entryForm.memo()` がその状態（`errors()`・`touched()` など）を表す。

以前からの Reactive Forms（`FormGroup` / `FormControl`）も使え、既存のコードの多くはそちらで書かれている。

---

## 4. 会計の例

### 状態: `ledger-store.ts`

```ts
import { Injectable, computed, signal } from "@angular/core"
import { JOURNALS, sumOf, trialBalance, type Journal } from "./ledger"

@Injectable({ providedIn: "root" })
export class LedgerStore {
  private readonly _journals = signal<readonly Journal[]>(JOURNALS)

  readonly journals = this._journals.asReadonly()        // 外からは読むだけ
  readonly rows = computed(() => trialBalance(this._journals()))
  readonly debitTotal = computed(() => sumOf(this.rows(), "debit"))
  readonly creditTotal = computed(() => sumOf(this.rows(), "credit"))

  add(journal: Journal): void {
    this._journals.update((list) => [...list, journal])
  }
}
```

書き換える口を `add` だけに絞っている。どこからでも帳簿を直接いじれる状態を避ける。

### 入力: `journal-form.ts`

```ts
import { Component, inject, signal } from "@angular/core"
import { form, FormField, FormRoot, required, validate } from "@angular/forms/signals"
import { ACCOUNTS, EMPTY_ENTRY, findErrors, toJournal, type SimpleEntry } from "./ledger"
import { LedgerStore } from "./ledger-store"

@Component({
  selector: "app-journal-form",
  imports: [FormField, FormRoot],
  template: `
    <form [formRoot]="entryForm">
      <input type="date" [formField]="entryForm.date" />
      <input placeholder="摘要" [formField]="entryForm.memo" />

      <label>借方
        <select [formField]="entryForm.debitCode">
          @for (a of accounts; track a.code) { <option [value]="a.code">{{ a.name }}</option> }
        </select>
      </label>
      <input type="number" aria-label="借方金額" [formField]="entryForm.debitAmount" />

      <label>貸方
        <select [formField]="entryForm.creditCode">
          @for (a of accounts; track a.code) { <option [value]="a.code">{{ a.name }}</option> }
        </select>
      </label>
      <input type="number" aria-label="貸方金額" [formField]="entryForm.creditAmount" />

      <button type="submit" [disabled]="entryForm().invalid()">登録</button>

      <ul>
        @for (e of entryForm().errors(); track $index) { <li>{{ e.message }}</li> }
      </ul>
    </form>
  `,
})
export class JournalForm {
  private readonly store = inject(LedgerStore)
  protected readonly accounts = ACCOUNTS
  protected readonly model = signal<SimpleEntry>({ ...EMPTY_ENTRY })

  protected readonly entryForm = form(
    this.model,
    (path) => {
      required(path.date)
      required(path.memo)
      // フォーム全体にかかる業務ルール
      validate(path, ({ value }) =>
        findErrors(toJournal(value())).map((message) => ({ kind: "journal", message })),
      )
    },
    {
      submission: {
        action: async (field) => {
          this.store.add(toJournal(field().value()))
          this.model.set({ ...EMPTY_ENTRY })
        },
      },
    },
  )
}
```

`FormRoot` が送信を受け止め、検査に通ったときだけ `action` を呼ぶ。ページの再読み込みを止める処理も任せられる。

### 画面: `app.ts`

```ts
import { Component, inject } from "@angular/core"
import { JournalForm } from "./journal-form"
import { yen } from "./ledger"
import { LedgerStore } from "./ledger-store"

@Component({
  selector: "app-root",
  imports: [JournalForm],
  template: `
    <h1>仕訳帳（{{ store.journals().length }} 件）</h1>
    <app-journal-form />

    <table>
      <caption>残高試算表</caption>
      <tbody>
        @for (r of store.rows(); track r.code) {
          <tr>
            <td>{{ r.side === "debit" ? yen(r.amount) : "" }}</td>
            <td>{{ r.name }}</td>
            <td>{{ r.side === "credit" ? yen(r.amount) : "" }}</td>
          </tr>
        }
      </tbody>
      <tfoot>
        <tr>
          <td>{{ yen(store.debitTotal()) }}</td><td>合計</td><td>{{ yen(store.creditTotal()) }}</td>
        </tr>
      </tfoot>
    </table>
  `,
})
export class App {
  protected readonly store = inject(LedgerStore)
  protected readonly yen = yen
}
```

最初の合計は 550,000 / 550,000。

読みどころ:

- フォームと試算表は**互いを知らない**。どちらも `LedgerStore` だけを見ている。React の例では親が両者をつないでいた
- 画面が増えても（総勘定元帳、損益計算書など）、`inject(LedgerStore)` と書けば同じ帳簿を使える
- 小さな題材ではファイルも記述も多い。この「前払い」が、人数と画面が増えたときに効いてくる

---

## 5. 比較と選びどころ

### 対応表

| 考え方 | Angular | [React](02-react.md) | [Vue](31-vue.md) | [Svelte](33-svelte.md) |
|---|---|---|---|---|
| 状態 | `signal` | `useState` | `ref` | `$state` |
| 読み方 | `x()` | `x` | `x.value` | `x` |
| 更新 | `x.set(v)` / `x.update(f)` | `setX(v)` | `x.value = v` | `x = v` |
| 計算した値 | `computed` | そのまま計算 | `computed` | `$derived` |
| 状態の共有 | サービス + DI | Context や外部ライブラリ | Pinia | `.svelte.ts` の共有など |
| フォーム | 公式（Signal Forms） | 自分で / ライブラリ | `v-model` | `bind:` |
| 画面遷移 | 公式 | [Next.js](03-nextjs.md) / React Router | Vue Router | SvelteKit |
| 書く単位 | クラス | 関数 | `.vue` | `.svelte` |

### 他の技術と

- [NestJS](22-nestjs.md): サーバー側で同じ考え方を使える
- [Next.js](03-nextjs.md): Angular は SSR も公式の機能（`@angular/ssr`）として持つので、別のメタフレームワークを必要としない

### 選ばれる場面 / 選ばれない場面

- **向く**: 大人数・長期の業務システム（まさに会計や基幹系）、チーム間で書き方を揃えたいとき、Java や C# の経験者が多いとき
- **向かない**: 小さなサイト、短期の試作、最初の 1 日で動くものが欲しいとき

---

## 6. 理解度チェック

1. AngularJS と Angular の関係を説明せよ。
2. signal が入る前の Angular は、画面の更新が必要かどうかをどう判断していたか。
3. `store.journals().push(journal)` としても画面が変わらないのはなぜか。
4. `LedgerStore` で `_journals` を `private` にし、`asReadonly()` を公開する利点は何か。
5. `@for` の `track` は、React の何に当たるか。
6. 貸借一致の検査を、個々の欄ではなくフォーム全体に付けたのはなぜか。

### Rust ではどうか

`_journals` を隠し、`add` だけを公開する形は、Rust の「フィールドを非公開にして `pub fn` だけを見せる」のと同じ狙い。TypeScript の `private` はコンパイル時だけの約束だが、Rust の可視性はモジュール単位で強制される（[`rust-modules-crates.md`](../../rust/notes/rust-modules-crates.md)）。
