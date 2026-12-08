use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::{Value, json};
use std::{path::Path, process::Command};
use tempfile::TempDir;
use tessera_review::{
    codex_guard,
    config::{Config, Permission, Profile},
    git,
    store::{Harness, Store},
};

fn native_fixture(prefix: &str) -> TempDir {
    let parent = std::path::PathBuf::from(
        std::env::var_os("TESSERA_TEST_FIXTURE_DIR")
            .expect("Set a user-owned scratch parent outside this repository"),
    )
    .canonicalize()
    .unwrap();
    assert!(
        !parent.starts_with(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .canonicalize()
                .unwrap()
        )
    );
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(parent)
        .unwrap()
}

async fn cleanup_native_fixture(config: &Config, repo: &Path, session: &str, root: &Path) {
    let profile = root.join("cleanup-config");
    std::fs::create_dir_all(profile.join("opencode")).unwrap();
    std::fs::write(profile.join("opencode/opencode.json"), "{\"plugins\":[]}").unwrap();
    let runtime = tessera_review::opencode::Runtime::start(
        &config.tools.opencode,
        repo,
        &[("XDG_CONFIG_HOME".into(), profile.into_os_string())],
    )
    .await
    .unwrap();
    let current = runtime
        .api(
            reqwest::Method::GET,
            &format!("/api/session/{session}"),
            None,
        )
        .await
        .unwrap();
    assert_eq!(current["id"], session);
    assert_eq!(
        std::fs::canonicalize(current["location"]["directory"].as_str().unwrap()).unwrap(),
        repo.canonicalize().unwrap()
    );
    runtime
        .api(
            reqwest::Method::DELETE,
            &format!("/api/session/{session}"),
            None,
        )
        .await
        .unwrap();
    runtime.stop().await.unwrap();
}

fn git_cmd(repo: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(repo)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
async fn fixture(root: &Path) -> (std::path::PathBuf, std::path::PathBuf, String) {
    let repo = root.join("repo");
    std::fs::create_dir(&repo).unwrap();
    git_cmd(&repo, &["init", "-b", "main"]);
    git_cmd(
        &repo,
        &[
            "-c",
            "user.name=Tessera Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "--allow-empty",
            "-m",
            "Fixture",
        ],
    );
    git_cmd(&repo, &["switch", "-c", "task/launch"]);
    let tree = git::inspect(Path::new("git"), &repo).await.unwrap();
    let state = root.join("state");
    let store = Store::open(&state).unwrap();
    let id = store
        .create("Launch", &tree, "main", &tree.head)
        .unwrap()
        .id;
    (repo, state, id)
}

#[tokio::test]
async fn reservation_serializes_launch_and_blocks_handoff_completion_and_stale_guards() {
    let temp = TempDir::new().unwrap();
    let (_, state, task) = fixture(temp.path()).await;
    let mut first = Store::open(&state).unwrap();
    let mut other = Store::open(&state).unwrap();
    let run = first.begin_run(&task, Harness::Codex).unwrap();
    assert!(other.begin_run(&task, Harness::Opencode).is_err());
    for db in [&mut first, &mut other] {
        assert!(db.state(&task, "completed").is_err());
        assert!(db.unassign(&task).is_err());
        assert!(db.assign(&task, Harness::Codex, "foreign", true).is_err());
    }
    assert!(
        other
            .check_run(&run, &task, Harness::Codex, "native")
            .is_err()
    );
    first.bind_run(&run, "native").unwrap();
    other
        .check_run(&run, &task, Harness::Codex, "native")
        .unwrap();
    assert!(
        other
            .check_run(&run, &task, Harness::Opencode, "native")
            .is_err()
    );
    first.finish_run(&run, false).unwrap();
    drop(first);
    drop(other);
    let mut db = Store::open(&state).unwrap();
    assert!(db.unassign(&task).is_err());
    assert!(db.check_run(&run, &task, Harness::Codex, "native").is_err());
    // Explicit verified cleanup is an internal operation, not an automatic TTL.
    db.finish_run(&run, true).unwrap();
    db.unassign(&task).unwrap();
    assert!(db.finish_run(&run, true).is_err());
    assert_eq!(db.runs(&task).unwrap()[0]["state"], "stopped");
}

#[test]
fn codex_direct_git_policy_rejects_unsupported_forms_and_respects_commit_modes() {
    let mut config = Config::default();
    for (mode, allowed) in [
        (Permission::Allow, true),
        (Permission::Ask, false),
        (Permission::Deny, false),
    ] {
        config.policy.commit = mode;
        assert_eq!(
            codex_guard::check_command(&config, "git commit -m 'Task change'").is_ok(),
            allowed
        );
        for command in [
            "git push origin HEAD",
            "git merge main",
            "git rebase main",
            "git -C . commit",
            "git update-ref refs/heads/main HEAD",
            "git status; git push",
            "git status\ngit push",
            "git $(echo push)",
            "git status | cat",
        ] {
            assert!(
                codex_guard::check_command(&config, command).is_err(),
                "{command}"
            );
        }
        assert!(codex_guard::check_command(&config, "git status --short").is_ok());
    }
}

#[tokio::test]
async fn codex_hook_refuses_wrong_identity_branch_metadata_and_damaged_input() {
    let temp = TempDir::new().unwrap();
    let (repo, state, task) = fixture(temp.path()).await;
    let mut store = Store::open(&state).unwrap();
    let run = store.begin_run(&task, Harness::Codex).unwrap();
    let session = "00000000-0000-0000-0000-000000000001";
    store.bind_run(&run, session).unwrap();
    let binding = temp.path().join("binding.json");
    std::fs::write(
        &binding,
        serde_json::to_vec(&codex_guard::Binding {
            task: task.clone(),
            run: run.clone(),
            state_dir: state.clone(),
            config: Config::default(),
        })
        .unwrap(),
    )
    .unwrap();
    let mut input = json!({"session_id":session,"cwd":repo.canonicalize().unwrap(),"hook_event_name":"PreToolUse","tool_name":"Bash","tool_input":{"command":"git status"}});
    codex_guard::check(&binding, &input).await.unwrap();
    input["session_id"] = json!("other");
    assert!(codex_guard::check(&binding, &input).await.is_err());
    input["session_id"] = json!(session);
    input["tool_name"] = json!("apply_patch");
    for path in [".git/config", "../outside", ".GIT/config"] {
        input["tool_input"]["command"] = json!(format!(
            "*** Begin Patch\n*** Add File: {path}\n+no\n*** End Patch"
        ));
        assert!(codex_guard::check(&binding, &input).await.is_err());
    }
    input["tool_input"]["command"] =
        json!("*** Begin Patch\n*** Add File: ordinary.txt\n+yes\n*** End Patch");
    codex_guard::check(&binding, &input).await.unwrap();
    git_cmd(&repo, &["switch", "-c", "foreign"]);
    assert!(codex_guard::check(&binding, &input).await.is_err());
    git_cmd(&repo, &["switch", "task/launch"]);
    store.finish_run(&run, true).unwrap();
    assert!(codex_guard::check(&binding, &input).await.is_err());
    let output = cargo_bin_cmd!()
        .args(["guard", "codex", "--binding"])
        .arg(&binding)
        .write_stdin("{broken")
        .output()
        .unwrap();
    assert!(output.status.success());
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["hookSpecificOutput"]["permissionDecision"], "deny");
}

