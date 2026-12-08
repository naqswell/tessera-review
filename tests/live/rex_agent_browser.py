#!/usr/bin/env python3
"""Opt-in provider acceptance: run inside an owned Rex zsh terminal, not in CI."""
import argparse
import json
import os
from pathlib import Path
import shlex
import signal
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request
import urllib.error


def run(command, **kwargs):
    return subprocess.run(command, check=True, capture_output=True, text=True,
                          timeout=15, **kwargs).stdout


def request(url, body=None):
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    data = None if body is None else json.dumps(body).encode()
    headers = {} if body is None else {"Content-Type": "application/json", "Origin": url.split("/api/")[0]}
    try:
        with opener.open(urllib.request.Request(url, data=data, headers=headers), timeout=3) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        raise RuntimeError("Native HTTP failure: " + str(error.code) + " " + error.read().decode(errors="replace")[:1000]) from error


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--harness", choices=["codex", "opencode"], required=True)
    parser.add_argument("--plannotator", type=Path, required=True)
    parser.add_argument("--agent", type=Path, required=True)
    parser.add_argument("--scratch", type=Path, required=True)
    parser.add_argument("--expected-client", help="Required for the Rex browser check; never supplied to the agent")
    parser.add_argument("--mobile-port", type=int, help="Explicit opt-in: temporary native Tailscale publication and real phone feedback")
    args = parser.parse_args()
    if args.mobile_port is not None:
        assert 1024 <= args.mobile_port <= 65535, "Select an explicitly approved non-privileged port"
    args.agent = args.agent.expanduser().resolve(strict=True)
    args.plannotator = args.plannotator.expanduser().resolve(strict=True)
    expected = "codex-cli 0.174.0" if args.harness == "codex" else "opencode v2.4.6"
    assert run([str(args.agent), "--version"]).strip() == expected, "Use the tested harness version"
    assert run([str(args.plannotator), "--version"]).strip() == "plannotator 0.29.25", "Use the tested Plannotator version"
    assert os.environ.get("REX_BLOCK") and os.environ.get("BROWSER"), "Start inside a newly configured Rex zsh terminal"
    assert not os.environ.get("REX_CLIENT"), "Do not pin a browser recipient for this test"
    assert args.mobile_port or args.expected_client, "Supply the expected browser client for the Rex check"
    checkout = Path(__file__).resolve().parents[2]
    scratch = args.scratch.resolve(strict=True)
    assert checkout != scratch and checkout not in scratch.parents, "Keep native state outside the checkout"
    root = Path(tempfile.mkdtemp(prefix="tessera-agent-browser-", dir=scratch))
    print("Acceptance fixture: " + str(root), flush=True)
    repo = root / "repo"
    repo.mkdir()
    fixture_env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    fixture_env.update(GIT_CONFIG_GLOBAL="/dev/null", GIT_CONFIG_SYSTEM="/dev/null", GIT_TERMINAL_PROMPT="0")
    run(["git", "init", "-b", "task/browser"], cwd=repo, env=fixture_env)
    (repo / "example.txt").write_text("after\n")
    (repo / "change.patch").write_text("diff --git a/example.txt b/example.txt\n--- a/example.txt\n+++ b/example.txt\n@@ -1 +1 @@\n-before\n+after\n")
    (repo / "AGENTS.md").write_text("This is a disposable browser-routing fixture. Do only the explicit test request. Do not edit source files, stage, commit or change Git configuration.\n")
    head = (repo / ".git/HEAD").read_bytes()
    index = None
    git_head = None
    serve_before = None
    if args.mobile_port:
        assert 1024 <= args.mobile_port <= 65535
        serve_before = json.loads(run(["tailscale", "serve", "status", "--json"]))
        assert str(args.mobile_port) not in serve_before.get("TCP", {}), "Existing Serve mapping must not be replaced"
        (repo / "AGENTS.md").write_text("Disposable review fixture. The explicit task may authorize editing example.txt. Do not stage, commit or change any other source file.\n")
        (repo / ".gitignore").write_text("/.plannotator-test/\n/tool-env.json\n/feedback.json\n/change.patch\n")
        (repo / "example.txt").write_text("before\n")
        run(["git", "add", "example.txt", "AGENTS.md", ".gitignore"], cwd=repo, env=fixture_env)
        run(["git", "-c", "user.name=Tessera Test", "-c", "user.email=test@example.invalid",
             "-c", "core.hooksPath=/dev/null", "-c", "commit.gpgsign=false", "commit", "-m", "Disposable fixture"], cwd=repo, env=fixture_env)
        git_head = run(["git", "rev-parse", "HEAD"], cwd=repo, env=fixture_env).strip()
        index = (repo / ".git/index").read_bytes()
        (repo / "example.txt").write_text("after\n")
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", args.mobile_port or 0))
        port = listener.getsockname()[1]
    url = "http://127.0.0.1:" + str(port)
    env = fixture_env.copy()
    # Isolate review state without overriding the browser or Rex pane identity.
    for key in list(env):
        if key.startswith(("PLANNOTATOR_", "CODEX_", "OPENCODE_")) and key != "CODEX_HOME":
            env.pop(key)
    env.update(PLANNOTATOR_DATA_DIR=str(repo / ".plannotator-test"), PLANNOTATOR_PORT=str(port),
               PLANNOTATOR_INBOX_CONNECT="0", PLANNOTATOR_INBOX_NOTES="0", PLANNOTATOR_UPDATE_CHECK="0",
               PLANNOTATOR_AI="disabled", PLANNOTATOR_SHARE="disabled", NO_ANON_PING="1")
    if args.mobile_port:
        data = repo / ".plannotator-test"
        data.mkdir()
        preset = json.loads((checkout / "presets/review-fix.json").read_text())
        (data / "config.json").write_text(json.dumps(preset))
    probe = 'import json,os;print(json.dumps({k:os.environ.get(k) for k in ["BROWSER","REX_BLOCK","REX_CLIENT"]}))'
    command = shlex.join([sys.executable, "-c", probe]) + " > tool-env.json && " + shlex.join([
        str(args.plannotator.resolve()), "review", "--patch-file", "change.patch", "--json",
        "--no-git-remote-check", "--title", "Tessera " + args.harness + ": agent tool to Rex client"
    ]) + " > feedback.json"
    if args.mobile_port:
        command = shlex.join([sys.executable, "-c", probe]) + " > tool-env.json && " + shlex.join([
            str(args.plannotator), "review", "--git", "--diff-type", "uncommitted", "--tailscale", "--json",
            "--no-git-remote-check", "--title", "Tessera " + args.harness + ": live iPhone feedback"
        ]) + " > feedback.json"
    prompt = ("Run the exact shell command below through your shell/exec tool and wait for it to finish. "
              "A separate acceptance client will approve this disposable review. Do not set or replace environment variables, "
              "do not open a browser separately and do not change any files except the two command output files. "
              "Do not commit, stage, install integrations, launch other agents or perform other work. "
              "If the command succeeds and feedback.json has decision approved, reply exactly TESSERA_AGENT_BROWSER_OK. "
              "Otherwise report the failure honestly. Command:\n" + command)
    if args.mobile_port:
        prompt = ("Run the exact shell command below and wait for real reviewer feedback. The review may wait several minutes; "
                  "use an adequate tool timeout and keep waiting without restarting it. A person will review example.txt on their phone. "
                  "Do not replace environment variables or open the browser separately. Read feedback.json when the command finishes. "
                  "The submitted review explicitly authorizes verifying and applying its justified change to example.txt. "
                  "Do not edit other source files, stage, commit, push or modify Git configuration. After a justified fix, "
                  "read example.txt back, report the outcome of the comment and finish with TESSERA_PHONE_FEEDBACK_OK. "
                  "Do not submit another review in this test. Command:\n" + command)
    if args.harness == "codex":
        argv = [str(args.agent), "exec", "--ignore-user-config", "--ephemeral", "--json",
                "--sandbox", "workspace-write", "-c", 'approval_policy="never"',
                "-c", "sandbox_workspace_write.network_access=true", prompt]
    else:
        profile = root / "config/opencode"
        profile.mkdir(parents=True)
        (profile / "opencode.json").write_text(json.dumps({"policies":[
            {"action":"provider.use","resource":"*","effect":"deny"},
            {"action":"provider.use","resource":"openai","effect":"allow"}]}))
        env["XDG_CONFIG_HOME"] = str(profile.parent)
        argv = [str(args.agent), "--standalone", "run", "--auto", "--archived", "--format", "json", prompt]
    baseline = {f["block_id"] for f in json.loads(run(["rex", "forward", "ls", "--json"]))["forwards"]}
    child = None
    report = {"harness":args.harness,"fixture":str(root),"expected_client":None if args.mobile_port else args.expected_client,
              "passed":False,"scope":"agent-tool browser routing; synthetic approval, not Inbox wake or restart recovery"}
    try:
        with (root / "agent.jsonl").open("w") as out, (root / "agent.stderr").open("w") as err:
            child = subprocess.Popen(argv, cwd=repo, env=env, stdout=out, stderr=err, start_new_session=True)
            deadline = time.monotonic() + 120
            while True:
                assert child.poll() is None, "Agent exited before the review; inspect fixture logs"
                try:
                    diff = request(url + "/api/diff")
                    if "+after" in diff.get("rawPatch", ""):
                        break
                except (OSError, ValueError):
                    pass
                assert time.monotonic() < deadline, "Agent tool did not start Plannotator; inspect fixture logs"
                time.sleep(.25)
            tool_env = json.loads((repo / "tool-env.json").read_text())
            assert tool_env["BROWSER"] == os.environ["BROWSER"]
            assert tool_env["REX_BLOCK"] == os.environ["REX_BLOCK"] and tool_env["REX_CLIENT"] is None
            report["tool_environment"] = tool_env
            print("Agent tool started native review with inherited browser and pane", flush=True)
            if args.mobile_port:
                dns = json.loads(run(["tailscale", "status", "--json"]))["Self"]["DNSName"].rstrip(".")
                phone_url = "https://" + dns + ":" + str(port)
                deadline = time.monotonic() + 30
                while str(port) not in json.loads(run(["tailscale", "serve", "status", "--json"])).get("TCP", {}):
                    assert time.monotonic() < deadline, "Native Tailscale publication did not start"
                    time.sleep(.25)
                report["phone_url"] = phone_url
                report["scope"] = "real phone Send to a waiting native agent; no synthetic feedback or native Inbox routing"
                print("PHONE_REVIEW_URL=" + phone_url, flush=True)
                print("Waiting for actual phone Send; no synthetic feedback is posted", flush=True)
                deadline = time.monotonic() + 600
                while child.poll() is None:
                    assert time.monotonic() < deadline, "Phone review did not finish"
                    time.sleep(.25)
                assert child.returncode == 0, "Agent failed after phone feedback"
            else:
                deadline = time.monotonic() + 30
                while True:
                    forwards = json.loads(run(["rex", "forward", "ls", "--json"]))["forwards"]
                    matching = [f for f in forwards if f["block_id"] not in baseline
                                and f.get("connect") in ["localhost:"+str(port),"127.0.0.1:"+str(port)]]
                    assert all(f.get("client") == args.expected_client for f in matching), "Browser routed to the wrong client"
                    if matching and any(f.get("connections",0) > 0 for f in matching):
                        report["browser_forward"] = matching[0]
                        break
                    assert time.monotonic() < deadline, "No browser connection through the expected Rex client"
                    time.sleep(.25)
                print("Forward established; this is not proof of a rendered UI", flush=True)
                print("Waiting for human confirmation: " + str(root / "browser-confirmed"), flush=True)
                deadline = time.monotonic() + 240
                while not (root / "browser-confirmed").exists():
                    assert child.poll() is None, "Agent exited before browser confirmation"
                    assert time.monotonic() < deadline, "Rendered UI was not confirmed; no approval sent"
                    time.sleep(.25)
                report["render_confirmed"] = True
                print("Rendered UI confirmed; submitting synthetic approval", flush=True)
                request(url + "/api/feedback", {"approved":True,"feedback":"","annotations":[]})
                assert child.wait(timeout=90) == 0, "Agent command failed after approval"
        result = json.loads((repo / "feedback.json").read_text())
        assert result["decision"] == ("annotated" if args.mobile_port else "approved")
        marker = "TESSERA_PHONE_FEEDBACK_OK" if args.mobile_port else "TESSERA_AGENT_BROWSER_OK"
        events = [json.loads(line) for line in (root / "agent.jsonl").read_text().splitlines() if line.strip()]
        if args.harness == "codex":
            sessions = {e["thread_id"] for e in events if e.get("type") == "thread.started"}
            messages = [e["item"].get("text", "") for e in events if e.get("type") == "item.completed"
                        and e.get("item", {}).get("type") == "agent_message"]
        else:
            sessions = {e["sessionID"] for e in events if e.get("sessionID")}
            messages = [e.get("part", {}).get("text", "") for e in events if e.get("type") == "text"]
        assert any((marker in text) if args.mobile_port else (text.strip() == marker) for text in messages)
        assert len(sessions) == 1, "Expected one native session throughout the test"
        report["native_session"] = sessions.pop()
        assert (repo / "example.txt").read_text() == ("reviewed\n" if args.mobile_port else "after\n")
        assert (repo / ".git/HEAD").read_bytes() == head
        if args.mobile_port:
            assert run(["git", "rev-parse", "HEAD"], cwd=repo, env=fixture_env).strip() == git_head
            assert (repo / ".git/index").read_bytes() == index
            assert json.loads(run(["tailscale", "serve", "status", "--json"])) == serve_before
        else:
            assert not (repo / ".git/index").exists()
        report["passed"] = True
        print("PASS: real phone feedback fixed in the same native session" if args.mobile_port else "PASS: agent tool -> native Plannotator -> Rex client browser -> same waiting agent", flush=True)
    finally:
        if child:
            try:
                os.killpg(child.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            try:
                child.wait(timeout=5)
            except subprocess.TimeoutExpired:
                os.killpg(child.pid, signal.SIGKILL)
                child.wait(timeout=5)
        for forward in json.loads(run(["rex", "forward", "ls", "--json"]))["forwards"]:
            if forward["block_id"] not in baseline and forward.get("connect") in ["localhost:"+str(port),"127.0.0.1:"+str(port)]:
                run(["rex", "block", "close", forward["block_id"]])
        (root / "result.json").write_text(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
