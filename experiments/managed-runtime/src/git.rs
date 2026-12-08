use crate::process;
use anyhow::{Context, Result, bail};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize)]
pub struct Worktree {
    pub path: PathBuf,
    pub common_dir: PathBuf,
    pub branch: String,
    pub head: String,
}

async fn git(executable: &Path, cwd: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let args: Vec<OsString> = ["-c", "core.fsmonitor=false"]
        .into_iter()
        .chain(args.iter().copied())
        .map(Into::into)
        .collect();
    let output = process::run(executable, &args, Some(cwd)).await?;
    if !output.status.success() {
        bail!(
            "Git command failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(output.stdout)
}

async fn line(executable: &Path, cwd: &Path, args: &[&str]) -> Result<String> {
    let bytes = git(executable, cwd, args).await?;
    let text = String::from_utf8(bytes)
        .context("Git returned a non-UTF-8 path or reference; unsupported by the JSON interface")?;
    Ok(text.strip_suffix('\n').unwrap_or(&text).to_owned())
}

pub async fn inspect(executable: &Path, cwd: &Path) -> Result<Worktree> {
    let path = PathBuf::from(
        line(
            executable,
            cwd,
            &["rev-parse", "--path-format=absolute", "--show-toplevel"],
        )
        .await?,
    );
    let path = path
        .canonicalize()
        .context("Cannot resolve worktree path")?;
    let common_dir = PathBuf::from(
        line(
            executable,
            &path,
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        )
        .await?,
    )
    .canonicalize()
    .context("Cannot resolve Git common directory")?;
    let branch = line(
        executable,
        &path,
        &["symbolic-ref", "--quiet", "--short", "HEAD"],
    )
    .await
    .context("A task requires a branch; detached HEAD is unsupported")?;
    let head = line(
        executable,
        &path,
        &["rev-parse", "--verify", "HEAD^{commit}"],
    )
    .await?;
    Ok(Worktree {
        path,
        common_dir,
        branch,
        head,
    })
}

/// Resolve a selected local/remote branch without fetching or changing refs.
/// A deleted or non-symbolic base is not silently interpreted as another branch.
pub async fn base_branch(executable: &Path, cwd: &Path, reference: &str) -> Result<Option<String>> {
    let full = line(
        executable,
        cwd,
        &[
            "rev-parse",
            "--symbolic-full-name",
            "--verify",
            "--end-of-options",
            reference,
        ],
    )
    .await?;
    if let Some(branch) = full.strip_prefix("refs/heads/") {
        return Ok(Some(branch.to_owned()));
    }
    if let Some(remote) = full.strip_prefix("refs/remotes/") {
        return Ok(remote.split_once('/').map(|(_, branch)| branch.to_owned()));
    }
    Ok(None)
}

pub async fn base(executable: &Path, cwd: &Path, reference: &str) -> Result<String> {
    let commit = line(
        executable,
        cwd,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{reference}^{{commit}}"),
        ],
    )
    .await?;
    line(executable, cwd, &["merge-base", &commit, "HEAD"]).await
}

pub struct Capture {
    pub patch: Vec<u8>,
    pub sha256: String,
    pub head: String,
    pub untracked_count: usize,
}

async fn patch(executable: &Path, cwd: &Path, base: &str) -> Result<(Vec<u8>, usize)> {
    let mut patch = git(
        executable,
        cwd,
        &[
            "diff",
            "--binary",
            "--full-index",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            "--no-color",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            "--submodule=short",
            base,
            "--",
        ],
    )
    .await?;
    let paths = git(
        executable,
        cwd,
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )
    .await?;
    let mut count = 0;
    for path in paths
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
    {
        #[cfg(unix)]
        let path = {
            use std::os::unix::ffi::OsStringExt;
            OsString::from_vec(path.to_vec())
        };
        #[cfg(not(unix))]
        let path = OsString::from(String::from_utf8(path.to_vec()).context("Non-UTF-8 path")?);
        let mut args: Vec<OsString> = [
            "-c",
            "core.fsmonitor=false",
            "diff",
            "--no-index",
            "--binary",
            "--full-index",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            "--",
            "/dev/null",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        args.push(path);
        let output = process::run(executable, &args, Some(cwd)).await?;
        if !matches!(output.status.code(), Some(0 | 1)) {
            bail!(
                "Cannot capture untracked file: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        patch.extend(output.stdout);
        count += 1;
    }
    Ok((patch, count))
}

pub async fn capture(executable: &Path, worktree: &Worktree, base: &str) -> Result<Capture> {
    if !matches!(base.len(), 40 | 64) || !base.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        bail!("Stored comparison base must be a full Git object ID");
    }
    let first = patch(executable, &worktree.path, base).await?;
    let second = patch(executable, &worktree.path, base).await?;
    let after = inspect(executable, &worktree.path).await?;
    if first != second || after.head != worktree.head || after.branch != worktree.branch {
        bail!("Worktree changed during review capture; retry when edits have settled");
    }
    let sha256 = format!("{:x}", Sha256::digest(&first.0));
    Ok(Capture {
        patch: first.0,
        sha256,
        head: after.head,
        untracked_count: first.1,
    })
}
