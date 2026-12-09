//! Native Plannotator interoperability and read-only compatibility checks.
pub mod feedback;
pub mod notes;
pub mod turn;
use clap::ValueEnum;
use serde::Serialize;
use std::{path::PathBuf, process::Stdio, time::Duration};

#[derive(Clone, Copy, Debug, Serialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Harness {
    Codex,
    Opencode,
}

#[derive(Clone, Debug)]
pub struct Tools {
    pub git: PathBuf,
    pub plannotator: PathBuf,
    pub codex: PathBuf,
    pub opencode: PathBuf,
}

#[derive(Debug, Serialize)]
pub struct Check {
    pub tool: &'static str,
    pub version: Option<String>,
    pub tested_version: Option<&'static str>,
    pub matches_tested_version: Option<bool>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub selected_harness: Option<Harness>,
    pub versions_match: bool,
    pub scope: &'static str,
    pub checks: Vec<Check>,
}

async fn check(
    tool: &'static str,
    executable: &std::path::Path,
    tested: Option<&'static str>,
) -> Check {
    let mut command = tokio::process::Command::new(executable);
    command
        .arg("--version")
        .stdin(Stdio::null())
        .kill_on_drop(true);
    let (version, error) =
        match tokio::time::timeout(Duration::from_secs(15), command.output()).await {
            Ok(Ok(output)) if output.status.success() => match String::from_utf8(output.stdout) {
                Ok(text) if !text.trim().is_empty() => (Some(text.trim().to_owned()), None),
                _ => (
                    None,
                    Some("Version probe returned no UTF-8 version".to_owned()),
                ),
            },
            Ok(Ok(output)) => (
                None,
                Some(format!("Version probe exited with {}", output.status)),
            ),
            Ok(Err(error)) => (None, Some(format!("Cannot run version probe: {error}"))),
            Err(_) => (
                None,
                Some("Version probe timed out after 15 seconds".to_owned()),
            ),
        };
    Check {
        tool,
        matches_tested_version: tested.map(|expected| version.as_deref() == Some(expected)),
        version,
        tested_version: tested,
        error,
    }
}

pub async fn doctor(tools: &Tools, harness: Option<Harness>) -> Report {
    let (git, plannotator) = tokio::join!(
        check("git", &tools.git, None),
        check(
            "plannotator",
            &tools.plannotator,
            Some("plannotator 0.29.26")
        ),
    );
    let mut checks = vec![git, plannotator];
    match harness {
        Some(Harness::Codex) => {
            checks.push(check("codex", &tools.codex, Some("codex-cli 0.174.0")).await)
        }
        Some(Harness::Opencode) => {
            checks.push(check("opencode", &tools.opencode, Some("opencode v2.4.6")).await)
        }
        None => {}
    }
    Report {
        selected_harness: harness,
        versions_match: checks
            .iter()
            .all(|check| check.version.is_some() && check.matches_tested_version != Some(false)),
        scope: "version_checks_only; integration, authentication, delivery and Git enforcement are not assessed",
        checks,
    }
}