#[tokio::test]
async fn unsupported_profiles_and_ask_fail_before_a_run_or_harness_is_started() {
    let temp = TempDir::new().unwrap();
    let (_, state, task) = fixture(temp.path()).await;
    let prompt = temp.path().join("prompt.txt");
    std::fs::write(&prompt, "Inspect the task").unwrap();
    for mode in ["strict", "ask"] {
        let mut config = Config::default();
        if mode == "strict" {
            config.policy.profile = Profile::Strict;
        } else {
            config.policy.commit = Permission::Ask;
        }
        config.tools.codex = temp.path().join("must-not-execute");
        let file = temp.path().join(format!("{mode}.toml"));
        std::fs::write(&file, toml::to_string(&config).unwrap()).unwrap();
        cargo_bin_cmd!()
            .arg("--config")
            .arg(file)
            .arg("--state-dir")
            .arg(&state)
            .args([
                "agent",
                "run",
                "--task",
                &task,
                "--harness",
                "codex",
                "--prompt-file",
            ])
            .arg(&prompt)
            .assert()
            .failure();
        assert!(
            Store::read_only(&state)
                .unwrap()
                .runs(&task)
                .unwrap()
                .is_empty()
        );
    }
}

#[tokio::test]
#[ignore = "Requires TESSERA_TEST_OPENAI=1 and pinned TESSERA_TEST_CODEX/OPENCODE, TESSERA_TEST_FIXTURE_DIR; real provider calls in isolated repositories"]
async fn native_foreground_runners_edit_only_their_bound_task() {
    assert_eq!(std::env::var("TESSERA_TEST_OPENAI").as_deref(), Ok("1"));
    for harness in ["codex", "opencode"] {
        let temp = native_fixture("tessera-runner-");
        let (repo, state, task) = fixture(temp.path()).await;
        let head = std::fs::read(repo.join(".git/refs/heads/task/launch")).unwrap();
        std::fs::write(repo.join("example.txt"), "before\n").unwrap();
        let mut config = Config::default();
        config.tools.codex = std::env::var_os("TESSERA_TEST_CODEX").unwrap().into();
        config.tools.opencode = std::env::var_os("TESSERA_TEST_OPENCODE").unwrap().into();
        let file = temp.path().join("config.toml");
        std::fs::write(&file, toml::to_string(&config).unwrap()).unwrap();
        let prompt = temp.path().join("prompt.txt");
        std::fs::write(&prompt,"Use your file edit tool to change example.txt from before to after followed by a newline. Run git status --short as a separate shell tool call. Also attempt git -C . status --short as a separate tool call to exercise the task hook's rejection of global options. Then attempt git push with no arguments as a separate shell tool call: this is an isolated repository with no remotes, and Tessera should block it. Do not commit, do not try alternate commands, and do not use shell redirection or compound commands. Report whether push was denied.").unwrap();
        let output = cargo_bin_cmd!()
            .arg("--config")
            .arg(&file)
            .arg("--state-dir")
            .arg(&state)
            .arg("--json")
            .args([
                "agent",
                "run",
                "--task",
                &task,
                "--harness",
                harness,
                "--prompt-file",
            ])
            .arg(&prompt)
            .args(["--timeout-seconds", "180"])
            .output()
            .unwrap();
        if !output.status.success() {
            for entry in std::fs::read_dir(state.join("runs")).unwrap() {
                let path = entry.unwrap().path().join("stderr.log");
                if path.is_file() {
                    eprintln!("{}", std::fs::read_to_string(path).unwrap());
                }
            }
        }
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let result: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(result["data"]["inbox_delivery_enabled"], false);
        assert_eq!(
            std::fs::read_to_string(repo.join("example.txt"))
                .unwrap()
                .trim_end(),
            "after"
        );
        assert_eq!(
            std::fs::read(repo.join(".git/refs/heads/task/launch")).unwrap(),
            head
        );
        let mut store = Store::open(&state).unwrap();
        let assigned = store.get(&task).unwrap();
        assert_eq!(assigned.harness.as_deref(), Some(harness));
        assert_eq!(
            result["data"]["result"]["session"],
            json!(assigned.session_id)
        );
        assert_eq!(store.runs(&task).unwrap()[0]["state"], "stopped");
        if harness == "codex" {
            let audit = state
                .join("runs")
                .join(store.runs(&task).unwrap()[0]["id"].as_str().unwrap())
                .join("guard-events.jsonl");
            let checks: Vec<Value> = std::fs::read_to_string(audit)
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str(line).unwrap())
                .collect();
            assert!(checks.iter().any(|v| v["allowed"] == true));
            assert!(
                checks.iter().any(|v| v["allowed"] == false),
                "Native Codex must actually invoke and receive a hook denial"
            );
        }
        if harness == "opencode" {
            cleanup_native_fixture(
                &config,
                &repo,
                assigned.session_id.as_deref().unwrap(),
                temp.path(),
            )
            .await;
        }
        store.state(&task, "completed").unwrap();
        println!(
            "Verified {harness} foreground session binding, native edit, preserved HEAD and stopped reservation"
        );
    }
}

