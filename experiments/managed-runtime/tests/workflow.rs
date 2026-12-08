use assert_cmd::cargo::cargo_bin_cmd;
use serde_json::Value;
use std::{fs, path::Path, process::Command};
use tempfile::TempDir;

fn git(repo: &Path, args: &[&str]) -> Vec<u8> {
    let result = Command::new("git")
        .args(args)
        .current_dir(repo)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    result.stdout
}

fn repo() -> TempDir {
    let directory = TempDir::new().unwrap();
    git(directory.path(), &["init", "-b", "main"]);
    git(directory.path(), &["config", "user.name", "Tessera Test"]);
    git(
        directory.path(),
        &["config", "user.email", "test@example.invalid"],
    );
    git(directory.path(), &["config", "commit.gpgsign", "false"]);
    fs::write(directory.path().join("tracked.txt"), "original\n").unwrap();
    fs::write(directory.path().join(".gitignore"), "ignored.txt\n").unwrap();
    git(directory.path(), &["add", "."]);
    git(directory.path(), &["commit", "-m", "Initial"]);
    git(directory.path(), &["switch", "-c", "task/example"]);
    directory
}

fn cli(state: &Path, args: &[&str]) -> Value {
    let config = state.join("config.toml");
    if !config.exists() {
        fs::write(&config, "").unwrap();
    }
    let result = cargo_bin_cmd!()
        .arg("--state-dir")
        .arg(state)
        .arg("--config")
        .arg(config)
        .arg("--json")
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let value: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(value["schema_version"], 1);
    value["data"].clone()
}

