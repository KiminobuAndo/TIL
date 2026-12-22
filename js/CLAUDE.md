# CLAUDE.md（js/）

`js/` で作業するときのガイド。リポジトリ全体の方針と Git の運用はルートの [`../CLAUDE.md`](../CLAUDE.md) に従う。

## このディレクトリの位置づけ

- JavaScript は学習フレームワーク上の**第1言語**。JS の全体計画は [`learning-plan.md`](learning-plan.md)、上位の設計図は [`../programming_learning_framework.md`](../programming_learning_framework.md)（4段階モデル、L0〜L7 / P1〜P3 / S1〜S5）
- Rust（`../rust/`）は「JS の対極」として並行して学んでいる。JS で掴んだ概念を Rust と見比べられるように書く

```
js/
├── CLAUDE.md          # このファイル
├── learning-plan.md   # JS の学習計画（ステージ0〜2）
├── js-syntax/         # ステージ1: 文法ノート（3層マトリクスと深掘りノート）
├── dom/               # ブラウザ環境: DOM・イベント（browser/step1〜5 の HTML）
├── nodejs/            # Node.js 環境: ステージ1.5 の課題（exercises/）とステージ2 のアプリ
├── ecosystem/         # 学習トラック①②: JS → TS → React → Next.js と主要ライブラリ・フレームワーク
└── 一冊ですべて身につくJAVASCRIPT入門講座/  # 教材の写経（参考用。編集しない）
```

## 実行環境

- **WSL にはまだ Node.js が入っていない**（`node` コマンドがない）。Docker かローカル導入かは未定。決まったら `js/README.md` に起動コマンドを書き、このファイルにも追記する
- そのため Claude はコードを実行して確かめられない。ノートに実行結果を書くときは「ECMAScript の仕様どおりの値（Node.js 22 / Chrome 想定）」のように**根拠を明記**する（`js-syntax/js-unique-features.md` の冒頭注記に合わせる）
- `dom/browser/step*.html` はビルド不要。ブラウザで直接開く

## 学習トラック①②（`ecosystem/`）

`learning-plan.md` のステージ1〜2 と並行して、JS の周辺技術を「地図」として学ぶトラック。

### ① JS → TS → React → Next.js（1 本）

- ファイル: `ecosystem/00-js-ts-react-next.md`
- 言語（JS）→ 言語の拡張（TS）→ UI ライブラリ（React）→ フレームワーク（Next.js）の**変遷**を Step に分けて書く
- 各 Step に書くこと:
  1. 生まれた背景（前の段階の何を解決したか）
  2. 特徴
  3. 重要な構文とその意味
  4. 最小コード例

### ② 主要ライブラリ・フレームワーク（1 項目 1 本、計 13 本）

番号で分類と読む順を固定する。

| 分類 | ファイル |
|---|---|
| ランタイム | `10-nodejs.md`, `11-deno.md`, `12-bun.md` |
| サーバーフレームワーク | `20-express.md`, `21-fastify.md`, `22-nestjs.md`, `23-hono.md` |
| UI ライブラリ・フレームワーク | `30-jquery.md`, `31-vue.md`, `32-angular.md`, `33-svelte.md` |
| メタフレームワーク | `40-nuxt.md`, `41-astro.md` |

各ファイルの共通の章立て:

1. 何者か（分類・登場年・解決した問題）
2. **①との対応表**（例: Vue は React のどこに当たるか / Nuxt は Next.js のどこに当たるか / Hono は Express や Next.js の Route Handler とどう違うか）
3. Step 形式で重要な構文とその意味（最小コード例付き）
4. 選ばれる場面 / 選ばれない場面
5. 理解度チェック

### 書くときの方針

- 今は文法学習（ステージ1）の途中なので、**書けるようになることより「地図として読める」こと**を目的にする（`js-syntax/js-modern-practice.md` と同じ方針）
- バージョンや流行は「2026 年時点」と明記する。変わりやすい API の細部より、変わりにくい「**何を解決するための道具か**」を中心に書く
- ノートを追加したら `ecosystem/README.md`（一覧と読む順）に 1 行追記する。README がなければ最初のノートと一緒に作る

## ノートの書式

既存の `js-syntax/*.md` と `../rust/notes/*.md` に合わせる。

- 冒頭の引用ブロックに、マトリクス上の位置（L0〜L7 / P1〜P3 / S1〜S5）・前提ノートへのリンク・実行環境の注記を書く
- 目次 → 番号付きの章 → 「理解度チェック」で終える
- 各ノートの最後に「Rust ではどうか」を一言書く
- 日本語で書く。コードの識別子や技術用語は原語のまま

## Claude が守ること

- `js-syntax/js-3layer-matrix.md` は本人が自分の言葉で埋めるテンプレート。**Claude は中身を書き込まない**（ノートの内容を写すことも勧めない）
- ステージ1.5 の課題（`nodejs/exercises/`）は本人が先に自力で書く。Claude はヒント・エラーメッセージの読み方・別パラダイムで書き直す観点を出すにとどめ、**頼まれない限り完成コードを出さない**
- `一冊ですべて身につくJAVASCRIPT入門講座/` は教材の写経なので編集しない
- ブランチ例: `docs/js-ecosystem`。コミット例: `docs(js): add vue note`