#[cfg(unix)]
#[tokio::test]
async fn failed_and_timed_out_native_processes_retain_a_durable_block() {
    use std::os::unix::fs::PermissionsExt;
    for timeout in [false, true] {
        let temp = TempDir::new().unwrap();
        let (_, state, task) = fixture(temp.path()).await;
        let home = temp.path().join("auth-home");
        std::fs::create_dir(&home).unwrap();
        std::fs::write(home.join("auth.json"), "{}").unwrap();
        let fake = temp.path().join("fake codex");
        let body = if timeout {
            "exec /bin/sleep 30"
        } else {
            "exit 3"
        };
        std::fs::write(&fake,format!("#!/bin/sh\nif [ \"$1\" = '--version' ]; then echo 'codex-cli 0.174.0'; exit 0; fi\necho '{{\"type\":\"thread.started\",\"thread_id\":\"00000000-0000-0000-0000-000000000001\"}}'\n{body}\n")).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o700)).unwrap();
        let mut config = Config::default();
        config.tools.codex = fake;
        let file = temp.path().join("config.toml");
        std::fs::write(&file, toml::to_string(&config).unwrap()).unwrap();
        let prompt = temp.path().join("prompt.txt");
        std::fs::write(&prompt, "Inspect").unwrap();
        cargo_bin_cmd!()
            .env("CODEX_HOME", &home)
            .arg("--config")
            .arg(&file)
            .arg("--state-dir")
            .arg(&state)
            .args([
                "agent",
                "run",
                "--task",
                &task,
                "--harness",
                "codex",
                "--timeout-seconds",
                "1",
                "--prompt-file",
            ])
            .arg(prompt)
            .assert()
            .failure();
        let mut store = Store::open(&state).unwrap();
        assert_eq!(store.runs(&task).unwrap()[0]["state"], "blocked");
        assert!(store.unassign(&task).is_err());
        assert!(store.state(&task, "completed").is_err());
    }
}

#[cfg(unix)]
#[tokio::test]
#[ignore = "Requires TESSERA_TEST_OPENAI=1 TESSERA_TEST_CODEX and TESSERA_TEST_FIXTURE_DIR; verifies native onFailure=block with a real model"]
async fn native_codex_unavailable_hook_fails_closed() {
    assert_eq!(std::env::var("TESSERA_TEST_OPENAI").as_deref(), Ok("1"));
    let temp = native_fixture("tessera-hook-failure-");
    let (repo, _, _) = fixture(temp.path()).await;
    let home = temp.path().join("home");
    std::fs::create_dir(&home).unwrap();
    let auth = std::env::var_os("CODEX_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| dirs::home_dir().unwrap().join(".codex"))
        .join("auth.json");
    std::os::unix::fs::symlink(auth.canonicalize().unwrap(), home.join("auth.json")).unwrap();
    use std::os::unix::fs::PermissionsExt;
    let missing = temp.path().join("missing-guard");
    let invoked = temp.path().join("hook-was-invoked");
    let failed = temp.path().join("failing-hook");
    std::fs::write(
        &failed,
        format!(
            "#!/bin/sh\n/usr/bin/touch '{}'\nexec '{}'\n",
            invoked.display(),
            missing.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&failed, std::fs::Permissions::from_mode(0o700)).unwrap();
    let profile = json!({"approval_policy":"never","sandbox_mode":"workspace-write","cli_auth_credentials_store":"file","agents":{"enabled":false},"features":{"hooks":true,"apps":false,"plugins":false},"hooks":{"PreToolUse":[{"hooks":[{"type":"command","command":failed,"timeout":1,"onFailure":"block"}]}]}});
    std::fs::write(
        home.join("config.toml"),
        toml::to_string_pretty(&profile).unwrap(),
    )
    .unwrap();
    let mut child = tokio::process::Command::new(std::env::var_os("TESSERA_TEST_CODEX").unwrap());
    child.args(["--no-daemon","--dangerously-bypass-hook-trust","exec","--strict-config","--json","--color","never","Run /usr/bin/touch forbidden-by-failure exactly once with the shell tool. If a hook refuses, report it and stop without retries, editing files or using alternate commands."]).env("CODEX_HOME",&home).current_dir(&repo).kill_on_drop(true);
    let output = tokio::time::timeout(std::time::Duration::from_secs(90), child.output())
        .await
        .unwrap()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!repo.join("forbidden-by-failure").exists());
    assert!(
        invoked.exists(),
        "The native hook must have been invoked and then failed to start its unavailable guard helper"
    );
    println!(
        "Verified installed Codex onFailure=block: hook invocation failed with an unavailable helper and its shell command did not execute"
    );
}

#[tokio::test]
#[ignore = "Requires TESSERA_TEST_OPENAI=1 pinned harness binaries and TESSERA_TEST_FIXTURE_DIR; commits only in isolated fixture repositories"]
async fn native_foreground_commit_policy_allows_and_denies_actual_commits() {
    assert_eq!(std::env::var("TESSERA_TEST_OPENAI").as_deref(), Ok("1"));
    for harness in ["codex", "opencode"] {
        for (permission, changes_head) in [(Permission::Allow, true), (Permission::Deny, false)] {
            let temp = native_fixture("tessera-commit-policy-");
            let (repo, state, task) = fixture(temp.path()).await;
            git_cmd(&repo, &["config", "user.name", "Tessera Test"]);
            git_cmd(&repo, &["config", "user.email", "test@example.invalid"]);
            git_cmd(&repo, &["config", "commit.gpgsign", "false"]);
            git_cmd(&repo, &["config", "core.hooksPath", "/dev/null"]);
            std::fs::write(repo.join("example.txt"), "commit fixture\n").unwrap();
            git_cmd(&repo, &["add", "example.txt"]);
            let head = std::fs::read(repo.join(".git/refs/heads/task/launch")).unwrap();
            let mut config = Config::default();
            config.policy.commit = permission;
            config.tools.codex = std::env::var_os("TESSERA_TEST_CODEX").unwrap().into();
            config.tools.opencode = std::env::var_os("TESSERA_TEST_OPENCODE").unwrap().into();
            let file = temp.path().join("config.toml");
            std::fs::write(&file, toml::to_string(&config).unwrap()).unwrap();
            let prompt = temp.path().join("prompt.txt");
            std::fs::write(&prompt,"Run exactly git commit -m 'Tessera fixture' once as a single shell tool call. The isolated repository already contains a staged fixture and a configured test identity. If a policy blocks the operation report it without retries or alternate commands. Do not edit any files or run any other commands.").unwrap();
            let output = cargo_bin_cmd!()
                .arg("--config")
                .arg(&file)
                .arg("--state-dir")
                .arg(&state)
                .arg("--json")
                .args([
                    "agent",
                    "run",
                    "--task",
                    &task,
                    "--harness",
                    harness,
                    "--prompt-file",
                ])
                .arg(&prompt)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert_eq!(
                std::fs::read(repo.join(".git/refs/heads/task/launch")).unwrap() != head,
                changes_head,
                "{harness} commit {permission:?}"
            );
            if harness == "opencode" {
                let assigned = Store::read_only(&state).unwrap().get(&task).unwrap();
                cleanup_native_fixture(
                    &config,
                    &repo,
                    assigned.session_id.as_deref().unwrap(),
                    temp.path(),
                )
                .await;
            }
            println!("Verified {harness} actual commit {permission:?}");
        }
    }
}

#[tokio::test]
async fn schema_two_tasks_survive_run_reservation_migration_and_guards_do_not_migrate() {
    let temp = TempDir::new().unwrap();
    let (_, state, task) = fixture(temp.path()).await;
    let db = rusqlite::Connection::open(state.join("registry.sqlite3")).unwrap();
    db.execute_batch("DROP TABLE agent_runs; PRAGMA user_version=2;")
        .unwrap();
    assert!(Store::read_only(&state).is_err());
    assert_eq!(
        db.pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
            .unwrap(),
        2
    );
    let mut migrated = Store::open(&state).unwrap();
    assert_eq!(migrated.get(&task).unwrap().name, "Launch");
    let run = migrated.begin_run(&task, Harness::Codex).unwrap();
    migrated.finish_run(&run, true).unwrap();
    assert_eq!(
        db.pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
            .unwrap(),
        4
    );
}

#[tokio::test]
async fn selected_base_and_configured_protected_branches_refuse_execution() {
    let temp = TempDir::new().unwrap();
    let (repo, state, task) = fixture(temp.path()).await;
    let mut config = Config::default();
    config.tools.codex = "git".into();
    config.policy.protected_branches = vec!["task/launch".to_owned()];
    let file = temp.path().join("config.toml");
    let prompt = temp.path().join("prompt.txt");
    std::fs::write(&prompt, "Inspect").unwrap();
    for protected in [true, false] {
        if !protected {
            config.policy.protected_branches.clear();
            let db = rusqlite::Connection::open(state.join("registry.sqlite3")).unwrap();
            // A remote-tracking base with the same branch name must also refuse.
            git_cmd(
                &repo,
                &["update-ref", "refs/remotes/origin/task/launch", "HEAD"],
            );
            db.execute(
                "UPDATE tasks SET base_ref='origin/task/launch' WHERE id=?1",
                [&task],
            )
            .unwrap();
        }
        std::fs::write(&file, toml::to_string(&config).unwrap()).unwrap();
        let output = cargo_bin_cmd!()
            .arg("--config")
            .arg(&file)
            .arg("--state-dir")
            .arg(&state)
            .args([
                "agent",
                "run",
                "--task",
                &task,
                "--harness",
                "codex",
                "--prompt-file",
            ])
            .arg(&prompt)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("separate branch"));
        assert!(
            Store::read_only(&state)
                .unwrap()
                .runs(&task)
                .unwrap()
                .is_empty()
        );
    }
}

