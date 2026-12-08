//! Task-bound native OpenCode profile artifacts. Preparing files does not launch an agent.
use crate::{
    config::{Config, Permission, Profile},
    git, policy,
    store::{Harness, Store, Task},
};
use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

#[derive(Serialize)]
pub struct Prepared {
    pub config_home: PathBuf,
    pub binding: PathBuf,
    pub plugin: PathBuf,
    pub enforced: bool,
    pub scope: &'static str,
    pub missing_guarantees: Vec<&'static str>,
}

pub async fn prepare(
    config: &Config,
    task: &Task,
    state: &Path,
    executable: &Path,
    output: &Path,
) -> Result<Prepared> {
    if matches!(config.policy.profile, Profile::Strict) {
        bail!("Strict isolation is not implemented; refusing to prepare a baseline");
    }
    if config.policy.protected_branch_write != Permission::Deny {
        bail!("This task guard supports protected_branch_write = deny only");
    }
    if task.state != "active" || task.harness.as_deref() != Some("opencode") {
        bail!("Prepare requires an active task explicitly assigned to OpenCode");
    }
    let session = task
        .session_id
        .as_deref()
        .filter(|id| {
            id.starts_with("ses_")
                && id.len() > 4
                && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
        .context("Task has no valid assigned OpenCode session")?;
    let current = git::inspect(&config.tools.git, &task.worktree).await?;
    if current.path != task.worktree
        || current.branch != task.branch
        || current.common_dir != task.common_dir
    {
        bail!("Task branch or repository identity changed; refusing to prepare a profile");
    }
    // Resolve once, without a shell; a different PATH later must not replace the guard probe.
    let git = crate::process::resolve_executable(&config.tools.git)?;
    let state = state.canonicalize()?;
    let executable = executable.canonicalize()?;
    let output = output
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .canonicalize()?
        .join(
            output
                .file_name()
                .context("Profile must name a new directory")?,
        );
    for path in [&output, &state, &executable, &git] {
        if path.starts_with(&current.path) || path.starts_with(&current.common_dir) {
            bail!(
                "Guard profile, registry, and executables must be outside the task worktree and Git metadata"
            );
        }
    }
    std::fs::create_dir(&output)
        .context("Profile directory must be new; existing profiles are never overwritten")?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&output, std::fs::Permissions::from_mode(0o700))?;
    }
    let output = output.canonicalize()?;
    let plugin = output.join("opencode/tessera-guard");
    std::fs::create_dir_all(&plugin)?;
    let binding = output.join("binding.json");
    let state = json!({"schema_version":1,"active":true,"task":task.id,
        "assignment_version":task.assignment_version,"session":session,"worktree":current.path,
        "common_dir":current.common_dir,"branch":task.branch,"git":git,
        "state_dir":state,"executable":executable});
    std::fs::write(&binding, serde_json::to_vec_pretty(&state)?)?;
    std::fs::write(
        plugin.join("package.json"),
        serde_json::to_vec_pretty(&json!({
            "name":"@tessera/opencode-task-guard","version":env!("CARGO_PKG_VERSION"),
            "type":"module","exports":{".":"./server.js"}
        }))?,
    )?;
    let source = include_str!("opencode_guard.js")
        .replace("__TESSERA_BINDING__", &serde_json::to_string(&binding)?);
    std::fs::write(plugin.join("server.js"), source)?;
    let mut profile: Value =
        serde_json::from_str(&policy::render(config, Harness::Opencode)?.content)?;
    let mut permissions = vec![
        json!({"action":"shell","resource":"*","effect":"ask"}),
        json!({"action":"edit","resource":"*","effect":"ask"}),
    ];
    permissions.extend(
        profile["permissions"]
            .as_array()
            .context("Candidate has no permissions")?
            .clone(),
    );
    profile["permissions"] = json!(permissions);
    // Unknown Git subcommands/global-option forms remain denied. This does not
    // parse scripts or revoke the host user's Git/credential authority.
    let mut policies = Vec::new();
    for name in policy::git_names(config) {
        policies.push(
            json!({"action":"tool.use","resource":format!("shell:{name} *"),"effect":"deny"}),
        );
        for operation in [
            "status",
            "diff",
            "log",
            "show",
            "rev-parse",
            "ls-files",
            "ls-tree",
            "cat-file",
            "check-ignore",
            "add",
        ] {
            policies.push(json!({"action":"tool.use","resource":format!("shell:{name} {operation} *"),"effect":"allow"}));
        }
        for (arguments, permission) in policy::operations(config) {
            let operation = arguments.join(" ");
            if permission != Permission::Deny {
                policies.push(json!({"action":"tool.use","resource":format!("shell:{name} {operation} *"),"effect":"allow"}));
            }
        }
    }
    policies.extend(
        profile["policies"]
            .as_array()
            .context("Candidate has no policies")?
            .clone(),
    );
    policies.extend([
        json!({"action":"tool.use","resource":"external_directory:*","effect":"deny"}),
        json!({"action":"tool.use","resource":"execute:*","effect":"deny"}),
        json!({"action":"tool.use","resource":"subagent:*","effect":"deny"}),
    ]);
    profile["policies"] = json!(policies);
    profile["plugins"] = json!([plugin]);
    std::fs::write(
        output.join("opencode/opencode.json"),
        serde_json::to_vec_pretty(&profile)?,
    )?;
    Ok(Prepared {
        config_home: output,
        binding,
        plugin,
        enforced: false,
        scope: "task_bound_opencode_candidate",
        missing_guarantees: vec![
            "managed task launcher",
            "guard unload or tampering",
            "arbitrary shell/script/API bypasses",
            "cancelling already-running tools",
            "strict isolation",
            "Codex hook enforcement",
        ],
    })
}

/// Shared identity gate for both harness adapters. This checks the live registry,
/// not a launcher snapshot; it does not claim to stop an already-running tool.
pub fn check_assignment(
    state: &Path,
    task: &str,
    harness: Harness,
    session: &str,
    version: i64,
) -> Result<()> {
    let current = Store::read_only(state)?.get(task)?;
    if current.state != "active"
        || current.harness.as_deref() != Some(harness.as_str())
        || current.session_id.as_deref() != Some(session)
        || current.assignment_version != version
    {
        bail!("Task assignment is inactive, replaced, or belongs to another session");
    }
    Ok(())
}
