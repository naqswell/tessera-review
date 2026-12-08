//! Supported local MCP integration. Preview publication never impersonates a harness session.
use crate::{config::Config, process};
use anyhow::{Context, Result, bail};
use rmcp::{
    ServiceExt,
    model::{
        CallToolRequestParams, ClientCapabilities, ClientConfig, Implementation, ProtocolVersion,
    },
    transport::{
        StreamableHttpClientTransport, streamable_http_client::StreamableHttpClientTransportConfig,
    },
};
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    time::Duration,
};

pub fn data_dir(config: &Config, state: &Path) -> PathBuf {
    config
        .inbox
        .data_dir
        .clone()
        .unwrap_or_else(|| state.join("plannotator"))
}

fn environment(directory: &Path) -> Vec<(OsString, OsString)> {
    [
        ("PLANNOTATOR_DATA_DIR", directory.as_os_str().to_owned()),
        ("PLANNOTATOR_INBOX_CONNECT", "0".into()),
        ("PLANNOTATOR_INBOX_NOTES", "0".into()),
        ("PLANNOTATOR_INBOX_TAILSCALE", "0".into()),
        ("PLANNOTATOR_BROWSER", "none".into()),
        ("PLANNOTATOR_SHARE", "disabled".into()),
        ("PLANNOTATOR_AI", "disabled".into()),
        ("PLANNOTATOR_UPDATE_CHECK", "0".into()),
        ("NO_ANON_PING", "1".into()),
    ]
    .into_iter()
    .map(|(key, value)| (key.into(), value))
    .collect()
}

pub async fn status(config: &Config, directory: &Path) -> Result<Value> {
    let output = process::run_env(
        &config.tools.plannotator,
        &["inbox".into(), "status".into(), "--json".into()],
        None,
        &environment(directory),
    )
    .await?;
    serde_json::from_slice(&output.stdout)
        .context("Inbox did not return structured status; no service was started")
}

