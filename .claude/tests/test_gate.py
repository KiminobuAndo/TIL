"""学習ゲートの試験。実行: python3 .claude/tests/test_gate.py

一時フォルダの中だけで試し、終わると消す。本物のノートと許可の記録には触れない。
"""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

GATE = Path(__file__).resolve().parents[1] / "hooks" / "learning_gate.py"


def main():
    results = []

    def check(name, ok):
        results.append(ok)
        if not ok:
            print("不合格:", name)

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp).resolve() / "project"
        state = Path(tmp).resolve() / "state"
        (root / "learning").mkdir(parents=True)
        (root / "js").mkdir()
        state.mkdir()
        (root / "learning" / "link.md").symlink_to(root / "js" / "a.md")
        env = {**os.environ, "TMPDIR": str(state), "CLAUDE_PROJECT_DIR": str(root)}

        def raw(text):
            return subprocess.run([sys.executable, "-B", GATE], input=text.encode(), capture_output=True, env=env)

        def prompt(text, session="s1"):
            return raw(json.dumps({"hook_event_name": "UserPromptSubmit", "session_id": session, "prompt": text}))

        def edit(path, session="s1", key="file_path", mode="default"):
            """戻り値: deny / allow / error"""
            r = raw(json.dumps({"hook_event_name": "PreToolUse", "session_id": session, "cwd": str(root),
                                "permission_mode": mode, "tool_input": {key: str(path)}}))
            if r.returncode:
                return "error"
            if not r.stdout:
                return "allow"
            return json.loads(r.stdout)["hookSpecificOutput"]["permissionDecision"]

        note = root / "js" / "a.md"
        check("最初は閉じている", edit(note) == "deny")
        for text in ("はい", "進めて", "実装OKではない", "まだ\n実装OK", ""):
            prompt(text)
            check(f"開かない: {text!r}", edit(note) == "deny")
        for text in ("実装OK", "実装ok", "実装\uff2f\uff2b", " 実装OK \nノートを追加"):  # 3つ目は全角
            prompt("閉じる")
            check(f"正常に動く: {text!r}", prompt(text).returncode == 0)
            check(f"開く: {text!r}", edit(note) == "allow")
        check("ノートブックも開く", edit(root / "a.ipynb", key="notebook_path") == "allow")
        check("別のセッションには効かない", edit(note, session="s2") == "deny")
        check("許可の記録は、開いていても書けない",
              edit(state / "claude-learning-gate" / "s2") == "deny")
        prompt("次の質問")
        check("次の入力で閉じる", edit(note) == "deny")
        check("相対パスも止める", edit("js/a.md") == "deny")
        check("learning の .md は書ける", edit(root / "learning" / "review" / "x.md") == "allow")
        check("learning の .md 以外は止める", edit(root / "learning" / "x.js") == "deny")
        check(".. で抜けられない", edit(f"{root}/learning/../js/a.md") == "deny")
        check("リンクで抜けられない", edit(root / "learning" / "link.md") == "deny")
        check("プロジェクト外は対象外", edit("/somewhere/else.md") == "allow")
        check("プランモードは対象外", edit(note, mode="plan") == "allow")
        check("壊れた入力は終了コード2", raw("{broken").returncode == 2)
        check("項目が足りなければ終了コード2", raw("{}").returncode == 2)

    bad = results.count(False)
    print(f"{len(results)}件中 {len(results) - bad}件 合格、{bad}件 不合格")
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
