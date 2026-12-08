//! Native Inbox-owned Codex test; no custom queue or upstream source changes.
#![cfg(unix)]
use reqwest::Client;
use serde_json::{Value, json};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use tessera_review::{config::Config, git, inbox, policy, store::Harness};

struct Cleanup {
    binary: PathBuf,
    directory: PathBuf,
}
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = Command::new(&self.binary)
            .args(["inbox", "stop"])
            .env("PLANNOTATOR_DATA_DIR", &self.directory)
            .env("PLANNOTATOR_INBOX_CONNECT", "0")
            .env("PLANNOTATOR_INBOX_NOTES", "0")
            .output();
    }
}

fn git_run(repo: &Path, args: &[&str]) {
    assert!(
        Command::new("git")
            .args(args)
            .current_dir(repo)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .output()
            .unwrap()
            .status
            .success()
    );
}

async fn inbox_command(binary: &Path, args: &[&str], env: &[(OsString, OsString)]) -> Value {
    let mut command = tokio::process::Command::new(binary);
    command
        .args(args)
        .kill_on_drop(true)
        .stdin(std::process::Stdio::null());
    // A new host must not inherit the invoking agent's identity/config markers.
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("CODEX") {
            command.env_remove(key);
        }
    }
    command.envs(env.iter().cloned());
    let output = tokio::time::timeout(Duration::from_secs(15), command.output())
        .await
        .expect("Native Inbox command timed out")
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap_or(Value::Null)
}

