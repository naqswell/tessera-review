//! Scoped native PreToolUse gate. This is not an OS authority boundary.
use crate::{
    config::{Config, Permission},
    git, policy,
    store::{Harness, Store},
};
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub task: String,
    pub run: String,
    pub state_dir: PathBuf,
    pub config: Config,
}

pub async fn check(binding: &Path, input: &Value) -> Result<()> {
    let binding: Binding = serde_json::from_slice(&std::fs::read(binding)?)?;
    let session = input["session_id"]
        .as_str()
        .context("Hook has no session ID")?;
    let store = Store::read_only(&binding.state_dir)?;
    store.check_run(&binding.run, &binding.task, Harness::Codex, session)?;
    let task = store.get(&binding.task)?;
    if std::fs::canonicalize(
        input["cwd"]
            .as_str()
            .context("Hook has no working directory")?,
    )? != task.worktree
    {
        bail!("Hook belongs to another worktree");
    }
    let current = git::inspect(&binding.config.tools.git, &task.worktree).await?;
    if current.path != task.worktree
        || current.branch != task.branch
        || current.common_dir != task.common_dir
    {
        bail!("Task worktree or branch changed");
    }
    if input["hook_event_name"] != "PreToolUse" {
        bail!("Unsupported hook event");
    }
    match input["tool_name"].as_str().context("Missing tool name")? {
        "Bash" | "exec_command" | "shell" | "shell_command" => {
            let args = &input["tool_input"];
            if let Some(cwd) = args["workdir"].as_str().or(args["cwd"].as_str())
                && std::fs::canonicalize(cwd)? != task.worktree
            {
                bail!("Shell working directory changed");
            }
            let command = args["command"]
                .as_str()
                .or(args["cmd"].as_str())
                .context("Unsupported shell input")?;
            check_command(&binding.config, command)
        }
        "apply_patch" => {
            let patch = input["tool_input"]["command"]
                .as_str()
                .context("Unsupported patch input")?;
            let mut paths = 0;
            for line in patch.lines() {
                for prefix in [
                    "*** Add File: ",
                    "*** Update File: ",
                    "*** Delete File: ",
                    "*** Move to: ",
                ] {
                    if let Some(path) = line.strip_prefix(prefix) {
                        check_edit(&task.worktree, Path::new(path))?;
                        paths += 1;
                    }
                }
            }
            if paths == 0 {
                bail!("Patch has no recognized file paths");
            }
            Ok(())
        }
        "update_plan" | "view_image" => Ok(()),
        _ => bail!("Tool is outside the validated task guard surface"),
    }
}

pub fn check_command(config: &Config, command: &str) -> Result<()> {
    // shlex handles argv quoting only. Reject shell syntax and expansion first;
    // never try to interpret a compound shell program as a safe Git argv.
    if command.contains([
        '\n', '\r', '\0', ';', '&', '|', '`', '$', '>', '<', '(', ')',
    ]) {
        bail!("Compound shell programs and expansion are outside the supported command surface");
    }
    let argv = shlex::split(command)
        .filter(|v| !v.is_empty())
        .context("Invalid shell argv")?;
    let first = &argv[0];
    let git_name = Path::new(first).file_name().and_then(|s| s.to_str()) == Some("git")
        || policy::git_names(config).contains(first);
    if !git_name {
        return Ok(());
    }
    let operation = argv.get(1).context("Git command has no operation")?;
    if [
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
    ]
    .contains(&operation.as_str())
    {
        return Ok(());
    }
    for (args, permission) in policy::operations(config) {
        if argv[1..]
            .iter()
            .map(String::as_str)
            .take(args.len())
            .eq(args.iter().copied())
        {
            if permission == Permission::Allow {
                return Ok(());
            }
            bail!(
                "Git operation is denied or requires approval unavailable in this foreground runner"
            );
        }
    }
    bail!("Unknown Git operation or global-option form");
}

fn check_edit(root: &Path, target: &Path) -> Result<()> {
    let target = if target.is_absolute() {
        target.to_path_buf()
    } else {
        root.join(target)
    };
    if target.components().any(|c| {
        matches!(c, std::path::Component::ParentDir) || c.as_os_str().eq_ignore_ascii_case(".git")
    }) || !target.starts_with(root)
    {
        bail!("Patch targets external paths or Git metadata");
    }
    let mut ancestor = target.as_path();
    loop {
        match std::fs::symlink_metadata(ancestor) {
            Ok(_) => break,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                ancestor = ancestor.parent().context("Cannot resolve patch ancestor")?
            }
            Err(error) => return Err(error.into()),
        }
    }
    let actual = ancestor.canonicalize()?;
    if !actual.starts_with(root)
        || actual
            .components()
            .any(|c| c.as_os_str().eq_ignore_ascii_case(".git"))
    {
        bail!("Patch ancestor escapes task worktree");
    }
    Ok(())
}

pub fn command(executable: &Path, binding: &Path) -> Result<String> {
    let quote = |p: &Path| -> Result<String> {
        let value = p.to_str().context("Non-UTF-8 hook paths are unsupported")?;
        Ok(format!("'{}'", value.replace('\'', "'\\''")))
    };
    Ok(format!(
        "{} guard codex --binding {}",
        quote(executable)?,
        quote(binding)?
    ))
}
