#![cfg(unix)]
use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};
use tempfile::TempDir;
use tessera_review::config::Config;

fn executable(root: &Path, name: &str, body: &str) -> PathBuf {
    let path = root.join(name);
    fs::write(
        &path,
        format!("#!/bin/sh\n[ \"$1\" = --version ] || exit 7\n{body}\n"),
    )
    .unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
    path
}

fn fixture(root: &Path) -> Config {
    let mut config = Config::default();
    config.tools.git = executable(root, "git with spaces", "printf 'git version 2.50.0\\n'");
    config.tools.plannotator = executable(root, "plannotator", "printf 'plannotator 0.29.25\\n'");
    config
}

#[test]
fn selected_harness_is_required_and_unselected_harness_is_not_executed() {
    for harness in ["codex", "opencode"] {
        let temp = TempDir::new().unwrap();
        let mut config = fixture(temp.path());
        let skipped = executable(
            temp.path(),
            "must not run",
            ": > \"$TESSERA_TEST_MARKER\"; exit 9",
        );
        let selected = executable(
            temp.path(),
            "selected harness",
            if harness == "codex" {
                "printf 'codex-cli 0.174.0\\n'"
            } else {
                "printf 'opencode v2.4.6\\n'"
            },
        );
        if harness == "codex" {
            config.tools.codex = selected;
            config.tools.opencode = skipped;
        } else {
            config.tools.opencode = selected;
            config.tools.codex = skipped;
        }
        let path = temp.path().join("review.toml");
        fs::write(&path, toml::to_string(&config).unwrap()).unwrap();
        let marker = temp.path().join("unexpected");
        let state = temp.path().join("state");
        let output = cargo_bin_cmd!()
            .arg("--config")
            .arg(path)
            .arg("--state-dir")
            .arg(&state)
            .env("TESSERA_TEST_MARKER", &marker)
            .args(["--json", "doctor", "--harness", harness])
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        let report: Value = serde_json::from_slice(&output).unwrap();
        let report = &report["data"];
        assert_eq!(report["selected_harness"], harness);
        assert_eq!(report["tools_ready"], true);
        assert_eq!(report["compatibility_ready"], true);
        assert_eq!(report["agent_launch_ready"], false);
        assert_eq!(report["checks"].as_array().unwrap().len(), 3);
        assert!(
            report["checks"]
                .as_array()
                .unwrap()
                .iter()
                .all(|check| check["required"] == true)
        );
        assert!(!marker.exists());
        assert!(!state.exists());
    }
}

#[test]
fn missing_or_incompatible_selected_harness_returns_failure_without_starting_anything() {
    for failure in ["missing", "unsupported", "empty"] {
        let temp = TempDir::new().unwrap();
        let mut config = fixture(temp.path());
        config.tools.codex = if failure == "missing" {
            temp.path().join("missing")
        } else {
            executable(
                temp.path(),
                "unsupported codex",
                if failure == "empty" {
                    "exit 0"
                } else {
                    "printf 'codex-cli 999.0.0\\n'"
                },
            )
        };
        let path = temp.path().join("review.toml");
        fs::write(&path, toml::to_string(&config).unwrap()).unwrap();
        let state = temp.path().join("state");
        let output = cargo_bin_cmd!()
            .arg("--config")
            .arg(path)
            .arg("--state-dir")
            .arg(&state)
            .args(["--json", "doctor", "--harness", "codex"])
            .assert()
            .code(1)
            .get_output()
            .stdout
            .clone();
        let report: Value = serde_json::from_slice(&output).unwrap();
        let report = &report["data"];
        assert_eq!(report["tools_ready"], failure == "unsupported");
        assert_eq!(report["compatibility_ready"], false);
        assert_eq!(report["checks"][2]["expected_version"], "codex-cli 0.174.0");
        assert_eq!(report["checks"][2]["compatible"], false);
        assert!(!state.exists());
    }
}
