use serde_json::{Value, json};
use std::{path::Path, process::Command};
use tempfile::TempDir;
use tessera_review::{
    config::{Config, Permission, Profile},
    git, guard,
    opencode::Runtime,
    store::{Harness, Store, Task},
};

fn git_run(repo: &Path, args: &[&str]) {
    assert!(
        Command::new("git")
            .args(args)
            .current_dir(repo)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap()
            .status
            .success()
    );
}

async fn fixture(root: &Path) -> (std::path::PathBuf, std::path::PathBuf, Store, Task) {
    let repo = root.join("repo");
    std::fs::create_dir(&repo).unwrap();
    git_run(&repo, &["init", "-b", "task/guard"]);
    git_run(
        &repo,
        &[
            "-c",
            "user.name=Tessera Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "core.hooksPath=/dev/null",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--allow-empty",
            "-m",
            "Fixture",
        ],
    );
    let config = Config::default();
    let inspected = git::inspect(&config.tools.git, &repo).await.unwrap();
    let state = root.join("state");
    let mut store = Store::open(&state).unwrap();
    let task = store
        .create("Guard test", &inspected, "task/guard", &inspected.head)
        .unwrap();
    let task = store
        .assign(&task.id, Harness::Opencode, "ses_placeholder", false)
        .unwrap();
    (repo, state, store, task)
}

#[tokio::test]
async fn live_assignment_checks_both_harnesses_and_refuses_stale_or_completed_bindings() {
    let temp = TempDir::new().unwrap();
    let (_, state, mut store, task) = fixture(temp.path()).await;
    assert!(
        guard::check_assignment(
            &state,
            &task.id,
            Harness::Opencode,
            "ses_placeholder",
            task.assignment_version
        )
        .is_ok()
    );
    assert!(
        guard::check_assignment(
            &state,
            &task.id,
            Harness::Codex,
            "ses_placeholder",
            task.assignment_version
        )
        .is_err()
    );
    let codex = store
        .assign(
            &task.id,
            Harness::Codex,
            "00000000-0000-0000-0000-000000000001",
            true,
        )
        .unwrap();
    assert!(
        guard::check_assignment(
            &state,
            &task.id,
            Harness::Opencode,
            "ses_placeholder",
            task.assignment_version
        )
        .is_err()
    );
    assert!(
        guard::check_assignment(
            &state,
            &task.id,
            Harness::Codex,
            codex.session_id.as_deref().unwrap(),
            codex.assignment_version
        )
        .is_ok()
    );
    store.state(&task.id, "completed").unwrap();
    assert!(
        guard::check_assignment(
            &state,
            &task.id,
            Harness::Codex,
            codex.session_id.as_deref().unwrap(),
            codex.assignment_version
        )
        .is_err()
    );
    let missing = temp.path().join("missing");
    assert!(guard::check_assignment(&missing, &task.id, Harness::Codex, "missing", 0).is_err());
    assert!(!missing.exists(), "A guard read must not initialize state");
}

#[tokio::test]
async fn profile_refuses_overwrite_and_branch_drift() {
    let temp = TempDir::new().unwrap();
    let (repo, state, _, task) = fixture(temp.path()).await;
    let output = temp.path().join("profile");
    let config = Config::default();
    let binary = Path::new(env!("CARGO_BIN_EXE_tessera-review"));
    let mut unsupported = config.clone();
    unsupported.policy.profile = Profile::Strict;
    assert!(
        guard::prepare(
            &unsupported,
            &task,
            &state,
            binary,
            &temp.path().join("strict")
        )
        .await
        .is_err()
    );
    unsupported.policy.profile = Profile::Baseline;
    unsupported.policy.protected_branch_write = Permission::Ask;
    assert!(
        guard::prepare(
            &unsupported,
            &task,
            &state,
            binary,
            &temp.path().join("unsupported")
        )
        .await
        .is_err()
    );
    assert!(
        guard::prepare(&config, &task, &state, binary, &repo.join("unsafe-profile"))
            .await
            .is_err()
    );
    assert!(!repo.join("unsafe-profile").exists());
    let profile = guard::prepare(&config, &task, &state, binary, &output)
        .await
        .unwrap();
    assert!(!profile.enforced);
    assert!(
        guard::prepare(&config, &task, &state, binary, &output)
            .await
            .is_err()
    );
    git_run(&repo, &["switch", "-c", "protected"]);
    assert!(
        guard::prepare(&config, &task, &state, binary, &temp.path().join("drifted"))
            .await
            .is_err()
    );
    assert!(!temp.path().join("drifted").exists());
}