pub async fn start(config: &Config, directory: &Path) -> Result<Value> {
    validate_cli(config).await?;
    // --open enables detached startup; browser=none avoids opening a browser or remote client.
    let output = process::run_env(
        &config.tools.plannotator,
        &["inbox".into(), "--open".into()],
        None,
        &environment(directory),
    )
    .await?;
    if !output.status.success() {
        bail!(
            "Inbox startup failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let status = status(config, directory).await?;
    validate_running(&status)?;
    Ok(status)
}

async fn validate_cli(config: &Config) -> Result<()> {
    let output = process::run(&config.tools.plannotator, &["--version".into()], None).await?;
    if !output.status.success()
        || String::from_utf8_lossy(&output.stdout).trim() != crate::compatibility::PLANNOTATOR.cli
    {
        bail!(
            "Plannotator CLI version is not validated; expected {}",
            crate::compatibility::PLANNOTATOR.cli
        );
    }
    Ok(())
}

fn validate_running(status: &Value) -> Result<u16> {
    if status["running"] != true || status["version"] != crate::compatibility::PLANNOTATOR.release {
        bail!(
            "Inbox is not running a validated version; expected Plannotator {}",
            crate::compatibility::PLANNOTATOR.release
        );
    }
    let port: u16 = status["port"]
        .as_u64()
        .context("Inbox status has no valid port")?
        .try_into()
        .context("Inbox port is outside the valid range")?;
    if port == 0 {
        bail!("Inbox port cannot be zero");
    }
    Ok(port)
}

pub async fn ensure_running(config: &Config, directory: &Path) -> Result<Value> {
    let mut status = status(config, directory).await?;
    if status["running"] != true {
        validate_cli(config).await?;
        let resumed = process::run_env(
            &config.tools.plannotator,
            &["inbox".into(), "--background".into()],
            None,
            &environment(directory),
        )
        .await?;
        if !resumed.status.success() {
            bail!(
                "Managed Inbox is not enabled; run inbox start once. {}",
                String::from_utf8_lossy(&resumed.stderr).trim()
            );
        }
        status = self::status(config, directory).await?;
        if status["running"] != true {
            bail!("Managed Inbox did not become available");
        }
    }
    validate_running(&status)?;
    Ok(status)
}

pub fn thread_url(status: &Value, receipt: &Value) -> Result<String> {
    let port = validate_running(status)?;
    let id = receipt["thread_id"]
        .as_str()
        .filter(|id| {
            id.starts_with("msg_")
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        })
        .context("Inbox receipt has no valid thread ID")?;
    Ok(format!("http://127.0.0.1:{port}/#thread={id}"))
}

pub async fn call(
    config: &Config,
    directory: &Path,
    name: &'static str,
    arguments: Value,
) -> Result<Value> {
    let status = ensure_running(config, directory).await?;
    let port = validate_running(&status)?;
    call_at(port, name, arguments, false).await
}

/// Submit on behalf of an explicitly identified native Inbox-owned Codex launch.
/// This validates the upstream owner, not Tessera policy/assignment authorization.
/// It is intentionally not exposed by the preview CLI.
pub async fn submit_to_codex_launch(
    config: &Config,
    directory: &Path,
    thread: &str,
    session: &str,
    worktree: &Path,
    mut request: Value,
) -> Result<Value> {
    if !thread.starts_with("msg_")
        || !thread
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        bail!("Native launch requires a valid explicit Inbox thread ID");
    }
    if !request.is_object()
        || !request["idempotency_key"]
            .as_str()
            .is_some_and(|key| !key.trim().is_empty())
    {
        bail!("Native guide requires an object with a stable idempotency_key");
    }
    uuid::Uuid::parse_str(session).context("Native launch requires a Codex session UUID")?;
    // Do not restart with an inherited/default Codex profile during publication.
    let port = validate_running(&status(config, directory).await?)?;
    let http = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .build()?;
    let view: Value = http
        .get(format!(
            "http://127.0.0.1:{port}/api/inbox/threads/{thread}"
        ))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let worktree = worktree.canonicalize()?;
    validate_codex_owner(&view, thread, session, &worktree)?;
    request["project_path"] = json!(worktree);
    request["agent_host"] = json!("codex");
    request["agent_session"] = json!(session);
    request["agent_name"] = json!("Codex");
    request["reply_to"] = json!(thread);
    // The native launch host supplies the wake. This is a supported connection
    // capability, not forged Codex turn metadata or a custom delivery queue.
    call_at(port, "submit_guide", request, true).await
}

fn validate_codex_owner(view: &Value, thread: &str, session: &str, worktree: &Path) -> Result<()> {
    let owned = view["thread"]["messages"]
        .as_array()
        .is_some_and(|messages| {
            messages.iter().any(|message| {
                let launch = &message["launch"];
                launch["agent"] == "codex"
                    && launch["session_ref"] == session
                    && launch["deleted_at"].is_null()
                    && launch["stopped_by_person_at"].is_null()
                    && launch["stopped_by_coordinator_at"].is_null()
                    && launch["error"].is_null()
                    && message["to"]["host"] == "codex"
                    && message["to"]["session"] == session
                    && launch["folder"].as_str().is_some_and(|path| {
                        Path::new(path).canonicalize().ok().as_deref() == Some(worktree)
                    })
            })
        });
    if view["thread"]["thread_id"] != thread
        || !owned
        || view["run"]["stopped_by_person"] == true
        || view["run"]["stopped_by_coordinator"] == true
    {
        bail!("Inbox does not own the requested active Codex launch in this worktree");
    }
    Ok(())
}

async fn call_at(
    port: u16,
    name: &'static str,
    arguments: Value,
    native_wake: bool,
) -> Result<Value> {
    let endpoint = format!("http://127.0.0.1:{port}/mcp");
    let operation = async {
        // Never send source code through inherited HTTP proxies or follow a redirect off loopback.
        let http = reqwest::Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        let transport = StreamableHttpClientTransport::with_client(
            http,
            StreamableHttpClientTransportConfig::with_uri(endpoint),
        );
        let info = ClientConfig::new(
            ClientCapabilities::default(),
            Implementation::new("tessera-review", env!("CARGO_PKG_VERSION")),
        )
        .with_protocol_version(ProtocolVersion::V_2025_11_25);
        let service = info
            .serve(transport)
            .await
            .context("Cannot connect to local Inbox MCP")?;
        let mut params = CallToolRequestParams::new(name).with_arguments(
            arguments
                .as_object()
                .context("Inbox arguments must be an object")?
                .clone(),
        );
        if name == "read_thread" || native_wake {
            let mut meta = serde_json::Map::new();
            if name == "read_thread" {
                meta.insert("ai.plannotator/inbox-peek".into(), json!(true));
            }
            if native_wake {
                meta.insert("ai.plannotator/inbox-wakes".into(), json!(true));
            }
            params.meta = Some(serde_json::from_value(Value::Object(meta))?);
        }
        let result = service
            .call_tool(params)
            .await
            .context("Inbox MCP call failed")?;
        let _ = tokio::time::timeout(Duration::from_secs(2), service.cancel()).await;
        if result.is_error == Some(true) {
            bail!(
                "Inbox refused the request: {}",
                serde_json::to_string(&result.content)?
            );
        }
        result
            .structured_content
            .context("Inbox returned no structured result")
    };
    tokio::time::timeout(Duration::from_secs(30), operation).await
        .context("Inbox request timed out; publication may have succeeded, retry the same revision to reconcile")?
}

#[cfg(test)]
mod native_owner_tests {
    use super::*;
    #[test]
    fn native_owner_proof_rejects_wrong_session_worktree_or_stopped_launch() {
        let root = tempfile::tempdir().unwrap();
        let worktree = root.path().canonicalize().unwrap();
        let view = json!({"thread":{"thread_id":"msg_test","messages":[{
            "to":{"host":"codex","session":"session"},
            "launch":{"agent":"codex","session_ref":"session","folder":worktree}
        }]}});
        assert!(validate_codex_owner(&view, "msg_test", "session", &worktree).is_ok());
        assert!(validate_codex_owner(&view, "msg_other", "session", &worktree).is_err());
        assert!(validate_codex_owner(&view, "msg_test", "wrong-session", &worktree).is_err());
        let other = tempfile::tempdir().unwrap();
        assert!(
            validate_codex_owner(
                &view,
                "msg_test",
                "session",
                &other.path().canonicalize().unwrap()
            )
            .is_err()
        );
        for field in [
            "deleted_at",
            "stopped_by_person_at",
            "stopped_by_coordinator_at",
            "error",
        ] {
            let mut changed = view.clone();
            changed["thread"]["messages"][0]["launch"][field] = json!("stopped");
            assert!(validate_codex_owner(&changed, "msg_test", "session", &worktree).is_err());
        }
        let mut changed = view.clone();
        changed["thread"]["messages"][0]["to"]["host"] = json!("opencode");
        assert!(validate_codex_owner(&changed, "msg_test", "session", &worktree).is_err());
    }
}