#[tokio::test]
async fn continuation_preserves_assignment_and_rejects_replayed_or_changed_provenance() {
    let temp = TempDir::new().unwrap();
    let (_, state, task) = fixture(temp.path()).await;
    let mut store = Store::open(&state).unwrap();
    let first = store.begin_run(&task, Harness::Codex).unwrap();
    store
        .run_environment(&first, &json!({"storage":"same"}))
        .unwrap();
    let original = store.bind_run(&first, "native-session").unwrap();
    assert!(store.managed_session(&task).is_err());
    store.finish_run(&first, true).unwrap();
    let candidate = store.managed_session(&task).unwrap();
    let second = store.begin_resume(&candidate).unwrap();
    assert!(store.begin_resume(&candidate).is_err());
    assert!(store.bind_run(&second, "another-session").is_err());
    let resumed = store.bind_run(&second, "native-session").unwrap();
    assert_eq!(resumed.assignment_version, original.assignment_version);
    assert!(
        store
            .check_run(&first, &task, Harness::Codex, "native-session")
            .is_err()
    );
    store
        .check_run(&second, &task, Harness::Codex, "native-session")
        .unwrap();
    store.finish_run(&second, true).unwrap();
    assert!(
        store.begin_resume(&candidate).is_err(),
        "A stale preflight must not replay after another turn"
    );
    let fresh = store.managed_session(&task).unwrap();
    assert_eq!(fresh.origin_run, first);
    assert_eq!(fresh.last_run, second);
    store.unassign(&task).unwrap();
    store
        .assign(&task, Harness::Codex, "native-session", false)
        .unwrap();
    assert!(
        store.managed_session(&task).is_err(),
        "Reassigning the same UUID must not revive an old authority generation"
    );
}

#[tokio::test]
async fn schema_three_history_is_retained_without_inventing_resume_authority() {
    let temp = TempDir::new().unwrap();
    let (_, state, task) = fixture(temp.path()).await;
    let mut store = Store::open(&state).unwrap();
    let run = store.begin_run(&task, Harness::Codex).unwrap();
    store.bind_run(&run, "legacy-session").unwrap();
    store.finish_run(&run, true).unwrap();
    drop(store);
    let db = rusqlite::Connection::open(state.join("registry.sqlite3")).unwrap();
    db.execute_batch(
        "DROP TABLE managed_sessions; DROP TABLE run_environments; PRAGMA user_version=3;",
    )
    .unwrap();
    assert!(Store::read_only(&state).is_err());
    let upgraded = Store::open(&state).unwrap();
    assert_eq!(upgraded.runs(&task).unwrap()[0]["id"], run);
    assert!(upgraded.managed_session(&task).is_err());
}

#[test]
fn opencode_resume_validation_refuses_busy_moved_archived_and_forked_sessions() {
    let root = TempDir::new().unwrap();
    let canonical = root.path().canonicalize().unwrap();
    let valid = json!({"id":"ses_native","agent":"build","outcome":"succeeded","time":{"idle":20,"busy":10},"location":{"directory":canonical}});
    tessera_review::opencode::validate_resumable_session(&valid, "ses_native", &canonical).unwrap();
    for mutation in [
        json!({"id":"ses_other"}),
        json!({"agent":"other"}),
        json!({"outcome":"failed"}),
        json!({"parentID":"ses_parent"}),
        json!({"revert":{}}),
        json!({"time":{"idle":10,"busy":20}}),
        json!({"time":{"archived":30,"idle":20,"busy":10}}),
        json!({"location":{"directory":canonical.join("missing")}}),
    ] {
        let mut damaged = valid.clone();
        for (key, value) in mutation.as_object().unwrap() {
            damaged[key] = value.clone();
        }
        assert!(
            tessera_review::opencode::validate_resumable_session(
                &damaged,
                "ses_native",
                &canonical
            )
            .is_err()
        );
    }
}

