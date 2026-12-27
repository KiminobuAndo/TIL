"""学習ゲート: 利用者が「実装OK」と入力した回だけ、AIによるファイルの編集を許可する。

UserPromptSubmit(入力した時)と PreToolUse(編集の直前)の両方から呼ばれる。
本人だけが書く場所(3層マトリクス、教材の写経)は、guard.py が別に禁止する。
"""
import json
import os
import re
import sys
import tempfile
import unicodedata
from pathlib import Path

STATE_DIR = Path(os.path.realpath(tempfile.gettempdir())) / "claude-learning-gate"
REASON = ("学習ゲートが閉じています。CLAUDE.mdの手順で確認し、利用者に「実装OK」の入力を依頼して"
          "止まってください。Bashなどで回避しないこと。")


def is_approval(prompt):
    lines = unicodedata.normalize("NFKC", prompt).strip().splitlines()
    return bool(lines) and lines[0].strip().lower() == "実装ok"


def on_prompt(event, flag):
    """1行目が「実装OK」なら開き、それ以外なら閉じる。"""
    if is_approval(str(event.get("prompt") or "")):
        STATE_DIR.mkdir(mode=0o700, parents=True, exist_ok=True)
        flag.write_text("approved", encoding="utf-8")
        print("学習ゲート: 開。直前に確認した1つの範囲だけを実装すること。")
    else:
        flag.unlink(missing_ok=True)
        print("学習ゲート: 閉。ファイルを変更する場合は、先にCLAUDE.mdの確認手順を行うこと。")


def is_blocked(event, flag):
    if event.get("permission_mode") == "plan":  # プランモードの計画書は対象外
        return False
    cwd = event.get("cwd") or os.getcwd()
    root = Path(os.path.realpath(os.environ.get("CLAUDE_PROJECT_DIR") or cwd))
    data = event["tool_input"]
    file = data.get("file_path") or data["notebook_path"]
    # realpath で「..」とシンボリックリンクをほどき、本当の場所で判定する
    target = Path(os.path.realpath(os.path.join(cwd, file)))

    if target.is_relative_to(STATE_DIR):  # 許可の記録の偽造を防ぐ
        return True
    if not (target.is_relative_to(root) or target.is_relative_to(os.path.realpath(cwd))):
        return False  # プロジェクト外は通常の権限確認に任せる
    if target.is_relative_to(root / "learning") and target.suffix == ".md":
        return False  # 復習ファイルと進捗表は常に書ける
    return not flag.exists()


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    event = json.loads(sys.stdin.buffer.read().decode("utf-8"))
    flag = STATE_DIR / re.sub(r"[^A-Za-z0-9_-]", "_", event["session_id"])
    if event["hook_event_name"] == "UserPromptSubmit":
        on_prompt(event, flag)
    elif is_blocked(event, flag):
        print(json.dumps({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": REASON,
        }}))


if __name__ == "__main__":
    try:
        main()
    except Exception as e:  # 判定できないときは止める(終了コード2 = 禁止)
        sys.stderr.reconfigure(encoding="utf-8")
        print(f"学習ゲートのエラー: {type(e).__name__}: {e}", file=sys.stderr)
        sys.exit(2)