fn create(state: &Path, repo: &Path) -> String {
    cli(
        state,
        &[
            "task",
            "create",
            "--name",
            "Example",
            "--base",
            "main",
            "--repo",
            repo.to_str().unwrap(),
        ],
    )["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn revisions_preserve_index_and_contents_and_include_untracked_files() {
    let repo = repo();
    let state = TempDir::new().unwrap();
    let id = create(state.path(), repo.path());
    fs::write(repo.path().join("tracked.txt"), "staged\n").unwrap();
    git(repo.path(), &["add", "tracked.txt"]);
    fs::write(repo.path().join("tracked.txt"), "working\n").unwrap();
    fs::write(repo.path().join("new file.txt"), "new content\n").unwrap();
    fs::write(repo.path().join("ignored.txt"), "private\n").unwrap();
    let index_before = fs::read(repo.path().join(".git/index")).unwrap();
    let head_before = git(repo.path(), &["rev-parse", "HEAD"]);
    let status_before = git(repo.path(), &["status", "--porcelain=v2", "-z"]);
    let revision = cli(state.path(), &["review", "capture", "--task", &id]);
    assert_eq!(revision["untracked_count"], 1);
    let retained = cli(state.path(), &["review", "list", "--task", &id]);
    assert_eq!(retained.as_array().unwrap().len(), 1);
    assert_eq!(retained[0]["id"], revision["id"]);
    let output = state.path().join("review.patch");
    cli(
        state.path(),
        &[
            "review",
            "export",
            revision["id"].as_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
        ],
    );
    let patch = fs::read_to_string(&output).unwrap();
    assert!(patch.contains("+working"));
    assert!(patch.contains("+new content"));
    assert!(!patch.contains("private"));
    assert_eq!(
        fs::read(repo.path().join(".git/index")).unwrap(),
        index_before
    );
    assert_eq!(git(repo.path(), &["rev-parse", "HEAD"]), head_before);
    assert_eq!(
        git(repo.path(), &["status", "--porcelain=v2", "-z"]),
        status_before
    );
    assert_eq!(
        fs::read_to_string(repo.path().join("tracked.txt")).unwrap(),
        "working\n"
    );
    // The stored revision stays unchanged after subsequent worktree edits.
    fs::write(repo.path().join("tracked.txt"), "later\n").unwrap();
    let export = state.path().join("again.patch");
    cli(
        state.path(),
        &[
            "review",
            "export",
            revision["id"].as_str().unwrap(),
            "--output",
            export.to_str().unwrap(),
        ],
    );
    assert_eq!(fs::read(output).unwrap(), fs::read(export).unwrap());
}

#[test]
fn ownership_lifecycle_and_explicit_reassignment() {
    let repo = repo();
    let state = TempDir::new().unwrap();
    let id = create(state.path(), repo.path());
    cargo_bin_cmd!()
        .arg("--state-dir")
        .arg(state.path())
        .args([
            "task",
            "create",
            "--name",
            "Duplicate",
            "--base",
            "main",
            "--repo",
        ])
        .arg(repo.path())
        .assert()
        .failure();
    let assigned = cli(
        state.path(),
        &[
            "task",
            "assign",
            &id,
            "--harness",
            "codex",
            "--session",
            "session-a",
        ],
    );
    assert_eq!(assigned["assignment_version"], 1);
    cargo_bin_cmd!()
        .arg("--state-dir")
        .arg(state.path())
        .args([
            "task",
            "assign",
            &id,
            "--harness",
            "opencode",
            "--session",
            "session-b",
        ])
        .assert()
        .failure();
    let replaced = cli(
        state.path(),
        &[
            "task",
            "assign",
            &id,
            "--harness",
            "opencode",
            "--session",
            "session-b",
            "--replace",
        ],
    );
    assert_eq!(replaced["assignment_version"], 2);
    assert_eq!(replaced["session_id"], "session-b");
    assert_eq!(
        cli(state.path(), &["task", "complete", &id])["state"],
        "completed"
    );
    cargo_bin_cmd!()
        .arg("--state-dir")
        .arg(state.path())
        .args(["review", "capture", "--task", &id])
        .assert()
        .failure();
    assert_eq!(
        cli(state.path(), &["task", "resume", &id])["state"],
        "active"
    );
    assert_eq!(
        cli(state.path(), &["task", "list"])
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn config_rejects_unknown_policy_and_never_overwrites_files() {
    let state = TempDir::new().unwrap();
    let path = state.path().join("bad.toml");
    fs::write(&path, "[policy]\npush = 'alow'\n").unwrap();
    cargo_bin_cmd!()
        .arg("--config")
        .arg(&path)
        .args(["config", "show"])
        .assert()
        .failure();
    fs::write(&path, "[policy]\ncommmit = 'allow'\n").unwrap();
    cargo_bin_cmd!()
        .arg("--config")
        .arg(&path)
        .args(["config", "show"])
        .assert()
        .failure();
    let config = state.path().join("config.toml");
    fs::write(&config, "").unwrap();
    cargo_bin_cmd!()
        .arg("--config")
        .arg(&config)
        .args(["config", "init", "--output"])
        .arg(&config)
        .assert()
        .failure();
    assert_eq!(fs::read_to_string(config).unwrap(), "");
}

#[test]
fn rejects_newer_registry_schema_without_downgrading_it() {
    let state = TempDir::new().unwrap();
    let db = rusqlite::Connection::open(state.path().join("registry.sqlite3")).unwrap();
    db.pragma_update(None, "user_version", 99).unwrap();
    cargo_bin_cmd!()
        .arg("--state-dir")
        .arg(state.path())
        .args(["task", "list"])
        .assert()
        .failure();
    assert_eq!(
        db.pragma_query_value(None, "user_version", |row| row.get::<_, u32>(0))
            .unwrap(),
        99
    );
}

#[test]
fn rejects_detached_head_and_preserves_pinned_base() {
    let repo = repo();
    let state = TempDir::new().unwrap();
    let id = create(state.path(), repo.path());
    let base = cli(state.path(), &["task", "show", &id])["base_oid"].clone();
    fs::write(repo.path().join("tracked.txt"), "committed\n").unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-m", "Task progress"]);
    assert_eq!(
        cli(state.path(), &["review", "capture", "--task", &id])["base_oid"],
        base
    );
    git(repo.path(), &["checkout", "--detach"]);
    cargo_bin_cmd!()
        .arg("--state-dir")
        .arg(state.path())
        .args(["review", "capture", "--task", &id])
        .assert()
        .failure();
}

#[test]
fn linked_worktrees_have_independent_tasks_and_shared_repository_identity() {
    let repo = repo();
    let state = TempDir::new().unwrap();
    let worktrees = TempDir::new().unwrap();
    let linked = worktrees.path().join("second worktree");
    git(
        repo.path(),
        &[
            "worktree",
            "add",
            "-b",
            "task/second",
            linked.to_str().unwrap(),
            "main",
        ],
    );
    let first = create(state.path(), repo.path());
    let second = create(state.path(), &linked);
    let first = cli(state.path(), &["task", "show", &first]);
    let second = cli(state.path(), &["task", "show", &second]);
    assert_ne!(first["worktree"], second["worktree"]);
    assert_eq!(first["common_dir"], second["common_dir"]);
    fs::write(linked.join("tracked.txt"), "linked changes\n").unwrap();
    let index = git(
        &linked,
        &["rev-parse", "--path-format=absolute", "--git-path", "index"],
    );
    let index = std::path::PathBuf::from(String::from_utf8(index).unwrap().trim());
    let before = fs::read(&index).unwrap();
    cli(
        state.path(),
        &[
            "review",
            "capture",
            "--task",
            second["id"].as_str().unwrap(),
        ],
    );
    assert_eq!(fs::read(index).unwrap(), before);
    assert_eq!(
        fs::read_to_string(repo.path().join("tracked.txt")).unwrap(),
        "original\n"
    );
}

#[cfg(unix)]
#[test]
fn doctor_only_probes_versions_and_does_not_create_registry() {
    use std::os::unix::fs::PermissionsExt;
    let directory = TempDir::new().unwrap();
    let tool = directory.path().join("tool with spaces");
    fs::write(
        &tool,
        "#!/bin/sh\n[ \"$1\" = --version ] || exit 7\nprintf 'test-tool 1.0\\n'\n",
    )
    .unwrap();
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o700)).unwrap();
    let mut config = tessera_review::config::Config::default();
    config.tools.git = tool.clone();
    config.tools.plannotator = tool.clone();
    config.tools.codex = tool.clone();
    config.tools.opencode = tool;
    let config_path = directory.path().join("config.toml");
    fs::write(&config_path, toml::to_string(&config).unwrap()).unwrap();
    let state = directory.path().join("state");
    let output = cargo_bin_cmd!()
        .arg("--config")
        .arg(&config_path)
        .arg("--state-dir")
        .arg(&state)
        .args(["--json", "doctor"])
        .assert()
        .failure()
        .get_output()
        .stdout
        .clone();
    let report: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(report["data"]["tools_ready"], true);
    assert_eq!(report["data"]["compatibility_ready"], false);
    assert_eq!(report["data"]["agent_launch_ready"], false);
    assert!(!state.exists());
}

#[test]
fn capture_normalizes_git_presentation_and_preserves_binary_patch_bytes() {
    let repo = repo();
    let state = TempDir::new().unwrap();
    git(repo.path(), &["config", "color.ui", "always"]);
    git(repo.path(), &["config", "diff.noprefix", "true"]);
    let id = create(state.path(), repo.path());
    fs::write(repo.path().join("tracked.txt"), "changed\n").unwrap();
    fs::write(repo.path().join("binary.dat"), [0, 1, 255, 3]).unwrap();
    fs::write(repo.path().join("empty.txt"), "").unwrap();
    let revision = cli(state.path(), &["review", "capture", "--task", &id]);
    let output = state.path().join("review.patch");
    cli(
        state.path(),
        &[
            "review",
            "export",
            revision["id"].as_str().unwrap(),
            "--output",
            output.to_str().unwrap(),
        ],
    );
    let patch = fs::read_to_string(&output).unwrap();
    assert!(patch.contains("diff --git a/tracked.txt b/tracked.txt"));
    assert!(patch.contains("GIT binary patch"));
    assert!(patch.contains("empty.txt"));
    assert!(!patch.contains('\u{1b}'));
    // Validate the exported patch against a clean copy of its base.
    let clean = TempDir::new().unwrap();
    git(
        clean.path(),
        &["clone", "--quiet", repo.path().to_str().unwrap(), "."],
    );
    git(
        clean.path(),
        &["apply", "--check", output.to_str().unwrap()],
    );
}

#[test]
fn stale_capture_cannot_create_a_revision_after_task_completion() {
    use tessera_review::{git::Worktree, store::Store};
    let repo = repo();
    let state = TempDir::new().unwrap();
    let mut store = Store::open(state.path()).unwrap();
    let oid = String::from_utf8(git(repo.path(), &["rev-parse", "HEAD"]))
        .unwrap()
        .trim()
        .to_owned();
    let worktree = Worktree {
        path: repo.path().canonicalize().unwrap(),
        common_dir: repo.path().join(".git").canonicalize().unwrap(),
        branch: "task/example".into(),
        head: oid.clone(),
    };
    let task = store.create("Example", &worktree, "main", &oid).unwrap();
    store.state(&task.id, "completed").unwrap();
    let capture = tessera_review::git::Capture {
        patch: Vec::new(),
        sha256: String::new(),
        head: oid,
        untracked_count: 0,
    };
    assert!(store.capture(&task, &capture).is_err());
    assert!(store.revisions(&task.id).unwrap().is_empty());
}

#[test]
fn damaged_registry_cannot_inject_git_diff_options() {
    let repo = repo();
    let state = TempDir::new().unwrap();
    let id = create(state.path(), repo.path());
    let unexpected = state.path().join("unexpected.patch");
    let database = rusqlite::Connection::open(state.path().join("registry.sqlite3")).unwrap();
    database
        .execute(
            "UPDATE tasks SET base_oid=?1 WHERE id=?2",
            rusqlite::params![format!("--output={}", unexpected.display()), id],
        )
        .unwrap();
    cargo_bin_cmd!()
        .arg("--state-dir")
        .arg(state.path())
        .args(["review", "capture", "--task", &id])
        .assert()
        .failure();
    assert!(!unexpected.exists());
}
