# JavaScript 学習プラン

> `programming_learning_framework.md` の4段階モデルを JavaScript に当てはめた計画。
> フレームワーク上、JS は**第1言語**の位置づけ。Rust 側（`rust/README.md`）は「JS の対極」として進めているので、JS で掴んだ概念を Rust と見比べられる順に並べる。
> 期間はフレームワークの目安。進み具合に合わせて調整する。

---

## ディレクトリの使い分け

```
js/
├── learning-plan.md   # このファイル
├── js-syntax/         # ステージ1: 文法ノート（3層マトリクスと深掘りノート）
├── dom/               # ブラウザ環境: DOM・イベント（既存の browser/step1〜5 もここ）
├── nodejs/            # Node.js 環境: ステージ1.5 の課題と、ステージ2 のアプリ
├── ecosystem/         # 学習トラック①②: JS → TS → React → Next.js と主要ライブラリ・フレームワーク
└── 一冊ですべて身につくJAVASCRIPT入門講座/  # 教材の写経（参考用。ノートとは分ける）
```

Rust と同じく「ノートは `notes/`、動くコードは 1 課題 = 1 ディレクトリ」の形に揃えると、後で並べて比べやすい。

---

## ステージ0: 実行環境を整える（1日）

いまの WSL には Node.js が入っていない。どちらかを選ぶ。

| 方式 | 長所 | 短所 |
|---|---|---|
| **Docker（`rust/` と同じ構成）** | ローカルを汚さない。Rust と手順が揃う | 起動の手間。Docker Desktop の起動が前提 |
| ローカルに Node.js（nvm / fnm 等） | REPL・エディタ連携が速い。試行錯誤が多い文法学習に向く | ツールチェーンの管理が別に必要 |

- 文法学習は REPL（`node`）とブラウザの DevTools で十分なので、**まずはローカル導入でもよい**
- 決めたら `js/README.md` に起動コマンドとトラブルシュートを書く（`rust/README.md` の形式）
- ESLint・Prettier・テストランナー（Node 標準の `node --test`）はステージ1.5 から入れる

---

## ステージ1: 文法の体系的習得（1〜2ヶ月）

`js-syntax/js-3layer-matrix.md` を作り、自分の言葉で埋める（Rust のマトリクスと同じ列構成にし、「Rust との差分」列を足す）。

**進める順番（変更）**: フレームワークの推奨（L → P → S）ではなく、**JS 固有の挙動（1-C）を先に**やる。

- 純粋な JS の挙動: [`js-syntax/js-unique-features.md`](js-syntax/js-unique-features.md)
- 同じ章立てで「実務では TS / React / lint でこう書く」: [`js-syntax/js-modern-practice.md`](js-syntax/js-modern-practice.md)

### 1-A. 言語普遍層（L0〜L7）

| 順 | 概念 | JS で押さえる点 | Rust と比べる観点 |
|---|---|---|---|
| L0 | 字句 | 識別子・リテラル・テンプレートリテラル・ASI（自動セミコロン挿入） | セミコロンの意味（Rust では式と文を分ける） |
| L1 | 値と型 | 7つのプリミティブ + object、`number` が倍精度浮動小数であること、`bigint`、`null` と `undefined` | 整数型の幅、`Option` で「無い」を表す |
| L2 | 式 | 演算子の優先順位、`?.`・`??`、短絡評価、`typeof` | `if` / `match` が式であるかどうか |
| L3 | 文と制御フロー | `for...of` と `for...in` の違い、`switch` のフォールスルー、ラベル付き `break` | `match` の網羅性検査 |
| L4 | 束縛とスコープ | `const` / `let` / `var`、ブロックスコープ、レキシカルスコープ | shadowing と `mut` |
| L5 | 関数 | 関数宣言・式・アロー関数、デフォルト引数、残余引数、**クロージャ** | `Fn` / `FnMut` / `FnOnce` |
| L6 | データ構造 | Array・Object・Map・Set、分割代入、スプレッド、参照のコピー | 所有権・`Vec` / `HashMap` |
| L7 | モジュール | ES Modules（`import` / `export`）と CommonJS（`require`）の違い | `mod` / `use` / crate |

### 1-B. パラダイム層（P1〜P3）

- **P1 OOP**: `class`・`extends`・`#private`・getter/setter・`static`
- **P2 関数型**: `map` / `filter` / `reduce`、イミュータブルな更新（スプレッド、`structuredClone`）、関数合成
- **P3 非同期**: コールバック → `Promise` → `async` / `await`、`Promise.all` / `allSettled` / `race`、エラー処理

### 1-C. 言語固有層（S1〜S5）— JS らしさの核心

| ID | 概念 | ゴール |
|---|---|---|
| S1 | プロトタイプ継承 | `class` を prototype チェーンに書き直して説明できる |
| S2 | イベントループ | マクロタスク / マイクロタスクの実行順を予想して当てられる |
| S3 | 巻き上げと TDZ | `var` / `let` / 関数宣言で何が起きるか説明できる |
| S4 | `this` の動的束縛 | 呼び出し方4種（通常・メソッド・`new`・`call` / `apply` / `bind`）とアロー関数の違い |
| S5 | 暗黙の型変換 | `==` と `===`、truthy / falsy、`+` の文字列連結 |