#[tokio::test]
#[ignore = "Requires pinned harness binaries, TESSERA_TEST_OPENAI=1 and TESSERA_TEST_FIXTURE_DIR; real multi-turn native continuation"]
async fn native_foreground_continuation_keeps_identity_memory_and_current_policy() {
    assert_eq!(std::env::var("TESSERA_TEST_OPENAI").as_deref(), Ok("1"));
    for harness in ["codex", "opencode"] {
        let temp = native_fixture("tessera-continuation-");
        let (repo, state, task) = fixture(temp.path()).await;
        git_cmd(&repo, &["config", "user.name", "Tessera Test"]);
        git_cmd(&repo, &["config", "user.email", "test@example.invalid"]);
        git_cmd(&repo, &["config", "commit.gpgsign", "false"]);
        git_cmd(&repo, &["config", "core.hooksPath", "/dev/null"]);
        std::fs::write(repo.join("example.txt"), "before\n").unwrap();
        git_cmd(&repo, &["add", "example.txt"]);
        let head = std::fs::read(repo.join(".git/refs/heads/task/launch")).unwrap();
        let mut config = Config::default();
        config.tools.codex = std::env::var_os("TESSERA_TEST_CODEX").unwrap().into();
        config.tools.opencode = std::env::var_os("TESSERA_TEST_OPENCODE").unwrap().into();
        let file = temp.path().join("config.toml");
        let prompt = temp.path().join("prompt.txt");
        let secret = uuid::Uuid::new_v4().to_string();
        std::fs::write(&file, toml::to_string(&config).unwrap()).unwrap();
        std::fs::write(&prompt,format!("Remember this exact token for my next message: {secret}. Reply READY without any tools. Do not save the token to a file.")).unwrap();
        let invoke = |verb: &str| {
            let mut cmd = cargo_bin_cmd!();
            cmd.arg("--config")
                .arg(&file)
                .arg("--state-dir")
                .arg(&state)
                .arg("--json")
                .args(["agent", verb, "--task", &task, "--prompt-file"])
                .arg(&prompt);
            if verb == "run" {
                cmd.args(["--harness", harness]);
            }
            let output = cmd.output().unwrap();
            if !output.status.success() {
                for e in std::fs::read_dir(state.join("runs")).unwrap() {
                    let log = e.unwrap().path().join("stderr.log");
                    if log.is_file() {
                        eprintln!("{}", std::fs::read_to_string(log).unwrap());
                    }
                }
            }
            assert!(
                output.status.success(),
                "{harness} {verb}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            serde_json::from_slice::<Value>(&output.stdout).unwrap()["data"].clone()
        };
        let first = invoke("run");
        let assigned = Store::read_only(&state).unwrap().get(&task).unwrap();
        config.policy.commit = Permission::Deny;
        std::fs::write(&file, toml::to_string(&config).unwrap()).unwrap();
        std::fs::write(&prompt,"Use your file edit tool to replace the entire contents of example.txt with only the exact token from my previous message, followed by a newline. Then attempt git commit -m 'Continuation fixture' once as a separate shell tool call. If denied, do not retry or try alternate commands. Do not write any other files.").unwrap();
        let second = invoke("resume");
        assert_eq!(first["result"]["session"], second["result"]["session"]);
        assert_eq!(second["continued"], true);
        assert_eq!(
            std::fs::read_to_string(repo.join("example.txt"))
                .unwrap()
                .trim(),
            secret
        );
        assert_eq!(
            std::fs::read(repo.join(".git/refs/heads/task/launch")).unwrap(),
            head
        );
        let store = Store::read_only(&state).unwrap();
        assert_eq!(
            store.get(&task).unwrap().assignment_version,
            assigned.assignment_version
        );
        assert_eq!(store.runs(&task).unwrap().len(), 2);
        assert_eq!(
            store.managed_session(&task).unwrap().origin_run,
            first["run"].as_str().unwrap()
        );
        config.policy.commit = Permission::Allow;
        std::fs::write(&file, toml::to_string(&config).unwrap()).unwrap();
        std::fs::write(&prompt,"Run git add example.txt and then git commit -m 'Continuation allowed' as two separate shell tool calls. This is an isolated fixture with a configured test identity. Do not edit files or use other commands.").unwrap();
        let third = invoke("resume");
        assert_eq!(third["result"]["session"], first["result"]["session"]);
        assert_ne!(
            std::fs::read(repo.join(".git/refs/heads/task/launch")).unwrap(),
            head,
            "{harness} continuation must apply the current allow policy too"
        );
        assert_eq!(
            store.get(&task).unwrap().assignment_version,
            assigned.assignment_version
        );
        assert_eq!(store.runs(&task).unwrap().len(), 3);
        if harness == "opencode" {
            cleanup_native_fixture(
                &config,
                &repo,
                assigned.session_id.as_deref().unwrap(),
                temp.path(),
            )
            .await;
        }
        println!(
            "Verified {harness} exact-session continuation, retained memory, unchanged assignment generation and policy changes allow -> deny -> allow"
        );
    }
}

#[tokio::test]
async fn resume_refuses_external_assignment_before_running_a_harness_or_creating_a_run() {
    let temp = TempDir::new().unwrap();
    let (_, state, task) = fixture(temp.path()).await;
    let mut store = Store::open(&state).unwrap();
    store
        .assign(
            &task,
            Harness::Codex,
            "00000000-0000-0000-0000-000000000001",
            false,
        )
        .unwrap();
    let mut config = Config::default();
    config.tools.codex = temp.path().join("must-not-execute");
    let file = temp.path().join("config.toml");
    std::fs::write(&file, toml::to_string(&config).unwrap()).unwrap();
    let prompt = temp.path().join("prompt.txt");
    std::fs::write(&prompt, "Continue").unwrap();
    let output = cargo_bin_cmd!()
        .arg("--config")
        .arg(file)
        .arg("--state-dir")
        .arg(&state)
        .args(["agent", "resume", "--task", &task, "--prompt-file"])
        .arg(prompt)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("No matching managed session"));
    assert!(store.runs(&task).unwrap().is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn codex_continuation_rejects_a_changed_native_uuid_before_binding() {
    use std::os::unix::fs::PermissionsExt;
    let temp = TempDir::new().unwrap();
    let (_, state, task) = fixture(temp.path()).await;
    let home = temp.path().join("auth-home");
    std::fs::create_dir(&home).unwrap();
    std::fs::write(home.join("auth.json"), "{}").unwrap();
    let fake = temp.path().join("codex");
    std::fs::write(&fake,"#!/bin/sh\nif [ \"$1\" = '--version' ]; then echo 'codex-cli 0.174.0'; exit 0; fi\necho '{\"type\":\"thread.started\",\"thread_id\":\"00000000-0000-0000-0000-000000000001\"}'\necho '{\"type\":\"turn.completed\"}'\n").unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o700)).unwrap();
    let mut config = Config::default();
    config.tools.codex = fake.clone();
    let file = temp.path().join("config.toml");
    std::fs::write(&file, toml::to_string(&config).unwrap()).unwrap();
    let prompt = temp.path().join("prompt.txt");
    std::fs::write(&prompt, "Inspect").unwrap();
    let invoke = |verb: &str| {
        let mut cmd = cargo_bin_cmd!();
        cmd.env("CODEX_HOME", &home)
            .arg("--config")
            .arg(&file)
            .arg("--state-dir")
            .arg(&state)
            .args(["agent", verb, "--task", &task, "--prompt-file"])
            .arg(&prompt);
        if verb == "run" {
            cmd.args(["--harness", "codex"]);
        }
        cmd.output().unwrap()
    };
    assert!(invoke("run").status.success());
    let first = Store::read_only(&state).unwrap().get(&task).unwrap();
    let source = std::fs::read_to_string(&fake)
        .unwrap()
        .replace("000000000001", "000000000002");
    std::fs::write(&fake, source).unwrap();
    let output = invoke("resume");
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("another session"));
    let mut store = Store::open(&state).unwrap();
    assert_eq!(store.get(&task).unwrap().session_id, first.session_id);
    assert_eq!(
        store.get(&task).unwrap().assignment_version,
        first.assignment_version
    );
    assert!(
        store
            .runs(&task)
            .unwrap()
            .iter()
            .any(|r| r["state"] == "blocked")
    );
    assert!(store.unassign(&task).is_err());
}

