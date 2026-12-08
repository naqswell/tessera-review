//! Private, authenticated OpenCode runtime for scoped adapter checks.
//! Transport readiness alone does not establish policy or plugin readiness.
use crate::process;
use anyhow::{Context, Result, bail};
use reqwest::Method;
use serde_json::{Value, json};
use std::{ffi::OsString, path::Path, process::Stdio, time::Duration};
use tokio::{io::AsyncBufReadExt, process::Child};

const CONFIG_SELECTORS: &[&str] = &[
    "OPENCODE_PASSWORD",
    "OPENCODE_CONFIG_DIR",
    "OPENCODE_CONFIG",
    "OPENCODE_CONFIG_CONTENT",
    "OPENCODE_FLAGS",
    "OPENCODE_SIMULATE",
];

pub struct Runtime {
    client: reqwest::Client,
    endpoint: reqwest::Url,
    password: String,
    directory: std::path::PathBuf,
    child: Child,
    // Retained for the process lifetime; no daemon or shared server is used.
    input: Option<tokio::process::ChildStdin>,
}

impl Runtime {
    pub async fn start(
        executable: &Path,
        directory: &Path,
        environment: &[(OsString, OsString)],
    ) -> Result<Self> {
        let version = process::run(executable, &["--version".into()], None).await?;
        if !version.status.success()
            || String::from_utf8_lossy(&version.stdout).trim() != crate::compatibility::OPENCODE.cli
        {
            bail!(
                "OpenCode runtime requires the validated version {}",
                crate::compatibility::OPENCODE.release
            );
        }
        let directory = directory.canonicalize()?;
        let password = uuid::Uuid::new_v4().to_string();
        let mut command = tokio::process::Command::new(executable);
        for key in CONFIG_SELECTORS {
            command.env_remove(key);
        }
        let mut child = command
            .args([
                "serve",
                "--hostname",
                "127.0.0.1",
                "--port",
                "0",
                "--stdio",
                "--log-level",
                "error",
            ])
            .current_dir(&directory)
            .envs(environment.iter().cloned())
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_COMMON_DIR")
            .env_remove("GIT_NAMESPACE")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("OPENCODE_SERVER_PASSWORD", &password)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .context("Cannot start the private OpenCode runtime")?;
        let input = child
            .stdin
            .take()
            .context("OpenCode has no lifetime pipe")?;
        let output = child
            .stdout
            .take()
            .context("OpenCode has no startup pipe")?;
        let mut lines = tokio::io::BufReader::new(output).lines();
        let announced = tokio::time::timeout(Duration::from_secs(15), lines.next_line())
            .await
            .context("OpenCode startup timed out")??
            .context("OpenCode exited before announcing its endpoint")?;
        let startup: Value = serde_json::from_str(&announced)
            .context("OpenCode returned an invalid startup announcement")?;
        let endpoint = reqwest::Url::parse(
            startup["url"]
                .as_str()
                .context("OpenCode returned no startup endpoint")?,
        )?;
        validate_endpoint(&endpoint)?;
        let runtime = Self {
            client: reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(15))
                .build()?,
            endpoint,
            password,
            directory,
            child,
            input: Some(input),
        };
        if runtime.api(Method::GET, "/api/info", None).await?["version"]
            != crate::compatibility::OPENCODE.release
        {
            bail!("Running OpenCode runtime has an unsupported version");
        }
        Ok(runtime)
    }

    pub async fn api(&self, method: Method, path: &str, data: Option<Value>) -> Result<Value> {
        self.api_query(method, path, data, &[]).await
    }

    async fn api_query(
        &self,
        method: Method,
        path: &str,
        data: Option<Value>,
        query: &[(&str, &str)],
    ) -> Result<Value> {
        // Prevent a future adapter from sending the password to an absolute URL.
        if !path.starts_with("/api/") || path.contains(['?', '#', '\\']) {
            bail!("OpenCode API path must be a local /api/ path without query parameters");
        }
        let mut url = self.endpoint.join(path)?;
        if url.origin() != self.endpoint.origin() {
            bail!("OpenCode API endpoint changed origin");
        }
        let directory = self
            .directory
            .to_str()
            .context("Non-UTF-8 OpenCode directory is unsupported")?;
        url.query_pairs_mut()
            .append_pair("location[directory]", directory);
        for (key, value) in query {
            if !["limit", "order", "type", "cursor"].contains(key) {
                bail!("Unsupported native OpenCode query parameter");
            }
            url.query_pairs_mut().append_pair(key, value);
        }
        let mut request = self
            .client
            .request(method, url)
            .header("x-opencode-directory", directory)
            .basic_auth("opencode", Some(&self.password));
        if let Some(data) = data {
            request = request.json(&data);
        }
        let response = request
            .send()
            .await
            .context("OpenCode runtime request failed")?
            .error_for_status()
            .context("OpenCode runtime refused the request")?;
        if response.status() == reqwest::StatusCode::NO_CONTENT {
            return Ok(json!(true));
        }
        let value: Value = response
            .json()
            .await
            .context("OpenCode returned invalid JSON")?;
        if path == "/api/info" {
            return Ok(value);
        }
        value
            .get("data")
            .cloned()
            .context("OpenCode returned no data")
    }

    pub async fn wait_permissions(&self, expected: &Value) -> Result<()> {
        let expected = expected
            .as_array()
            .context("Candidate has no permission rules")?;
        self.wait_ready("Build agent permissions", || async {
            let agents = self.api(Method::GET, "/api/agent", None).await?;
            Ok(agents.as_array().is_some_and(|agents| {
                agents.iter().any(|agent| {
                    agent["id"] == "build"
                        && agent["permissions"]
                            .as_array()
                            .is_some_and(|rules| expected.iter().all(|rule| rules.contains(rule)))
                })
            }))
        })
        .await
    }

    pub async fn wait_plugin(&self, id: &str, package: &str, version: &str) -> Result<()> {
        self.wait_ready("pinned plugin", || async {
            let plugins = self.api(Method::GET, "/api/plugin", None).await?;
            Ok(plugins.as_array().is_some_and(|plugins| {
                plugins.iter().any(|plugin| {
                    plugin["id"] == id
                        && plugin["state"]["status"] == "active"
                        && plugin["source"]["type"] == "package"
                        && plugin["source"]["target"] == package
                        && plugin["source"]["version"] == version
                })
            }))
        })
        .await
    }

    pub async fn wait_local_plugin(&self, id: &str, path: &Path) -> Result<()> {
        let path = path.canonicalize()?;
        self.wait_ready("local task guard", || async {
            let plugins = self.api(Method::GET, "/api/plugin", None).await?;
            Ok(plugins.as_array().is_some_and(|plugins| {
                plugins.iter().any(|plugin| {
                    plugin["id"] == id
                        && plugin["state"]["status"] == "active"
                        && plugin["source"]["type"] == "local"
                        && plugin["source"]["path"].as_str().is_some_and(|actual| {
                            Path::new(actual).canonicalize().ok().as_ref() == Some(&path)
                        })
                })
            }))
        })
        .await
    }

    async fn wait_ready<F, Fut>(&self, description: &str, mut check: F) -> Result<()>
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = Result<bool>>,
    {
        tokio::time::timeout(Duration::from_secs(30), async {
            loop {
                if check().await? {
                    return Ok(());
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .with_context(|| format!("OpenCode did not load {description} before the deadline"))?
    }

    pub async fn create_session(&self, title: &str) -> Result<String> {
        let created = self
            .api(
                Method::POST,
                "/api/session",
                Some(json!({
                    "title": title, "agent":"build", "location":{"directory":self.directory}
                })),
            )
            .await?;
        let id = created["id"]
            .as_str()
            .filter(|id| valid_session(id))
            .context("OpenCode returned no valid session ID")?;
        let actual = created["location"]["directory"]
            .as_str()
            .context("OpenCode returned no session location")?;
        if std::fs::canonicalize(actual)? != self.directory {
            bail!("OpenCode session was created in another location");
        }
        Ok(id.to_owned())
    }

    pub async fn latest_answer(&self, session: &str) -> Result<String> {
        if !valid_session(session) {
            bail!("Invalid native session for answer inspection");
        }
        let messages = self
            .api_query(
                Method::GET,
                &format!("/api/session/{session}/message"),
                None,
                &[("type", "assistant"), ("order", "desc"), ("limit", "1")],
            )
            .await?;
        let answer = messages
            .as_array()
            .and_then(|messages| messages.first())
            .filter(|message| message["type"] == "assistant")
            .context("Native completed turn has no assistant response")?;
        let parts = answer["content"]
            .as_array()
            .context("Native assistant response has no content")?;
        Ok(parts
            .iter()
            .filter_map(|part| part["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"))
    }

    /// Never use --session creation fallback when continuing a managed task.
    pub async fn resume_session(&self, id: &str) -> Result<String> {
        if !valid_session(id) {
            bail!("Invalid managed OpenCode session ID");
        }
        let session = self
            .api(Method::GET, &format!("/api/session/{id}"), None)
            .await?;
        validate_resumable_session(&session, id, &self.directory)?;
        Ok(id.to_owned())
    }

    pub async fn stop(mut self) -> Result<()> {
        // Native stdio mode removes the lease password from tool environments
        // and shuts down on EOF; allow its own lifecycle cleanup before killing.
        drop(self.input.take());
        if let Ok(result) = tokio::time::timeout(Duration::from_secs(5), self.child.wait()).await {
            result.context("Could not reap the private OpenCode runtime")?;
            return Ok(());
        }
        if self.child.try_wait()?.is_none() {
            self.child
                .kill()
                .await
                .context("Could not stop the private OpenCode runtime")?;
            self.child.wait().await?;
        }
        Ok(())
    }
}

pub async fn storage_identity(executable: &Path) -> Result<Value> {
    let output = process::run_env_clear(
        executable,
        &["debug".into(), "paths".into()],
        None,
        &[],
        CONFIG_SELECTORS,
    )
    .await?;
    if !output.status.success() {
        bail!("Cannot inspect native OpenCode storage paths");
    }
    let text = String::from_utf8(output.stdout).context("Native OpenCode paths are not UTF-8")?;
    let mut identity = serde_json::Map::new();
    for line in text.lines() {
        if let Some((name, path)) = line.split_once(char::is_whitespace)
            && ["home", "data", "state", "db"].contains(&name)
        {
            let path = path.trim();
            if !Path::new(path).is_absolute() || identity.contains_key(name) {
                bail!("Invalid native OpenCode storage identity");
            }
            identity.insert(name.to_owned(), json!(path));
        }
    }
    if identity.len() != 4 {
        bail!("Native OpenCode did not report all required storage paths");
    }
    Ok(Value::Object(identity))
}

pub fn validate_resumable_session(session: &Value, id: &str, directory: &Path) -> Result<()> {
    if !valid_session(id)
        || session["id"] != id
        || session["agent"] != "build"
        || session["parentID"].is_string()
        || !session["revert"].is_null()
        || !session["time"]["archived"].is_null()
    {
        bail!("OpenCode session identity, agent or lifecycle is not resumable");
    }
    let actual = session["location"]["directory"]
        .as_str()
        .context("Session has no location")?;
    if Path::new(actual).canonicalize()? != directory
        || session["outcome"] != "succeeded"
        || session["time"]["idle"].as_f64().unwrap_or(0.0)
            <= session["time"]["busy"].as_f64().unwrap_or(0.0)
    {
        bail!("OpenCode session moved, is busy, or lacks a successful idle turn");
    }
    Ok(())
}

fn valid_session(id: &str) -> bool {
    id.starts_with("ses_")
        && id.len() > 4
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn validate_endpoint(endpoint: &reqwest::Url) -> Result<()> {
    if endpoint.scheme() != "http"
        || endpoint.host_str() != Some("127.0.0.1")
        || endpoint.port().is_none_or(|port| port == 0)
        || !endpoint.username().is_empty()
        || endpoint.password().is_some()
        || endpoint.path() != "/"
        || endpoint.query().is_some()
        || endpoint.fragment().is_some()
    {
        bail!(
            "OpenCode endpoint must be a numeric loopback listener without credentials or a path"
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_plain_numeric_loopback_endpoints_are_accepted() {
        for url in [
            "https://127.0.0.1:1234/",
            "http://localhost:1234/",
            "http://127.0.0.1:0/",
            "http://name:secret@127.0.0.1:1234/",
            "http://127.0.0.1:1234/api",
            "http://127.0.0.1:1234/?x=1",
            "http://example.com:1234/",
        ] {
            assert!(validate_endpoint(&reqwest::Url::parse(url).unwrap()).is_err());
        }
        assert!(validate_endpoint(&reqwest::Url::parse("http://127.0.0.1:1234/").unwrap()).is_ok());
    }
}
