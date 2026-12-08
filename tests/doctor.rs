#![cfg(unix)]
use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;
use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

fn executable(root: &Path, name: &str, version: &str) -> PathBuf {
    let path = root.join(name);
    std::fs::write(&path,format!("#!/bin/sh\n[ \"$1\" = '--version' ] && [ \"$#\" = 1 ] || exit 9\nprintf '%s\\n' '{version}'\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
    path
}

#[test]
fn checks_only_selected_tools_and_inherits_native_environment_without_creating_state() {
    for harness in [None, Some("codex"), Some("opencode")] {
        let root = tempfile::TempDir::new().unwrap();
        let git = executable(root.path(), "git path", "git version 2.50.0");
        let plannotator = root.path().join("plannotator");
        let native = root.path().join("native-data-must-stay-absent");
        std::fs::write(&plannotator,"#!/bin/sh\n[ \"$#\" = 1 ] && [ \"$1\" = '--version' ] || exit 9\n[ \"$PLANNOTATOR_AI\" = 'user-choice' ] && [ \"$PLANNOTATOR_BROWSER\" = 'chosen-browser' ] || exit 8\nprintf '%s\\n' 'plannotator 0.29.25'\n").unwrap();
        std::fs::set_permissions(&plannotator, std::fs::Permissions::from_mode(0o700)).unwrap();
        let marker = root.path().join("unselected-ran");
        let unselected = root.path().join("unselected");
        std::fs::write(
            &unselected,
            format!("#!/bin/sh\n/usr/bin/touch '{}'\nexit 7\n", marker.display()),
        )
        .unwrap();
        std::fs::set_permissions(&unselected, std::fs::Permissions::from_mode(0o700)).unwrap();
        let codex = if harness == Some("codex") {
            executable(root.path(), "codex", "codex-cli 0.174.0")
        } else {
            unselected.clone()
        };
        let opencode = if harness == Some("opencode") {
            executable(root.path(), "opencode", "opencode v2.4.6")
        } else {
            unselected
        };
        let mut cmd = cargo_bin_cmd!();
        cmd.env("PLANNOTATOR_DATA_DIR", &native)
            .env("PLANNOTATOR_AI", "user-choice")
            .env("PLANNOTATOR_BROWSER", "chosen-browser")
            .arg("doctor")
            .arg("--json")
            .arg("--git")
            .arg(git)
            .arg("--plannotator")
            .arg(plannotator)
            .arg("--codex")
            .arg(codex)
            .arg("--opencode")
            .arg(opencode);
        if let Some(harness) = harness {
            cmd.args(["--harness", harness]);
        }
        let output = cmd.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let value: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(value["data"]["versions_match"], true);
        assert_eq!(
            value["data"]["checks"].as_array().unwrap().len(),
            if harness.is_some() { 3 } else { 2 }
        );
        assert!(!marker.exists());
        assert!(!native.exists());
    }
}

#[test]
fn missing_unknown_or_empty_versions_fail_without_running_setup() {
    for version in [None, Some("codex-cli 9.9.9"), Some("")] {
        let root = tempfile::TempDir::new().unwrap();
        let git = executable(root.path(), "git", "git version 2.50.0");
        let plan = executable(root.path(), "plannotator", "plannotator 0.29.25");
        let codex = version
            .map(|v| executable(root.path(), "codex", v))
            .unwrap_or_else(|| root.path().join("missing"));
        let output = cargo_bin_cmd!()
            .args(["doctor", "--json", "--harness", "codex"])
            .arg("--git")
            .arg(git)
            .arg("--plannotator")
            .arg(plan)
            .arg("--codex")
            .arg(codex)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1));
        let value: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(value["data"]["versions_match"], false);
        assert_eq!(value["data"]["checks"][2]["matches_tested_version"], false);
    }
}

#[test]
fn removed_controller_commands_never_fall_back_to_unprotected_execution() {
    for args in [
        vec!["agent", "run"],
        vec!["review", "run"],
        vec!["task", "assign"],
        vec!["policy", "render"],
        vec!["inbox", "start"],
    ] {
        cargo_bin_cmd!().args(args).assert().code(2);
    }
}
