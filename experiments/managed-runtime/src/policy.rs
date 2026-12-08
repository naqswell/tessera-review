//! Native policy candidates and scoped checks; this module does not launch agents.
use crate::{
    config::{Config, Permission, Profile},
    process,
    store::Harness,
};
use anyhow::{Context, Result, bail};
use serde::Serialize;
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};

#[derive(Serialize)]
pub struct Artifact {
    pub harness: Harness,
    pub content: String,
    pub enforced: bool,
    pub scope: &'static str,
    pub missing_guarantees: Vec<&'static str>,
}

pub(crate) fn operations(config: &Config) -> Vec<(Vec<&'static str>, Permission)> {
    vec![
        (vec!["commit"], config.policy.commit),
        (vec!["push"], config.policy.push),
        (vec!["merge"], config.policy.merge),
        (vec!["rebase"], config.policy.rebase),
        (vec!["reset"], config.policy.discard),
        (vec!["clean"], config.policy.discard),
        (vec!["restore"], config.policy.discard),
        (vec!["checkout"], config.policy.discard),
        (vec!["worktree", "remove"], config.policy.worktree_delete),
        (vec!["worktree", "prune"], config.policy.worktree_delete),
    ]
}

pub(crate) fn git_names(config: &Config) -> Vec<String> {
    let mut names = BTreeSet::from(["git".to_owned()]);
    let path = &config.tools.git;
    names.insert(path.to_string_lossy().into_owned());
    let resolved = if path.components().count() > 1 {
        path.canonicalize().ok()
    } else {
        std::env::var_os("PATH")
            .and_then(|paths| {
                std::env::split_paths(&paths)
                    .map(|directory| directory.join(path))
                    .find(|candidate| candidate.is_file())
            })
            .and_then(|path| path.canonicalize().ok())
    };
    if let Some(path) = resolved {
        names.insert(path.to_string_lossy().into_owned());
    }
    names.into_iter().collect()
}

fn decision(permission: Permission, codex: bool) -> &'static str {
    match (permission, codex) {
        (Permission::Allow, _) => "allow",
        (Permission::Ask, true) => "prompt",
        (Permission::Ask, false) => "ask",
        (Permission::Deny, true) => "forbidden",
        (Permission::Deny, false) => "deny",
    }
}

pub fn render(config: &Config, harness: Harness) -> Result<Artifact> {
    if matches!(config.policy.profile, Profile::Strict) {
        bail!("Strict isolation is not implemented; refusing to render a downgraded profile");
    }
    let operations = operations(config);
    let content = match harness {
        Harness::Codex => {
            let mut content = "# Tessera baseline candidate. Not active until installed and verified.\n# Scope: direct Git argv prefixes; scripts, APIs and Git global options are outside this artifact.\n".to_owned();
            for executable in git_names(config) {
                for (args, permission) in &operations {
                    let mut pattern = vec![executable.as_str()];
                    pattern.extend(args.iter().copied());
                    content.push_str(&format!(
                        "prefix_rule(pattern={}, decision={})\n",
                        serde_json::to_string(&pattern)?,
                        serde_json::to_string(decision(*permission, true))?
                    ));
                }
            }
            content
        }
        Harness::Opencode => {
            let mut permissions = Vec::new();
            let mut policies = Vec::new();
            for executable in git_names(config) {
                for (args, permission) in &operations {
                    for resource in [
                        format!("{executable} {}", args.join(" ")),
                        format!("{executable} {} *", args.join(" ")),
                    ] {
                        permissions.push(json!({"action":"shell","resource":resource,"effect":decision(*permission,false)}));
                        if *permission == Permission::Deny {
                            policies.push(json!({"action":"tool.use","resource":format!("shell:{resource}"),"effect":"deny"}));
                        }
                    }
                }
            }
            serde_json::to_string_pretty(&json!({"permissions":permissions,"policies":policies}))?
                + "\n"
        }
    };
    Ok(Artifact {
        harness,
        content,
        enforced: false,
        scope: "direct_git_command_candidate",
        missing_guarantees: vec![
            "effective harness installation",
            "protected branch writes",
            "shell/script/API bypasses",
            "policy tampering",
            "runtime fail-closed behavior",
            "strict isolation",
        ],
    })
}

#[derive(Serialize)]
pub struct Verification {
    pub validated: bool,
    pub enforced: bool,
    pub scope: &'static str,
    pub probes: Vec<Value>,
}

