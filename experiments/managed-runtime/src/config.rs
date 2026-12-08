use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Allow,
    Ask,
    Deny,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Profile {
    Baseline,
    Strict,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    pub profile: Profile,
    pub commit: Permission,
    pub push: Permission,
    pub merge: Permission,
    pub rebase: Permission,
    pub protected_branch_write: Permission,
    pub protected_branches: Vec<String>,
    pub worktree_delete: Permission,
    pub discard: Permission,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            profile: Profile::Baseline,
            commit: Permission::Allow,
            push: Permission::Deny,
            merge: Permission::Deny,
            rebase: Permission::Deny,
            protected_branch_write: Permission::Deny,
            protected_branches: vec!["main".to_owned(), "master".to_owned()],
            worktree_delete: Permission::Deny,
            discard: Permission::Deny,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tools {
    pub git: PathBuf,
    pub plannotator: PathBuf,
    pub codex: PathBuf,
    pub opencode: PathBuf,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            git: "git".into(),
            plannotator: "plannotator".into(),
            codex: "codex".into(),
            opencode: "opencode".into(),
        }
    }
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub tools: Tools,
    pub policy: Policy,
    pub inbox: Inbox,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Inbox {
    /// An explicit upstream data directory; otherwise use the local Tessera state directory.
    pub data_dir: Option<PathBuf>,
}

impl Config {
    pub fn load(explicit: Option<&Path>) -> Result<Self> {
        let path = match explicit {
            Some(path) => path.to_path_buf(),
            None => default_config_path()?,
        };
        if !path.exists() && explicit.is_none() {
            return Ok(Self::default());
        }
        let contents = std::fs::read_to_string(&path)
            .with_context(|| format!("Cannot read configuration {}", path.display()))?;
        let config: Self = toml::from_str(&contents)
            .with_context(|| format!("Invalid configuration {}", path.display()))?;
        for tool in [
            &config.tools.git,
            &config.tools.plannotator,
            &config.tools.codex,
            &config.tools.opencode,
        ] {
            if tool.as_os_str().is_empty() {
                bail!("Tool executable paths cannot be empty");
            }
            if !tool.is_absolute() && tool.components().count() > 1 {
                bail!("Tool paths must be absolute paths or executable names on PATH");
            }
        }
        if config
            .inbox
            .data_dir
            .as_ref()
            .is_some_and(|path| !path.is_absolute())
        {
            bail!("inbox.data_dir must be an absolute path");
        }
        Ok(config)
    }
}

pub fn default_config_path() -> Result<PathBuf> {
    Ok(dirs::config_dir()
        .context("Cannot determine the user configuration directory; pass --config")?
        .join("tessera/review.toml"))
}

pub fn default_state_dir() -> Result<PathBuf> {
    Ok(dirs::data_local_dir()
        .context("Cannot determine the user data directory; pass --state-dir")?
        .join("tessera/review"))
}