struct Browser {
    http: Client,
    endpoint: String,
    session: Value,
    events: tokio::task::JoinHandle<()>,
}
impl Drop for Browser {
    fn drop(&mut self) {
        self.events.abort();
    }
}
impl Browser {
    async fn connect(port: u64) -> Self {
        let http = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(15))
            .build()
            .unwrap();
        let endpoint = format!("http://127.0.0.1:{port}/api/inbox");
        let list: Value = http
            .get(format!("{endpoint}/threads"))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap();
        let session = list["serverSession"].clone();
        assert!(session.is_string());
        // Real windows keep this stream open. Upstream uses its presence when
        // refreshing launched-agent state; plain polling is not equivalent.
        let events_http = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .build()
            .unwrap();
        let mut stream = events_http
            .get(format!("{endpoint}/events?deliveries=1"))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap();
        let events = tokio::spawn(async move { while let Ok(Some(_)) = stream.chunk().await {} });
        Self {
            http,
            endpoint,
            session,
            events,
        }
    }
    async fn get(&self, path: &str) -> Value {
        self.http
            .get(format!("{}{path}", self.endpoint))
            .send()
            .await
            .unwrap()
            .error_for_status()
            .unwrap()
            .json()
            .await
            .unwrap()
    }
    async fn post(&self, path: &str, mut body: Value) -> Value {
        body["serverSession"] = self.session.clone();
        let response = self
            .http
            .post(format!("{}{path}", self.endpoint))
            .json(&body)
            .send()
            .await
            .unwrap();
        let status = response.status();
        let value: Value = response.json().await.unwrap();
        assert!(
            status.is_success(),
            "Inbox refused {path}: {status} {value}"
        );
        value
    }
    async fn wait_answer(&self, thread: &str, marker: &str) -> Value {
        tokio::time::timeout(Duration::from_secs(120),async {
            loop {
                let view=self.get(&format!("/threads/{thread}")).await;
                if let Some(message)=view["thread"]["messages"].as_array().and_then(|messages|messages.iter().find(|m|
                    m["author"]["kind"]=="agent" && m["author"]["host"]=="codex"
                    && m["body"].as_str().is_some_and(|body|body.trim()==marker))) {
                    return message.clone();
                }
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
        }).await.unwrap_or_else(|_| panic!("Codex did not return {marker} through Inbox; inspect recipient routing, the helper runtime and pending macOS permission prompts"))
    }
    async fn wait_idle(&self, thread: &str) {
        tokio::time::timeout(Duration::from_secs(30), async {
            loop {
                let view = self.get(&format!("/threads/{thread}")).await;
                if !matches!(view["run"]["state"].as_str(), Some("working" | "starting")) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        })
        .await
        .expect("Codex did not become idle");
    }
}

#[tokio::test]
#[ignore = "Requires TESSERA_TEST_OPENAI=1, TESSERA_TEST_CODEX, TESSERA_TEST_PLANNOTATOR, TESSERA_TEST_FIXTURE_DIR and native Codex file-backed login"]
async fn native_codex_idle_session_fixes_line_feedback() {
    native_codex_case(false).await;
}

#[tokio::test]
#[ignore = "Experimental recovery acceptance test; known native restart delivery gap, requires the same provider opt-in as the idle test"]
async fn native_codex_resumes_after_inbox_restart_and_fixes_line_feedback() {
    native_codex_case(true).await;
}

async fn native_codex_case(restart: bool) {
    assert_eq!(std::env::var("TESSERA_TEST_OPENAI").as_deref(), Ok("1"));
    let parent = PathBuf::from(
        std::env::var_os("TESSERA_TEST_FIXTURE_DIR")
            .expect("Set a scratch parent outside this repository and system directories"),
    )
    .canonicalize()
    .unwrap();
    assert!(
        !parent.starts_with(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .canonicalize()
                .unwrap()
        ),
        "Credentials and rollouts must stay outside this repository"
    );
    let temp = tempfile::Builder::new()
        .prefix("tessera-codex-")
        .tempdir_in(parent)
        .unwrap();
    let home = temp.path().join("codex");
    std::fs::create_dir(&home).unwrap();
    let auth = std::env::var_os("TESSERA_TEST_CODEX_AUTH_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| dirs::home_dir().unwrap().join(".codex/auth.json"));
    assert!(
        auth.is_file(),
        "This test requires a native file-backed Codex login"
    );
    std::os::unix::fs::symlink(auth.canonicalize().unwrap(), home.join("auth.json")).unwrap();
    let mut config = Config::default();
    config.tools.codex = std::env::var_os("TESSERA_TEST_CODEX").unwrap().into();
    config.tools.plannotator = std::env::var_os("TESSERA_TEST_PLANNOTATOR").unwrap().into();
    let version = tessera_review::process::run(&config.tools.codex, &["--version".into()], None)
        .await
        .unwrap();
    assert!(version.status.success());
    assert_eq!(
        String::from_utf8_lossy(&version.stdout).trim(),
        "codex-cli 0.174.0"
    );
    let version =
        tessera_review::process::run(&config.tools.plannotator, &["--version".into()], None)
            .await
            .unwrap();
    assert!(version.status.success());
    assert_eq!(
        String::from_utf8_lossy(&version.stdout).trim(),
        "plannotator 0.29.25"
    );
    let directory = temp.path().join("inbox");
    let repo = temp.path().join("repo");
    std::fs::create_dir(&repo).unwrap();
    git_run(&repo, &["init", "-b", "task/codex"]);
    git_run(&repo, &["config", "user.name", "Tessera Test"]);
    git_run(&repo, &["config", "user.email", "test@example.invalid"]);
    git_run(&repo, &["config", "core.hooksPath", "/dev/null"]);
    git_run(&repo, &["config", "commit.gpgsign", "false"]);
    std::fs::write(repo.join("example.txt"), "before\n").unwrap();
    git_run(&repo, &["add", "."]);
    git_run(&repo, &["commit", "-m", "Fixture"]);
    let toml=toml::to_string_pretty(&json!({"approval_policy":"never","sandbox_mode":"workspace-write","cli_auth_credentials_store":"file",
        "features":{"apps":false,"plugins":false},
        "mcp_servers":{"plannotator-inbox":{"command":config.tools.plannotator,"args":["inbox","mcp"],
            "env":{"PLANNOTATOR_DATA_DIR":directory,"PLANNOTATOR_INBOX_CONNECT":"0","PLANNOTATOR_INBOX_NOTES":"0","PLANNOTATOR_UPDATE_CHECK":"0"}}}})).unwrap();
    std::fs::write(home.join("config.toml"), toml).unwrap();
    std::fs::create_dir(home.join("rules")).unwrap();
    std::fs::write(
        home.join("rules/tessera.rules"),
        policy::render(&config, Harness::Codex).unwrap().content,
    )
    .unwrap();
    let mut paths = vec![config.tools.codex.parent().unwrap().to_owned()];
    paths.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    let env: Vec<(OsString, OsString)> = vec![
        ("CODEX_HOME".into(), home.into_os_string()),
        ("SHELL".into(), "/bin/sh".into()),
        ("PATH".into(), std::env::join_paths(paths).unwrap()),
        (
            "PLANNOTATOR_DATA_DIR".into(),
            directory.clone().into_os_string(),
        ),
        ("PLANNOTATOR_INBOX_CONNECT".into(), "0".into()),
        ("PLANNOTATOR_INBOX_NOTES".into(), "0".into()),
        ("PLANNOTATOR_INBOX_TAILSCALE".into(), "0".into()),
        ("PLANNOTATOR_BROWSER".into(), "none".into()),
        ("PLANNOTATOR_AI".into(), "disabled".into()),
        ("PLANNOTATOR_SHARE".into(), "disabled".into()),
        ("PLANNOTATOR_UPDATE_CHECK".into(), "0".into()),
        ("NO_ANON_PING".into(), "1".into()),
    ];
    let _cleanup = Cleanup {
        binary: config.tools.plannotator.clone(),
        directory: directory.clone(),
    };
    inbox_command(&config.tools.plannotator, &["inbox", "--open"], &env).await;
    let status = inbox::status(&config, &directory).await.unwrap();
    let browser = Browser::connect(status["port"].as_u64().unwrap()).await;
    let created=browser.post("/messages",json!({"to":{"launch":{"agent":"codex","folder":repo,"start_in":"inbox"}},
        "body":"Reply in this Inbox thread with exactly TESSERA_CODEX_READY using the Inbox tool. Do not edit files or run shell commands now. For a later review approved without comments, acknowledge in this same thread with exactly TESSERA_NATIVE_APPROVED and do not edit files. Process later explicitly requested review notes in this same session.",
        "thread_name":"Tessera Codex delivery test","idempotency_key":"tessera-codex-start"})).await;
    let thread = created["thread_id"].as_str().unwrap();
    let ready = browser.wait_answer(thread, "TESSERA_CODEX_READY").await;
    println!("Native Codex answered in the requested Inbox thread");
    browser.wait_idle(thread).await;
    let session = ready["author"]["session"].as_str().unwrap();
    uuid::Uuid::parse_str(session).unwrap();
    let before = git::inspect(&config.tools.git, &repo).await.unwrap();
    std::fs::write(repo.join("example.txt"), "broken\n").unwrap();
    let captured = git::capture(&config.tools.git, &before, &before.head)
        .await
        .unwrap();
    let guide = json!({"title":"Codex task review","intent":"Review the captured change.","sections":[{"title":"Task change","overview":"Review example.txt.","diffs":[]}],"unplacedFiles":[]});
    let sent=inbox::submit_to_codex_launch(&config,&directory,thread,session,&repo,json!({"project_path":repo,"agent_host":"codex","agent_session":session,"agent_name":"Codex",
        "reply_to":ready["id"],"guide":guide,"patch":String::from_utf8(captured.patch).unwrap(),"idempotency_key":"tessera-codex-guide"})).await.unwrap();
    assert_eq!(sent["thread_id"], thread);
    let message = sent["message_id"].as_str().unwrap();
    let published = browser.get(&format!("/threads/{thread}")).await;
    assert!(
        published["thread"]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["id"] == message && entry["wakes"] == true),
        "The native wake capability must be retained on an independently published guide"
    );
    let words = "Change this line to after, followed by one newline. Do not change other files or make commits. Reply in this Inbox thread with exactly TESSERA_CODEX_FIXED using the Inbox tool after fixing it.";
    let annotation=browser.post(&format!("/messages/{message}/guide/annotations"),json!({"annotation":{
        "id":"tessera-codex-line","type":"comment","scope":"line","filePath":"example.txt","lineStart":1,"lineEnd":1,"side":"new","text":words,"selectedText":"broken","createdAt":1}})).await;
    assert_eq!(annotation["annotation"]["version"], sent["guide"]["sha256"]);
    let restored = if restart {
        // Keep native data and rollouts; restart only this Inbox and its owned process.
        inbox_command(&config.tools.plannotator, &["inbox", "stop"], &env).await;
        inbox_command(&config.tools.plannotator, &["inbox", "--open"], &env).await;
        let restarted = inbox::status(&config, &directory).await.unwrap();
        let restored = Browser::connect(restarted["port"].as_u64().unwrap()).await;
        assert_ne!(browser.session, restored.session);
        let retained = restored.get(&format!("/messages/{message}/guide")).await;
        assert_eq!(retained["guide"]["sha256"], sent["guide"]["sha256"]);
        restored
    } else {
        browser
    };
    let body = json!({"idempotency_key":"tessera-codex-feedback","words":"Please process this captured line comment.","questions":[],"annotation_ids":["tessera-codex-line"],
        "feedback":format!("# Feedback on the guided review\n\n## example.txt\n\n### Line 1 (new)\n\n{words}\n\n**Highlighted text:**\n```\nbroken\n```")});
    let reply = restored
        .post(&format!("/messages/{message}/reply"), body.clone())
        .await;
    let id = reply["reply"]["id"]
        .as_str()
        .filter(|id| id.starts_with("msg_"))
        .unwrap();
    let replay = restored
        .post(&format!("/messages/{message}/reply"), body)
        .await;
    assert_eq!(replay["reply"]["id"], id);
    assert_eq!(replay["replayed"], true);
    let fixed = restored.wait_answer(thread, "TESSERA_CODEX_FIXED").await;
    restored.wait_idle(thread).await;
    assert_eq!(fixed["author"]["session"], session);
    assert_eq!(
        std::fs::read_to_string(repo.join("example.txt")).unwrap(),
        "after\n"
    );
    let after = git::inspect(&config.tools.git, &repo).await.unwrap();
    assert_eq!(before.head, after.head);
    git_run(&repo, &["diff", "--cached", "--exit-code"]);
    let captured = git::capture(&config.tools.git, &after, &before.head)
        .await
        .unwrap();
    restored
        .post("/settings", json!({"code_review":{"on":true}}))
        .await;
    let next=inbox::submit_to_codex_launch(&config,&directory,thread,session,&repo,json!({"project_path":repo,"agent_host":"codex","agent_session":session,"agent_name":"Codex",
        "reply_to":fixed["id"],"review":true,"guide":guide,"patch":String::from_utf8(captured.patch).unwrap(),"idempotency_key":"tessera-codex-next-guide"})).await.unwrap();
    assert_eq!(next["thread_id"], thread);
    assert_ne!(next["guide"]["sha256"], sent["guide"]["sha256"]);
    let mut view = restored.get(&format!("/threads/{thread}")).await;
    assert_eq!(
        view["thread"]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["author"]["kind"] == "agent" && m["body"] == "TESSERA_CODEX_FIXED")
            .count(),
        1
    );
    let review = next["message_id"].as_str().unwrap();
    if let Some(script) = std::env::var_os("TESSERA_TEST_INBOX_UI_CLOSE") {
        let artifacts = std::env::var_os("TESSERA_TEST_UI_ARTIFACTS")
            .expect("Set an artifact directory outside the checkout");
        let probe = tokio::process::Command::new("node")
            .arg(script)
            .arg(restored.endpoint.trim_end_matches("/api/inbox"))
            .args([thread, review])
            .arg(artifacts)
            .kill_on_drop(true)
            .output();
        let output = tokio::time::timeout(Duration::from_secs(60), probe)
            .await
            .unwrap()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let result: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(result["passed"], true);
        let after_close = restored.get(&format!("/threads/{thread}")).await;
        let content = |thread: &Value| {
            thread["thread"]["messages"].as_array().unwrap().iter()
            .map(|message| json!({"id":message["id"],"body":message["body"],"author":message["author"]}))
            .collect::<Vec<_>>()
        };
        assert_eq!(
            content(&view),
            content(&after_close),
            "UI close must not add or change messages; reading may update seen metadata"
        );
        view = after_close;
        restored.wait_idle(thread).await;
        println!(
            "Actual browser Close the review sent no reply; Codex thread remained unchanged and idle"
        );
    }
    let empty = restored.http.post(format!("{}/messages/{review}/reply", restored.endpoint))
        .json(&json!({"serverSession":restored.session,"idempotency_key":"empty-send","words":"","questions":[],"annotation_ids":[]}))
        .send().await.unwrap();
    assert!(empty.status().is_client_error());
    let unchanged = restored.get(&format!("/threads/{thread}")).await;
    assert_eq!(view["thread"]["messages"], unchanged["thread"]["messages"]);
    let approved = restored
        .post(
            &format!("/messages/{review}/reply"),
            json!({
                "idempotency_key":"plain-approval","words":"I approved your review.",
                "review_verdict":"approved","questions":[],"annotation_ids":[]
            }),
        )
        .await;
    assert_eq!(approved["reply"]["review_verdict"]["comments"], 0);
    let acknowledged = restored
        .wait_answer(thread, "TESSERA_NATIVE_APPROVED")
        .await;
    restored.wait_idle(thread).await;
    assert_eq!(acknowledged["author"]["session"], session);
    assert_eq!(
        std::fs::read_to_string(repo.join("example.txt")).unwrap(),
        "after\n"
    );
    let notes = "Change example.txt to final followed by a newline. Do not modify other files or commit. Reply in this Inbox thread with exactly TESSERA_NOTES_FIXED when done.";
    restored.post(&format!("/messages/{review}/guide/annotations"), json!({"annotation":{
        "id":"approval-note","type":"comment","scope":"line","filePath":"example.txt","side":"new",
        "lineStart":1,"lineEnd":1,"text":notes,"selectedText":"after","createdAt":2
    }})).await;
    let with_notes = restored.post(&format!("/messages/{review}/reply"), json!({
        "idempotency_key":"approval-with-notes","words":"I approved your review with a comment. Please process the requested note now.",
        "review_verdict":"approved","feedback":notes,"questions":[],"annotation_ids":["approval-note"]
    })).await;
    assert_eq!(with_notes["reply"]["review_verdict"]["comments"], 1);
    let notes_fixed = restored.wait_answer(thread, "TESSERA_NOTES_FIXED").await;
    restored.wait_idle(thread).await;
    assert_eq!(notes_fixed["author"]["session"], session);
    assert_eq!(
        std::fs::read_to_string(repo.join("example.txt")).unwrap(),
        "final\n"
    );
    assert_eq!(
        git::inspect(&config.tools.git, &repo).await.unwrap().head,
        before.head
    );
    git_run(&repo, &["diff", "--cached", "--exit-code"]);
    println!(
        "Verified native Codex line fix, same-thread revision, empty-send refusal, approval acknowledgment and approval-note fix in the exact session; optional UI-close probe, no remote publication test"
    );
}