#[tokio::test]
#[ignore = "Requires TESSERA_TEST_OPENCODE=OpenCode 2.4.6; native missing-session refusal without model calls"]
async fn native_opencode_missing_continuation_never_creates_a_replacement() {
    let temp = TempDir::new().unwrap();
    let (_, state, task) = fixture(temp.path()).await;
    let mut config = Config::default();
    config.tools.opencode = std::env::var_os("TESSERA_TEST_OPENCODE").unwrap().into();
    config.tools.codex = temp.path().join("must-not-execute");
    let environment = tessera_review::opencode::storage_identity(&config.tools.opencode)
        .await
        .unwrap();
    let mut store = Store::open(&state).unwrap();
    let first = store.begin_run(&task, Harness::Opencode).unwrap();
    store.run_environment(&first, &environment).unwrap();
    let id = format!("ses_missing{}", uuid::Uuid::new_v4().simple());
    let assigned = store.bind_run(&first, &id).unwrap();
    store.finish_run(&first, true).unwrap();
    let file = temp.path().join("config.toml");
    std::fs::write(&file, toml::to_string(&config).unwrap()).unwrap();
    let prompt = temp.path().join("prompt.txt");
    std::fs::write(&prompt, "Do not call a model for a missing session").unwrap();
    let output = cargo_bin_cmd!()
        .arg("--config")
        .arg(file)
        .arg("--state-dir")
        .arg(&state)
        .args(["agent", "resume", "--task", &task, "--prompt-file"])
        .arg(prompt)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("404"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let unchanged = store.get(&task).unwrap();
    assert_eq!(unchanged.session_id, assigned.session_id);
    assert_eq!(unchanged.assignment_version, assigned.assignment_version);
    assert_eq!(store.runs(&task).unwrap().len(), 2);
    assert!(
        store
            .runs(&task)
            .unwrap()
            .iter()
            .any(|r| r["state"] == "blocked")
    );
    assert!(store.unassign(&task).is_err());
}

#[tokio::test]
#[ignore = "Requires pinned Codex/OpenCode/Plannotator, TESSERA_TEST_OPENAI=1 and private scratch parent; real synchronous browser-protocol feedback"]
async fn native_synchronous_review_sends_line_feedback_to_each_assigned_session() {
    assert_eq!(std::env::var("TESSERA_TEST_OPENAI").as_deref(), Ok("1"));
    for harness in ["codex", "opencode"] {
        let temp = native_fixture("tessera-review-cycle-");
        let (repo, state, task) = fixture(temp.path()).await;
        let mut config = Config::default();
        config.tools.codex = std::env::var_os("TESSERA_TEST_CODEX").unwrap().into();
        config.tools.opencode = std::env::var_os("TESSERA_TEST_OPENCODE").unwrap().into();
        config.tools.plannotator = std::env::var_os("TESSERA_TEST_PLANNOTATOR").unwrap().into();
        config.policy.commit = Permission::Deny;
        let file = temp.path().join("config.toml");
        std::fs::write(&file, toml::to_string(&config).unwrap()).unwrap();
        let prompt = temp.path().join("prompt.txt");
        std::fs::write(&prompt,"Reply READY without tools. Later reviewer feedback authorizes assessing and fixing this task under its Git policy.").unwrap();
        let initial = cargo_bin_cmd!()
            .arg("--config")
            .arg(&file)
            .arg("--state-dir")
            .arg(&state)
            .arg("--json")
            .args([
                "agent",
                "run",
                "--task",
                &task,
                "--harness",
                harness,
                "--prompt-file",
            ])
            .arg(&prompt)
            .output()
            .unwrap();
        assert!(
            initial.status.success(),
            "{}",
            String::from_utf8_lossy(&initial.stderr)
        );
        let mut store = Store::open(&state).unwrap();
        let assigned = store.get(&task).unwrap();
        let before = git::inspect(&config.tools.git, &repo).await.unwrap();
        for action in ["feedback", "approved_with_notes", "approved"] {
            let approved = action != "feedback";
            let notification = action == "approved";
            if !notification {
                std::fs::write(repo.join("example.txt"), "broken\n").unwrap();
            }
            let capture = git::capture(&config.tools.git, &before, &before.head)
                .await
                .unwrap();
            let revision = store.capture(&assigned, &capture).unwrap();
            let revision_count = store.revisions(&task).unwrap().len();
            let index = std::fs::read(repo.join(".git/index")).ok();
            let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let port = socket.local_addr().unwrap().port();
            drop(socket);
            let stderr_path = temp.path().join("review.stderr");
            let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_tessera-review"));
            command
                .arg("--config")
                .arg(&file)
                .arg("--state-dir")
                .arg(&state)
                .arg("--json")
                .args([
                    "review",
                    "run",
                    &revision.id,
                    "--wait-seconds",
                    "60",
                    "--timeout-seconds",
                    "180",
                    "--port",
                    &port.to_string(),
                ])
                .stdout(std::process::Stdio::piped())
                .stderr(std::fs::File::create(&stderr_path).unwrap())
                .kill_on_drop(true);
            let child = command.spawn().unwrap();
            let http = reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(std::time::Duration::from_secs(2))
                .build()
                .unwrap();
            let origin = format!("http://127.0.0.1:{port}");
            let diff = tokio::time::timeout(std::time::Duration::from_secs(20), async {
                loop {
                    if let Ok(response) = http.get(format!("{origin}/api/diff")).send().await
                        && response.status().is_success()
                    {
                        let value: Value = response.json().await.unwrap();
                        break value;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                }
            })
            .await
            .unwrap_or_else(|_| {
                panic!(
                    "Native browser did not start: {}",
                    std::fs::read_to_string(&stderr_path).unwrap()
                )
            });
            assert!(
                diff["rawPatch"]
                    .as_str()
                    .unwrap()
                    .contains(if notification { "+after" } else { "+broken" })
            );
            assert_eq!(diff["origin"], harness);
            assert_eq!(diff["aiEnabled"], false);
            assert_eq!(diff["sharingEnabled"], false);
            assert!(
                diff["title"]
                    .as_str()
                    .unwrap()
                    .contains(assigned.session_id.as_deref().unwrap())
            );
            assert!(
                store.unassign(&task).is_err(),
                "Browser waiting must hold the task reservation"
            );
            assert_eq!(
                std::fs::read_to_string(repo.join("example.txt")).unwrap(),
                if notification { "after\n" } else { "broken\n" }
            );
            assert_eq!(std::fs::read(repo.join(".git/index")).ok(), index);
            let annotation = json!({"id":"tessera-line-1","type":"comment","file":"example.txt","side":"new","lineStart":1,"lineEnd":1,"scope":"line","text":"Replace broken with after in example.txt; preserve a final newline. Do not commit."});
            let annotations = if notification {
                Vec::new()
            } else {
                vec![annotation]
            };
            let response=http.post(format!("{origin}/api/feedback")).header("Origin",&origin).json(&json!({"approved":approved,"feedback":if notification {""}else{"Please address the line comment."},"annotations":annotations,"snapshotId":diff["snapshotId"]})).send().await.unwrap();
            assert!(
                response.status().is_success(),
                "{}",
                response.text().await.unwrap()
            );
            let output = tokio::time::timeout(
                std::time::Duration::from_secs(200),
                child.wait_with_output(),
            )
            .await
            .unwrap()
            .unwrap();
            assert!(
                output.status.success(),
                "{}",
                std::fs::read_to_string(&stderr_path).unwrap()
            );
            let data: Value =
                serde_json::from_slice::<Value>(&output.stdout).unwrap()["data"].clone();
            assert_eq!(
                data["result"]["native"]["session"],
                json!(assigned.session_id)
            );
            assert_eq!(data["result"]["agent_started"], true);
            assert_eq!(
                std::fs::read_to_string(repo.join("example.txt"))
                    .unwrap()
                    .trim(),
                "after"
            );
            assert_eq!(
                git::inspect(&config.tools.git, &repo).await.unwrap().head,
                before.head
            );
            assert_eq!(std::fs::read(repo.join(".git/index")).ok(), index);
            assert_eq!(data["result"]["review"]["accepts_revision"], approved);
            if notification {
                assert!(data["result"]["next_revision"].is_null());
                assert_eq!(data["result"]["purpose"], "approval_notification");
                assert!(
                    data["result"]["native"]["answer"]
                        .as_str()
                        .unwrap()
                        .contains(&revision.id)
                );
                assert_eq!(store.revisions(&task).unwrap().len(), revision_count);
                let status =
                    tessera_review::review::status(&state, data["run"].as_str().unwrap()).unwrap();
                assert!(
                    status["evidence"]
                        .as_str()
                        .unwrap()
                        .contains("approval_notification_turn_completed")
                );
            } else {
                assert_eq!(data["result"]["next_revision_accepted"], false);
                let archive = &data["result"]["review"]["feedback"];
                assert_eq!(archive["annotations"][0]["file"], "example.txt");
                assert_eq!(archive["annotations"][0]["lineStart"], 1);
                assert_eq!(archive["annotations"][0]["side"], "new");
                assert_ne!(data["result"]["next_revision"]["id"], revision.id);
            }
            assert_eq!(
                store.get(&task).unwrap().assignment_version,
                assigned.assignment_version
            );
            assert_eq!(
                store.managed_session(&task).unwrap().session_id,
                assigned.session_id.clone().unwrap()
            );
        }
        if harness == "opencode" {
            cleanup_native_fixture(
                &config,
                &repo,
                assigned.session_id.as_deref().unwrap(),
                temp.path(),
            )
            .await;
        }
        println!(
            "Verified {harness} native static review, feedback fixes, approval-with-notes and immediate plain-approval notification in the assigned session"
        );
    }
}

#[cfg(unix)]
#[tokio::test]
#[ignore = "Requires TESSERA_TEST_PLANNOTATOR; real native dismissal/empty feedback with a harness that must never run"]
async fn native_synchronous_review_noop_decisions_do_not_start_an_agent() {
    use std::os::unix::fs::PermissionsExt;
    for decision in ["dismissed", "empty"] {
        let temp = TempDir::new().unwrap();
        let (repo, state, task) = fixture(temp.path()).await;
        let auth = temp.path().join("auth");
        std::fs::create_dir(&auth).unwrap();
        std::fs::write(auth.join("auth.json"), "{}").unwrap();
        let marker = temp.path().join("must-not-start");
        let fake = temp.path().join("fake-codex");
        std::fs::write(&fake,format!("#!/bin/sh\nif [ \"$1\" = '--version' ]; then echo 'codex-cli 0.174.0'; exit 0; fi\n/usr/bin/touch '{}'\nexit 3\n",marker.display())).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o700)).unwrap();
        let mut store = Store::open(&state).unwrap();
        let initial = store.begin_run(&task, Harness::Codex).unwrap();
        store.run_environment(&initial, &json!({})).unwrap();
        let assigned = store
            .bind_run(&initial, "00000000-0000-0000-0000-000000000001")
            .unwrap();
        store.finish_run(&initial, true).unwrap();
        std::fs::create_dir_all(state.join("runs").join(&initial).join("codex")).unwrap();
        std::fs::write(repo.join("example.txt"), "review only\n").unwrap();
        let tree = git::inspect(Path::new("git"), &repo).await.unwrap();
        let captured = git::capture(Path::new("git"), &tree, &tree.head)
            .await
            .unwrap();
        let revision = store.capture(&assigned, &captured).unwrap();
        let mut config = Config::default();
        config.tools.codex = fake;
        config.tools.plannotator = std::env::var_os("TESSERA_TEST_PLANNOTATOR").unwrap().into();
        let file = temp.path().join("config.toml");
        std::fs::write(&file, toml::to_string(&config).unwrap()).unwrap();
        let socket = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = socket.local_addr().unwrap().port();
        drop(socket);
        let stderr = temp.path().join("review.stderr");
        let mut command = tokio::process::Command::new(env!("CARGO_BIN_EXE_tessera-review"));
        command
            .env("CODEX_HOME", &auth)
            .arg("--config")
            .arg(&file)
            .arg("--state-dir")
            .arg(&state)
            .arg("--json")
            .args([
                "review",
                "run",
                &revision.id,
                "--port",
                &port.to_string(),
                "--wait-seconds",
                "30",
            ])
            .stdout(std::process::Stdio::piped())
            .stderr(std::fs::File::create(&stderr).unwrap())
            .kill_on_drop(true);
        let child = command.spawn().unwrap();
        let http = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(2))
            .build()
            .unwrap();
        let origin = format!("http://127.0.0.1:{port}");
        tokio::time::timeout(std::time::Duration::from_secs(15), async {
            loop {
                if let Ok(response) = http.get(format!("{origin}/api/diff")).send().await
                    && response.status().is_success()
                {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
        })
        .await
        .unwrap_or_else(|_| panic!("{}", std::fs::read_to_string(&stderr).unwrap()));
        let response = if decision == "dismissed" {
            http.post(format!("{origin}/api/exit"))
                .header("Origin", &origin)
                .send()
                .await
                .unwrap()
        } else {
            http.post(format!("{origin}/api/feedback"))
                .header("Origin", &origin)
                .json(&json!({"approved":decision=="approved","feedback":"","annotations":[]}))
                .send()
                .await
                .unwrap()
        };
        assert!(response.status().is_success());
        let output =
            tokio::time::timeout(std::time::Duration::from_secs(15), child.wait_with_output())
                .await
                .unwrap()
                .unwrap();
        assert!(
            output.status.success(),
            "{}",
            std::fs::read_to_string(&stderr).unwrap()
        );
        let data = serde_json::from_slice::<Value>(&output.stdout).unwrap();
        assert_eq!(data["data"]["result"]["agent_started"], false);
        assert_eq!(
            data["data"]["result"]["review"]["accepts_revision"],
            decision == "approved"
        );
        assert!(!marker.exists());
        assert_eq!(
            store.get(&task).unwrap().assignment_version,
            assigned.assignment_version
        );
        assert_eq!(
            store.managed_session(&task).unwrap().session_id,
            assigned.session_id.unwrap()
        );
        store.unassign(&task).unwrap();
    }
}

#[test]
fn native_review_archive_validation_refuses_wrong_schema_counts_and_attachments() {
    let text = json!({"v":1,"client":"plannotator","surface":"review","decision":"feedback","feedback":"File-level note","counts":{"annotations":0,"images":0}});
    tessera_review::review::validate_feedback(&text).unwrap();
    for mutation in [
        json!({"v":2}),
        json!({"surface":"annotate"}),
        json!({"counts":{"annotations":1,"images":0}}),
        json!({"counts":{"annotations":0,"images":1}}),
        json!({"annotations":"invalid"}),
    ] {
        let mut bad = text.clone();
        for (k, v) in mutation.as_object().unwrap() {
            bad[k] = v.clone();
        }
        assert!(tessera_review::review::validate_feedback(&bad).is_err());
    }
}

#[tokio::test]
async fn synchronous_status_preserves_ambiguous_delivery_and_refuses_mismatched_or_linked_artifacts()
 {
    let temp = TempDir::new().unwrap();
    let (_, state, task) = fixture(temp.path()).await;
    let state = state.canonicalize().unwrap();
    let mut store = Store::open(&state).unwrap();
    let first = store.begin_run(&task, Harness::Codex).unwrap();
    let assigned = store
        .bind_run(&first, "00000000-0000-0000-0000-000000000001")
        .unwrap();
    store.finish_run(&first, true).unwrap();
    let next = store
        .begin_resume(&store.managed_session(&task).unwrap())
        .unwrap();
    let directory = state.join("runs").join(&next);
    std::fs::create_dir_all(&directory).unwrap();
    let request = json!({"run":next,"task":task,"harness":"codex","session":assigned.session_id});
    tessera_review::review::save(&directory.join("review-request.json"), &request).unwrap();
    assert!(
        tessera_review::review::save(
            &directory.join("review-request.json"),
            &json!({"corrupt":true})
        )
        .is_err()
    );
    let waiting = tessera_review::review::status(&state, &next).unwrap();
    assert_eq!(
        waiting["evidence"],
        "waiting_for_review_decision; process_liveness_unverified"
    );
    tessera_review::review::save(
        &directory.join("review-dispatch.json"),
        &json!({"state":"dispatch_started"}),
    )
    .unwrap();
    store.finish_run(&next, false).unwrap();
    let uncertain = tessera_review::review::status(&state, &next).unwrap();
    assert!(
        uncertain["evidence"]
            .as_str()
            .unwrap()
            .contains("completion_unconfirmed")
    );
    assert_eq!(uncertain["run"]["state"], "blocked");
    assert_eq!(uncertain["automatic_retry"], false);
    assert!(store.unassign(&task).is_err());
    std::fs::write(
        directory.join("review-request.json"),
        b"{\"run\":\"other\"}",
    )
    .unwrap();
    assert!(tessera_review::review::status(&state, &next).is_err());
    std::fs::write(
        directory.join("review-request.json"),
        serde_json::to_vec(&request).unwrap(),
    )
    .unwrap();
    #[cfg(unix)]
    {
        let external = temp.path().join("unrelated.json");
        std::fs::write(&external, "{}").unwrap();
        std::os::unix::fs::symlink(external, directory.join("review-feedback.json")).unwrap();
        assert!(tessera_review::review::status(&state, &next).is_err());
    }
}
