use serde_json::{Value, json};
use std::{path::Path, process::Stdio, time::Duration};

#[tokio::test]
#[ignore = "Requires TESSERA_TEST_PLANNOTATOR=0.29.25; native CLI prompt composition, no model calls"]
async fn native_review_composes_the_optional_preset_for_each_decision() {
    let binary =
        std::env::var_os("TESSERA_TEST_PLANNOTATOR").expect("Set the pinned native executable");
    let preset: Value = serde_json::from_str(include_str!("../presets/review-fix.json")).unwrap();
    for (approved, feedback, key) in [
        (false, "Fix the reviewed issue.", "denied"),
        (true, "", "approved"),
        (true, "Check the note.", "approvedWithNotes"),
    ] {
        let root = tempfile::TempDir::new().unwrap();
        let data = root.path().join("native");
        std::fs::create_dir(&data).unwrap();
        std::fs::write(
            data.join("config.json"),
            serde_json::to_vec(&preset).unwrap(),
        )
        .unwrap();
        let patch = root.path().join("change.patch");
        std::fs::write(&patch,"diff --git a/example.txt b/example.txt\n--- a/example.txt\n+++ b/example.txt\n@@ -1 +1 @@\n-before\n+after\n").unwrap();
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = socket.local_addr().unwrap().port();
        drop(socket);
        let mut command = tokio::process::Command::new(Path::new(&binary));
        for (name, _) in std::env::vars_os() {
            if name.to_string_lossy().starts_with("PLANNOTATOR_") {
                command.env_remove(name);
            }
        }
        let mut child = command
            .args(["review", "--patch-file"])
            .arg(&patch)
            .args(["--json", "--no-git-remote-check"])
            .current_dir(root.path())
            .env("PLANNOTATOR_DATA_DIR", &data)
            .env("PLANNOTATOR_BROWSER", "none")
            .env("PLANNOTATOR_AI", "disabled")
            .env("PLANNOTATOR_SHARE", "disabled")
            .env("PLANNOTATOR_UPDATE_CHECK", "0")
            .env("PLANNOTATOR_INBOX_CONNECT", "0")
            .env("PLANNOTATOR_INBOX_NOTES", "0")
            .env("PLANNOTATOR_REMOTE", "0")
            .env("PLANNOTATOR_PORT", port.to_string())
            .env("PLANNOTATOR_ORIGIN", "codex")
            .env("NO_ANON_PING", "1")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let url = format!("http://127.0.0.1:{port}");
        let started = std::time::Instant::now();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                panic!("Native review exited before readiness: {status}");
            }
            let response = std::process::Command::new("curl")
                .args(["--noproxy", "*", "--silent", "--fail", "--max-time", "2"])
                .arg(format!("{url}/api/diff"))
                .output()
                .unwrap();
            if response.status.success() {
                let diff: Value = serde_json::from_slice(&response.stdout).unwrap();
                assert!(diff["rawPatch"].as_str().unwrap().contains("+after"));
                break;
            }
            assert!(
                started.elapsed() < Duration::from_secs(15),
                "Native review did not become ready"
            );
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let response = std::process::Command::new("curl")
            .args([
                "--noproxy",
                "*",
                "--silent",
                "--fail",
                "--max-time",
                "5",
                "-H",
                "Content-Type: application/json",
                "-H",
            ])
            .arg(format!("Origin: {url}"))
            .args(["--data-binary"])
            .arg(json!({"approved":approved,"feedback":feedback,"annotations":[]}).to_string())
            .arg(format!("{url}/api/feedback"))
            .output()
            .unwrap();
        assert!(response.status.success());
        let output = tokio::time::timeout(Duration::from_secs(15), child.wait_with_output())
            .await
            .unwrap()
            .unwrap();
        assert!(output.status.success());
        let result: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            result["decision"],
            if approved { "approved" } else { "annotated" }
        );
        let configured = preset["prompts"]["review"][key].as_str().unwrap();
        let expected = if approved {
            configured.replace("{{feedback}}", feedback)
        } else {
            format!("{feedback}\n{configured}")
        };
        assert_eq!(result["message"], expected);
        assert_eq!(
            serde_json::from_slice::<Value>(&std::fs::read(data.join("config.json")).unwrap())
                .unwrap()["prompts"],
            preset["prompts"]
        );
    }
}