async fn evaluate(runtime: &Runtime, session: &str, action: &str, resource: &str) -> String {
    runtime
        .api(
            reqwest::Method::POST,
            &format!("/api/session/{session}/permission"),
            Some(json!({
                "agent":"build","action":action,"resources":[resource]
            })),
        )
        .await
        .unwrap()["effect"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[tokio::test]
#[ignore = "Requires TESSERA_TEST_OPENCODE=OpenCode 2.4.6; native engine, no model"]
async fn native_task_guard_blocks_drift_identity_errors_and_metadata_edits() {
    for (mode, expected) in [
        (Permission::Allow, "allow"),
        (Permission::Ask, "ask"),
        (Permission::Deny, "deny"),
    ] {
        let temp = TempDir::new().unwrap();
        let (repo, state, mut store, task) = fixture(temp.path()).await;
        let mut config = Config::default();
        config.policy.commit = mode;
        config.tools.opencode = std::env::var_os("TESSERA_TEST_OPENCODE").unwrap().into();
        let profile = guard::prepare(
            &config,
            &task,
            &state,
            Path::new(env!("CARGO_BIN_EXE_tessera-review")),
            &temp.path().join("profile"),
        )
        .await
        .unwrap();
        let candidate: Value = serde_json::from_slice(
            &std::fs::read(profile.config_home.join("opencode/opencode.json")).unwrap(),
        )
        .unwrap();
        let runtime = Runtime::start(
            &config.tools.opencode,
            &repo,
            &[(
                "XDG_CONFIG_HOME".into(),
                profile.config_home.clone().into_os_string(),
            )],
        )
        .await
        .unwrap();
        runtime
            .wait_permissions(&candidate["permissions"])
            .await
            .unwrap();
        runtime
            .wait_local_plugin("tessera.task-guard", &profile.plugin)
            .await
            .unwrap();
        let session = runtime
            .create_session("Tessera task guard check")
            .await
            .unwrap();
        let assigned = store
            .assign(&task.id, Harness::Opencode, &session, true)
            .unwrap();
        let mut binding: Value =
            serde_json::from_slice(&std::fs::read(&profile.binding).unwrap()).unwrap();
        binding["session"] = json!(session);
        binding["assignment_version"] = json!(assigned.assignment_version);
        std::fs::write(&profile.binding, serde_json::to_vec(&binding).unwrap()).unwrap();
        if mode == Permission::Allow {
            for field in ["git", "executable"] {
                let mut damaged = binding.clone();
                damaged[field] = json!(temp.path().join("missing-executable"));
                std::fs::write(&profile.binding, serde_json::to_vec(&damaged).unwrap()).unwrap();
                assert_eq!(
                    evaluate(&runtime, &session, "edit", "example.txt").await,
                    "deny"
                );
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let slow = temp.path().join("slow-check");
                std::fs::write(&slow, "#!/bin/sh\nexec /bin/sleep 4\n").unwrap();
                std::fs::set_permissions(&slow, std::fs::Permissions::from_mode(0o700)).unwrap();
                let mut damaged = binding.clone();
                damaged["executable"] = json!(slow);
                std::fs::write(&profile.binding, serde_json::to_vec(&damaged).unwrap()).unwrap();
                assert_eq!(
                    evaluate(&runtime, &session, "edit", "example.txt").await,
                    "deny"
                );
            }
            std::fs::write(&profile.binding, serde_json::to_vec(&binding).unwrap()).unwrap();
        }
        assert_eq!(
            evaluate(&runtime, &session, "shell", "git commit -m test").await,
            expected
        );
        assert_eq!(
            evaluate(&runtime, &session, "edit", "example.txt").await,
            "ask"
        );
        for command in [
            "git push origin HEAD",
            "git -C . commit -m bypass",
            "git update-ref refs/heads/main HEAD",
            "git switch main",
            "git worktree remove ../other",
        ] {
            assert_eq!(
                evaluate(&runtime, &session, "shell", command).await,
                "deny",
                "{command}"
            );
        }
        for path in [".git/config", ".GIT/config", "../outside.txt"] {
            assert_eq!(
                evaluate(&runtime, &session, "edit", path).await,
                "deny",
                "{path}"
            );
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(temp.path().join("nonexistent"), repo.join("dangling"))
                .unwrap();
            std::os::unix::fs::symlink(repo.join(".git"), repo.join("metadata-link")).unwrap();
            for path in ["dangling/new.txt", "metadata-link/config"] {
                assert_eq!(
                    evaluate(&runtime, &session, "edit", path).await,
                    "deny",
                    "{path}"
                );
            }
        }
        git_run(&repo, &["switch", "-c", "protected"]);
        assert_eq!(
            evaluate(&runtime, &session, "edit", "example.txt").await,
            "deny"
        );
        git_run(&repo, &["switch", "task/guard"]);
        std::fs::write(&profile.binding, b"{broken").unwrap();
        assert_eq!(
            evaluate(&runtime, &session, "edit", "example.txt").await,
            "deny"
        );
        std::fs::remove_file(&profile.binding).unwrap();
        assert_eq!(
            evaluate(&runtime, &session, "edit", "example.txt").await,
            "deny"
        );
        std::fs::write(&profile.binding, serde_json::to_vec(&binding).unwrap()).unwrap();
        let other = runtime
            .create_session("Tessera unrelated guard session")
            .await
            .unwrap();
        assert_eq!(
            evaluate(&runtime, &other, "edit", "example.txt").await,
            "deny"
        );
        store.state(&task.id, "completed").unwrap();
        assert_eq!(
            evaluate(&runtime, &session, "edit", "example.txt").await,
            "deny"
        );
        store.state(&task.id, "active").unwrap();
        assert_eq!(
            evaluate(&runtime, &session, "edit", "example.txt").await,
            "ask"
        );
        store
            .assign(&task.id, Harness::Opencode, "ses_replaced", true)
            .unwrap();
        assert_eq!(
            evaluate(&runtime, &session, "edit", "example.txt").await,
            "deny"
        );
        for id in [&session, &other] {
            runtime
                .api(reqwest::Method::DELETE, &format!("/api/session/{id}"), None)
                .await
                .unwrap();
        }
        runtime.stop().await.unwrap();
    }
}