pub async fn verify(config: &Config, harness: Harness, file: &Path) -> Result<Verification> {
    let artifact = render(config, harness)?;
    if std::fs::read_to_string(file)? != artifact.content {
        bail!(
            "Policy file differs from the selected configuration; render it again before verification"
        );
    }
    if matches!(harness, Harness::Opencode) {
        return verify_opencode(config, &artifact.content).await;
    }
    validate_version(&config.tools.codex, crate::compatibility::CODEX.cli).await?;
    let mut probes = Vec::new();
    for executable in git_names(config) {
        for (args, permission) in operations(config) {
            let mut command = vec![
                "execpolicy".into(),
                "check".into(),
                "--rules".into(),
                file.as_os_str().to_owned(),
                "--".into(),
                executable.clone().into(),
            ];
            command.extend(args.iter().map(Into::into));
            let output = process::run(&config.tools.codex, &command, None).await?;
            if !output.status.success() {
                bail!(
                    "Codex policy checker failed: {}",
                    String::from_utf8_lossy(&output.stderr).trim()
                );
            }
            let result: Value = serde_json::from_slice(&output.stdout)
                .context("Codex policy checker returned invalid JSON")?;
            let expected = decision(permission, true);
            if result["decision"] != expected {
                bail!(
                    "Native policy decision mismatch for {executable} {}: expected {expected}",
                    args.join(" ")
                );
            }
            probes.push(json!({"executable":executable,"args":args,"decision":expected}));
        }
    }
    Ok(Verification {
        validated: true,
        enforced: false,
        scope: "native_checker_direct_git_prefixes",
        probes,
    })
}

async fn validate_version(executable: &Path, expected: &str) -> Result<()> {
    let output = process::run(executable, &["--version".into()], None).await?;
    if !output.status.success() || String::from_utf8_lossy(&output.stdout).trim() != expected {
        bail!("Native checker version is not validated; expected {expected}");
    }
    Ok(())
}

async fn verify_opencode(config: &Config, content: &str) -> Result<Verification> {
    validate_version(&config.tools.opencode, crate::compatibility::OPENCODE.cli).await?;
    let directory = tempfile::tempdir()?;
    std::fs::write(directory.path().join("opencode.json"), content)?;
    let output = process::run(
        &config.tools.git,
        &["init".into(), "-b".into(), "tessera-policy-check".into()],
        Some(directory.path()),
    )
    .await?;
    if !output.status.success() {
        bail!("Cannot initialize isolated policy-check repository");
    }
    let baseline = process::run(
        &config.tools.git,
        &[
            "-c".into(),
            "user.name=Tessera Policy Check".into(),
            "-c".into(),
            "user.email=test@example.invalid".into(),
            "-c".into(),
            "core.hooksPath=/dev/null".into(),
            "-c".into(),
            "commit.gpgsign=false".into(),
            "commit".into(),
            "--allow-empty".into(),
            "-m".into(),
            "Policy-check fixture".into(),
        ],
        Some(directory.path()),
    )
    .await?;
    if !baseline.status.success() {
        bail!("Cannot create the isolated policy-check baseline");
    }
    let checker =
        crate::opencode::Runtime::start(&config.tools.opencode, directory.path(), &[]).await?;
    let expected: Value = serde_json::from_str(content)?;
    let checked = run_opencode_probes(config, &checker, &expected["permissions"]).await;
    // Stop only the foreground process belonging to this check.
    let cleanup = checker.stop().await;
    if checked.is_ok() {
        cleanup?;
    }

    checked
}

async fn run_opencode_probes(
    config: &Config,
    checker: &crate::opencode::Runtime,
    expected_permissions: &Value,
) -> Result<Verification> {
    use reqwest::Method;
    checker.wait_permissions(expected_permissions).await?;
    let session = checker
        .create_session("Tessera policy check (temporary)")
        .await?;
    let checked = async {
        let mut probes = Vec::new();
        for executable in git_names(config) {
            for (args,permission) in operations(config) {
                let resource = format!("{executable} {}",args.join(" "));
                let result = checker.api(Method::POST,&format!("/api/session/{session}/permission"),
                    Some(json!({"action":"shell","resources":[resource],"agent":"build"}))).await?;
                let expected = decision(permission,false);
                if result["effect"] != expected {
                    let agents = checker.api(Method::GET,"/api/agent",None).await?;
                    let ids: Vec<_> = agents.as_array().into_iter().flatten().map(|agent|agent["id"].clone()).collect();
                    bail!("Native OpenCode decision mismatch for {resource}: expected {expected}, received {}; available agents: {}",result["effect"],json!(ids));
                }
                probes.push(json!({"resource":resource,"decision":expected}));
            }
        }
        Ok(Verification {validated:true,enforced:false,scope:"native_build_agent_permission_engine_direct_git_resources",probes})
    }.await;
    let cleanup = checker
        .api(Method::DELETE, &format!("/api/session/{session}"), None)
        .await;
    match checked {
        Err(error) => Err(error),
        Ok(result) => {
            cleanup.context("Policy probes passed but temporary session cleanup failed")?;
            Ok(result)
        }
    }
}
