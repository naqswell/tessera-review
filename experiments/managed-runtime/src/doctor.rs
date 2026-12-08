use crate::{
    compatibility,
    config::{Config, Profile},
    process,
    store::Harness,
};
use serde::Serialize;
use std::path::Path;

#[derive(Serialize)]
pub struct ToolCheck {
    pub name: &'static str,
    pub required: bool,
    pub available: bool,
    pub version: Option<String>,
    pub error: Option<String>,
    pub expected_version: Option<&'static str>,
    pub compatible: Option<bool>,
}

#[derive(Serialize)]
pub struct Report {
    pub schema_version: u32,
    pub tools_ready: bool,
    pub compatibility_ready: bool,
    pub selected_harness: Option<Harness>,
    pub compatibility_scope: &'static str,
    pub agent_launch_ready: bool,
    pub protection: &'static str,
    pub selected_profile: Profile,
    pub checks: Vec<ToolCheck>,
}

async fn check(
    name: &'static str,
    path: &Path,
    required: bool,
    expected: Option<&'static str>,
) -> ToolCheck {
    let result = process::run(path, &["--version".into()], None).await;
    let (version, error) = match result {
        Ok(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout);
            if text.trim().is_empty() {
                (None, Some("Version probe returned no version".to_owned()))
            } else {
                (Some(text.trim().to_owned()), None)
            }
        }
        Ok(output) => (
            None,
            Some(format!("Version probe exited with {}", output.status)),
        ),
        Err(error) => (None, Some(format!("{error:#}"))),
    };
    let compatible = expected.map(|expected| version.as_deref() == Some(expected));
    ToolCheck {
        name,
        required,
        available: version.is_some(),
        version,
        error,
        expected_version: expected,
        compatible,
    }
}

pub async fn inspect(config: &Config) -> Report {
    inspect_harness(config, None).await
}

pub async fn inspect_harness(config: &Config, harness: Option<Harness>) -> Report {
    let (git, plannotator, agents) = tokio::join!(
        check("git", &config.tools.git, true, None),
        check(
            "plannotator",
            &config.tools.plannotator,
            true,
            Some(compatibility::PLANNOTATOR.cli)
        ),
        async {
            match harness {
                Some(Harness::Codex) => vec![
                    check(
                        "codex",
                        &config.tools.codex,
                        true,
                        Some(compatibility::CODEX.cli),
                    )
                    .await,
                ],
                Some(Harness::Opencode) => vec![
                    check(
                        "opencode",
                        &config.tools.opencode,
                        true,
                        Some(compatibility::OPENCODE.cli),
                    )
                    .await,
                ],
                None => {
                    let (codex, opencode) = tokio::join!(
                        check(
                            "codex",
                            &config.tools.codex,
                            false,
                            Some(compatibility::CODEX.cli)
                        ),
                        check(
                            "opencode",
                            &config.tools.opencode,
                            false,
                            Some(compatibility::OPENCODE.cli)
                        )
                    );
                    vec![codex, opencode]
                }
            }
        }
    );
    let mut checks = vec![git, plannotator];
    checks.extend(agents);
    Report {
        schema_version: 1,
        tools_ready: checks
            .iter()
            .all(|check| !check.required || check.available),
        compatibility_ready: checks
            .iter()
            .all(|check| !check.required || (check.available && check.compatible != Some(false))),
        selected_harness: harness,
        compatibility_scope: "tested_version_strings_only; Git availability only",
        agent_launch_ready: false,
        protection: "not_assessed; version probes do not certify task-scoped foreground execution",
        selected_profile: config.policy.profile,
        checks,
    }
}