### 深掘りノートの予定（`js-syntax/` 配下）

Rust のノートと同じ書式（冒頭にマトリクス上の位置・前提ノート → 目次 → 章 → 理解度チェック）。

1. `js-syntax-overview.md` — 全体の見取り図と他言語比較
2. `js-scope-closures.md` — L4 / L5、S3
3. `js-this-prototype.md` — S1 / S4、P1
4. `js-type-coercion.md` — L1 / S5
5. `js-collections.md` — L6、P2（Array メソッド・Map・Set）
6. `js-modules.md` — L7（ESM と CommonJS）
7. `js-async-event-loop.md` — P3 / S2（Rust の `rust-concurrency.md` と対にする）
8. `js-error-handling.md` — `try` / `catch`・`Error` の継承・Promise の reject（Rust の `Result` と対比）

**達成基準**: フレームワーク 2.4 の通り（L0〜L7 を説明できる / 普遍か固有か判別できる / 10〜30行の関数を書ける / OOP・FP・非同期の基本構文を使える）。

---

## ステージ1.5: 最小実装による文法定着（2〜4週間）

`nodejs/exercises/<番号-名前>/` に 1 課題 1 ディレクトリで置く。各課題に `node --test` のテストを付ける。

| # | 課題 | JS で学ぶ中心概念 |
|---|---|---|
| 1 | FizzBuzz | `for`・剰余・テンプレートリテラル |
| 2 | 配列の合計・平均・最大 | `reduce`・`Math.max(...arr)`・空配列の扱い |
| 3 | 文字列の出現回数カウント | Object と Map の違い・`for...of` |
| 4 | 簡易電卓 | `readline`・`Number()` と `parseFloat` の違い・`NaN` の検出・例外 |
| 5 | ToDo の CRUD（コンソール） | `class`・`#private`・配列の不変更新 |
| 6 | じゃんけんゲーム | 状態管理・`Math.random`・ループ制御 |
| 7 | CSV 読み込み・集計 | `fs/promises`・`async` / `await`・エラー伝播 |
| 8 | 簡易 JSON 操作 | 再帰・`JSON.parse` / `stringify` の replacer・reviver |

進め方（フレームワーク 3.3）:

1. 自力で書く（30分〜1時間）→ 詰まったら AI に聞くが、**コードを丸ごとコピーしない**
2. 書けたら別パラダイムで書き直す（`for` ループ版 → `map` / `reduce` 版、関数版 → `class` 版）
3. 余力があれば同じ課題を Rust でも書き、`rust/exercises/` の実装と見比べる

**達成基準**: 8課題中6つ以上を自力実装 / 2つ以上の書き方で実装 / エラーメッセージとスタックトレースを読んで自力で直せる。

---

## ブラウザ環境: DOM（ステージ1.5 と並行）

`dom/browser/step1〜5` の続きとして進める。

- DOM の取得と変更（`querySelector`・`textContent`・`classList`）
- イベント（`addEventListener`・バブリング・イベント委譲・`preventDefault`）
- フォーム入力と検証
- `fetch` で JSON を取得して描画（P3 の実践）
- `localStorage` による簡単な永続化

ステージ1.5 の ToDo（#5）をブラウザ版に作り直すと、ロジックと表示の分離を体験できる。

---

## 学習トラック: エコシステム（ステージ1〜2 と並行）

JS の周辺技術を「地図」として学ぶ。書けるようになることより、何を解決するための道具かを掴むのが目的。配置と書式は [`CLAUDE.md`](CLAUDE.md) を参照。

1 単元 1 ファイル、計 17 本。どれも同じ会計の題材（仕訳 → 貸借一致の検査 → 試算表）で書いてあり、見比べながら読める。一覧と読む順は [`ecosystem/README.md`](ecosystem/README.md)。

- **①** 基本の流れ（4 本）: JavaScript → TypeScript → React → Next.js
- **②** 主要ライブラリ・フレームワーク（13 本）: Node.js / Deno / Bun / Express / Fastify / NestJS / Hono / jQuery / Vue / Angular / Svelte / Nuxt / Astro

ステージ2 で TypeScript・フレームワークを選ぶときの判断材料にする。

---

## ステージ2: 仕訳・試算表アプリ（3〜6ヶ月）

Rust と**同じドメイン**を題材にする（フレームワーク 5.3「言語が変わってもドメインは変わらない」）。

1. **ドメイン分析**: 勘定科目・貸借・仕訳・試算表の用語集とモデル図（Rust と共有できる）
2. **論理設計**: 金額は整数（円）で持つ（`number` の浮動小数誤差を避ける）、貸借一致の不変条件をどこで守るか
3. **実装**: Node.js で API、ブラウザで画面。ここで TypeScript への移行を検討する
4. **検証・デプロイ**: テスト・CI（GitHub Actions）・デプロイ

Rust 版と比べる論点: 型で守れること / 実行時に検査が必要なこと、エラーの表し方（例外 vs `Result`）。

---

## 進め方のルール

- 1トピック = 1ブランチ = 1PR（例: `docs/js-scope-closures`）。コミットは `docs(js): ...` / `feat(js): ...`
- 3層マトリクスは**自分の言葉で**書く（ノートを写さない）
- 各ノートの最後に「Rust ではどうか」を一言書き、両言語の理解を往復させる
