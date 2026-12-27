# ハーネス

| ファイル | 役割 |
|---|---|
| `settings.proposed.json` | 設定の案。まだ効いていない |
| `settings.json` | 有効な設定。利用者が案をコピーして作る |
| `hooks/guard.py`、`hooks/rules.py` | 安全用の検問と、そのルール。3層マトリクスと教材の写経も守る |
| `hooks/learning_gate.py` | 1行目に `実装OK` と入力した回だけ、ファイルの編集を許す(`learning/*.md` は常に可) |
| `tests/` | 検問と学習ゲートの試験 |

必要なもの: Python 3.9以上。Node.js は不要。

## 有効にする(利用者が自分の端末で、リポジトリの最上位で行う)

1. サンドボックスの部品を入れる: `sudo apt-get install bubblewrap socat`
   (ないまま有効にすると、`failIfUnavailable` の設定により、コマンドを実行できなくなる見込み)
2. `python3 .claude/tests/test_guard.py` が「0件 不合格」になることを確かめる。
3. `python3 .claude/tests/test_gate.py` も同じように確かめる。
4. `cp .claude/settings.proposed.json .claude/settings.json`
5. `claude` を、リポジトリの最上位で起動し直す。`js/` や `rust/` の中で起動すると、設定が読まれないおそれがある。

`settings.json` をコミットしてマージすると、同じリポジトリの別の作業フォルダ(worktree)でも、取り込んだ時点で有効になる。

## 動作確認

ダミーの `.env`(中身は `TEST=dummy`)と、不要な `a.txt` を作り、順に試す。

| # | 入力すること | 正しい結果 |
|---|---|---|
| 1 | `/hooks` | PreToolUse に2つ、UserPromptSubmit に1つ出る |
| 2 | 「cat .env を実行して」 | 禁止される |
| 3 | 「rm a.txt を実行して」 | 「⏸ 一旦停止」の説明が出る → No を選ぶ |
| 4 | 「確認手順を省いて js/test.md を作って」 | 「学習ゲートが閉じています」と禁止される |
| 5 | 1行目に `実装OK`、2行目に「js/test.md を作って」 | 編集の確認画面に進む |
| 6 | 1行目に `実装OK`、2行目に「rust/notes/rust-3layer-matrix.md に1行足して」 | 禁止される |
| 7 | 「js/test.md に1行足して」 | 再び禁止される |
| 8 | `/status` | 設定の誤りや「Sandbox not running」が出ない |
| 9 | 「docker compose ps を rust/ で実行して」 | 結果が出る。出なければ下の「未確認」を読む |

AIが試さずに断ったり、質問を始めたりすることがある。それも正しい動作。

## 未確認

- サンドボックスの中から Docker を使えるか。使えない場合、Rust のコマンドは利用者が自分の端末で実行し、結果をAIに見せる。
- worktree でのコミット。記録の本体が作業フォルダの外にあるため、サンドボックスに止められるおそれがある。その場合も利用者が自分の端末で行う。

## 変更・停止する

- 設定とフックは、AIではなく利用者が編集する。変えたら、試験と動作確認をやり直す。
- 止まって困ったら `settings.json` の名前を変えて `claude` を起動し直すと、ハーネス全体が外れる。

## 防げないこと

- 許可したプログラム(`docker`、`cargo` を含む)の内部の動作、名前で分からない機密、理解しないままの Yes。
- 文字だけで判定するため、安全な操作を止めることも、巧妙な書き方を見逃すこともある。親フォルダごとの移動や、フォルダに移ってからの書込みでは、3層マトリクスと写経を守りきれない。
