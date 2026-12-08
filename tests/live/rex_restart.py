#!/usr/bin/env python3
"""Observe restart semantics on a disposable Unix-only Rex server, never the user's server."""
import argparse
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import time
import urllib.request


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--plannotator", type=Path, required=True)
    parser.add_argument("--surface", choices=["review", "inbox"], default="review")
    args = parser.parse_args()
    binary = args.plannotator.resolve(strict=True)
    root = Path(tempfile.mkdtemp(prefix="tessera-restart-", dir="/tmp"))
    print("Restart fixture: " + str(root), flush=True)
    endpoint = "unix://" + str(root / "rex.sock")
    (root / "empty.lua").write_text("")
    (root / "change.patch").write_text("diff --git a/example.txt b/example.txt\n--- a/example.txt\n+++ b/example.txt\n@@ -1 +1 @@\n-before\n+after\n")
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        port = listener.getsockname()[1]
    native_args = ([str(binary), "inbox", "--open"] if args.surface == "inbox" else
                   [str(binary), "review", "--patch-file", str(root / "change.patch"), "--json", "--no-git-remote-check"])
    (root / "launch.py").write_text("import os\nfrom pathlib import Path\np=Path(__file__).parent\nwith (p/'launches').open('a') as f:f.write('started\\n')\nos.execv(" + repr(str(binary)) + "," + repr(native_args) + ")\n")
    log = (root / "rex.log").open("w")
    server = None
    report = {"surface":args.surface,"scope":"isolated Rex server restart; not a client reconnect or an agent recovery test"}
    inbox_env = {**os.environ, "PLANNOTATOR_DATA_DIR": str(root / "data"),
                 "PLANNOTATOR_INBOX_CONNECT":"0", "PLANNOTATOR_INBOX_NOTES":"0"}

    def rex(*argv):
        output = subprocess.run(["rex", "--autostart=false", "-S", endpoint, *argv],
                                capture_output=True, text=True, timeout=10)
        if output.returncode:
            raise RuntimeError(output.stderr[:1500])
        if not output.stdout.strip():
            return None
        try:
            return json.loads(output.stdout)
        except json.JSONDecodeError:
            return output.stdout.strip()

    def start():
        child = subprocess.Popen(["rex", "server", "run", "--listen", endpoint,
                                  "--state-dir", str(root / "state"), "--config", str(root / "empty.lua"),
                                  "--tailscale=false", "--log-level", "warn"], stdout=log, stderr=log)
        deadline = time.monotonic() + 10
        while True:
            if child.poll() is not None:
                raise RuntimeError("Isolated Rex exited: " + (root / "rex.log").read_text()[-1500:])
            try:
                rex("whoami", "--json")
                return child
            except (RuntimeError, OSError):
                if time.monotonic() > deadline:
                    child.terminate()
                    child.wait(timeout=5)
                    raise
                time.sleep(.1)

    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))

    def diff():
        nonlocal port
        deadline = time.monotonic() + 15
        while True:
            try:
                if args.surface == "inbox":
                    status = subprocess.run([str(binary), "inbox", "status", "--json"], env=inbox_env,
                                            text=True, capture_output=True, timeout=3)
                    if status.returncode:
                        raise OSError("Private Inbox is not running")
                    port = json.loads(status.stdout)["port"]
                route = "/api/inbox/threads" if args.surface == "inbox" else "/api/diff"
                with opener.open("http://127.0.0.1:" + str(port) + route, timeout=2) as response:
                    return json.load(response)
            except OSError:
                if time.monotonic() > deadline:
                    raise
                time.sleep(.1)

    try:
        server = start()
        created = rex("new", "Restart fixture", "-c", str(root), "--json")
        session = created["session_id"]
        program = rex("run", "-s", session, "-c", str(root), "--shell=none", "--keep-open", "--focus=false", "--json",
                      "--env", "PLANNOTATOR_PORT=" + str(port), "--env", "PLANNOTATOR_DATA_DIR=" + str(root / "data"),
                      "--env", "PLANNOTATOR_BROWSER=none", "--env", "PLANNOTATOR_INBOX_CONNECT=0",
                      "--env", "PLANNOTATOR_INBOX_NOTES=0", "--env", "PLANNOTATOR_UPDATE_CHECK=0",
                      "--env", "PLANNOTATOR_AI=disabled", "--env", "PLANNOTATOR_SHARE=disabled",
                      "--", "/usr/bin/python3", str(root / "launch.py"))
        block = program["block_ids"][0]
        before = diff()
        report["before_server_session"] = before.get("serverSession")
        report["before_process"] = rex("block", "call", "-b", block, "process")
        rex("server", "stop")
        server.wait(timeout=10)
        with socket.socket() as probe:
            probe.settimeout(.3)
            report["review_listening_while_rex_stopped"] = probe.connect_ex(("127.0.0.1", port)) == 0
        server = start()
        report["restored_sessions"] = rex("ls", "--json")
        report["after_process"] = rex("block", "call", "-b", block, "process")
        try:
            after = diff()
            report["after_server_session"] = after.get("serverSession")
        except OSError as error:
            report["after_review_error"] = str(error)
        report["launch_count"] = len((root / "launches").read_text().splitlines())
        report["same_surface_process"] = bool(report.get("before_server_session") and
            report.get("before_server_session") == report.get("after_server_session") and report["launch_count"] == 1)
        print(json.dumps(report, indent=2), flush=True)
    finally:
        try:
            if args.surface == "inbox":
                subprocess.run([str(binary), "inbox", "stop"], env=inbox_env,
                               capture_output=True, timeout=15, check=True)
        finally:
            try:
                if server and server.poll() is None:
                    try:
                        rex("server", "stop")
                        server.wait(timeout=10)
                    except (RuntimeError, subprocess.TimeoutExpired):
                        server.terminate()
                        server.wait(timeout=5)
            finally:
                log.close()
                (root / "result.json").write_text(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
