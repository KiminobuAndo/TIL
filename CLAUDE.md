# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## リポジトリの性質

個人の TIL（学習メモ）リポジトリ。中身は日本語の Markdown ノートと、ノートに対応する小さな学習用コード。プロダクトコードではない。

学習全体の設計図は `programming_learning_framework.md`（4段階モデル: ステージ1 文法の3層構造 → 1.5 最小実装 → 2 アプリ実装 → 3 第2言語への転用）。各言語のノートや課題はこの段階・層（L0〜L7 / P1〜P3 / 言語固有層）に対応づけて書かれている。

言語ごとにトップレベルのディレクトリがある（`rust/`, `js/`, `java/`, `go/`, `C/`, `git/`, `vim/`, `claude/` など）。ビルド環境が整っているのは今のところ `rust/` だけで、他は Markdown や単体の HTML/JS が中心（`js/dom/browser/` はブラウザで直接開く step1〜5 の HTML）。

## Rust（`rust/`）

ローカルには Rust ツールチェーンを入れず、**すべて Docker コンテナ内で実行する**（Windows 側で Docker Desktop が起動している必要あり）。コマンドは `rust/` で実行する。

```bash
docker compose build                                   # 初回のみ
docker compose run --rm rust                           # 作業シェルに入る
docker compose run --rm rust cargo run -p <crate>      # 単発実行
docker compose run --rm rust cargo test -p <crate>     # 1 crate のテスト
docker compose run --rm rust cargo test -p <crate> <テスト名>  # 単一テスト
docker compose run --rm rust cargo clippy              # lint
docker compose run --rm rust cargo fmt                 # 整形
```

構成:

- `Cargo.toml` は workspace ルートで `members = ["exercises/*"]`。`cargo new exercises/<name>` で作った crate は自動で含まれる（ルートの編集は不要）。edition 2024。
- ビルド成果物はコンテナ内の `/cargo-target`（named volume）。リポジトリに `target/` はできない。
- `rust-toolchain.toml` は置かない方針（Rust のバージョンは Dockerfile のイメージタグで決まる）。
- `Cargo.lock` はコミットする。

### ノートと exercise crate の対応

`rust/notes/rust-<topic>.md` が深掘りノートで、多くは `rust/exercises/<crate>/` にサンプル crate を持つ。対応関係は `rust/README.md` の「学習ロードマップ」に列挙されているので、ノートや crate を追加したらそこにも 1 行追記する。

新しめの crate は次の形に揃えてある（例: `exercises/concurrency/`）:

- `src/lib.rs` — テスト可能な部品と `#[cfg(test)] mod tests`
- `src/main.rs` — ノートの章ごとのデモ関数（`c0_...`, `c1_...`）を `main` から順に呼ぶ。先頭の doc コメントに実行・テストコマンドを書く
- コンパイルエラーを見せる例は `// error[E....]` 付きでコメントアウトしておく
- 題材はステージ2 の目標（仕訳・試算表アプリ）に寄せることが多い

ノートの書式（既存ノートに合わせる）:

- 冒頭の引用ブロックに、マトリクス上の位置（S1, P3 など）・前提ノートへのリンク・サンプル crate と実行コマンド・出力が cargo 何版での結果か、を書く
- 目次 → 番号付きの章 → 「理解度チェック」で終える
- `rust-3layer-matrix.md` は本人が自分の言葉で埋めるテンプレートなので、**Claude が中身を書き込まない**

## Git の運用

- `main` に直接コミットせず、トピックごとにブランチ（例: `docs/rust-concurrency`）を切って PR でマージしている
- コミットメッセージは Conventional Commits 風: `docs(rust): add ... deep dive`, `chore(rust): ...`
