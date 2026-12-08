use anyhow::{Context, Result, bail};
use std::{ffi::OsString, path::Path, process::Output, time::Duration};
use tokio::process::Command;

pub async fn run(executable: &Path, args: &[OsString], cwd: Option<&Path>) -> Result<Output> {
    run_env(executable, args, cwd, &[]).await
}

pub async fn run_env(
    executable: &Path,
    args: &[OsString],
    cwd: Option<&Path>,
    env: &[(OsString, OsString)],
) -> Result<Output> {
    run_env_clear(executable, args, cwd, env, &[]).await
}

pub async fn run_env_clear(
    executable: &Path,
    args: &[OsString],
    cwd: Option<&Path>,
    env: &[(OsString, OsString)],
    clear: &[&str],
) -> Result<Output> {
    let mut command = Command::new(executable);
    command
        .args(args)
        .kill_on_drop(true)
        .stdin(std::process::Stdio::null())
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_NAMESPACE")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0");
    for key in clear {
        command.env_remove(key);
    }
    command.envs(env.iter().cloned());
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    match tokio::time::timeout(Duration::from_secs(15), command.output()).await {
        Ok(output) => output.with_context(|| format!("Cannot execute {}", executable.display())),
        Err(_) => bail!("{} timed out after 15 seconds", executable.display()),
    }
}

pub fn resolve_executable(executable: &Path) -> Result<std::path::PathBuf> {
    if executable.is_absolute() {
        return executable
            .canonicalize()
            .context("Cannot resolve executable");
    }
    std::env::var_os("PATH")
        .into_iter()
        .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
        .map(|dir| dir.join(executable))
        .find(|path| path.is_file())
        .context("Cannot find executable on PATH")?
        .canonicalize()
        .context("Cannot resolve executable")
}
