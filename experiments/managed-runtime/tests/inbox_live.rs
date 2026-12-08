//! Opt-in upstream compatibility tests. Provider tests require an additional explicit gate.
use reqwest::Method;
use serde_json::{Value, json};
use std::{path::Path, process::Command};
use tempfile::TempDir;
use tessera_review::{config::Config, git, inbox, store::Store};
use tessera_review::{opencode::Runtime, policy, store::Harness};

struct InboxCleanup {
    executable: std::path::PathBuf,
    directory: std::path::PathBuf,
}
impl Drop for InboxCleanup {
    fn drop(&mut self) {
        let _ = Command::new(&self.executable)
            .args(["inbox", "stop"])
            .env("PLANNOTATOR_DATA_DIR", &self.directory)
            .env("PLANNOTATOR_INBOX_CONNECT", "0")
            .env("PLANNOTATOR_INBOX_NOTES", "0")
            .output();
    }
}

fn git_command(repo: &Path, args: &[&str]) {
    let output = Command::new("git")
        .args(args)
        .current_dir(repo)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_SYSTEM", "/dev/null")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[tokio::test]
#[ignore = "Requires TESSERA_TEST_PLANNOTATOR pointing to Plannotator 0.29.25"]
async fn upstream_preview_survives_lost_receipt_and_stays_in_same_thread() {
    let executable =
        std::env::var_os("TESSERA_TEST_PLANNOTATOR").expect("Set TESSERA_TEST_PLANNOTATOR");
    let temp = TempDir::new().unwrap();
    let repo = temp.path().join("repo");
    std::fs::create_dir(&repo).unwrap();
    git_command(&repo, &["init", "-b", "main"]);
    git_command(&repo, &["config", "user.name", "Tessera Test"]);
    git_command(&repo, &["config", "user.email", "test@example.invalid"]);
    git_command(&repo, &["config", "core.hooksPath", "/dev/null"]);
    git_command(&repo, &["config", "commit.gpgsign", "false"]);
    std::fs::write(repo.join("example.txt"), "before\n").unwrap();
    git_command(&repo, &["add", "."]);
    git_command(&repo, &["commit", "-m", "Initial"]);
    git_command(&repo, &["switch", "-c", "task/preview"]);
    let directory = temp.path().join("inbox-data");
    let mut config = Config::default();
    config.tools.plannotator = executable.into();
    config.inbox.data_dir = Some(directory.clone());
    let _cleanup = InboxCleanup {
        executable: config.tools.plannotator.clone(),
        directory: directory.clone(),
    };
    assert_eq!(
        inbox::start(&config, &directory).await.unwrap()["running"],
        true
    );
    let brief = inbox::call(
        &config,
        &directory,
        "get_guide_brief",
        serde_json::json!({}),
    )
    .await
    .unwrap();
    assert!(brief.get("output_schema").is_some());
    let worktree = git::inspect(&config.tools.git, &repo).await.unwrap();
    let base = git::base(&config.tools.git, &repo, "main").await.unwrap();
    let state = temp.path().join("state");
    let mut store = Store::open(&state).unwrap();
    let task = store
        .create("Preview integration", &worktree, "main", &base)
        .unwrap();
    std::fs::write(repo.join("example.txt"), "first revision\n").unwrap();
    let captured = git::capture(&config.tools.git, &worktree, &base)
        .await
        .unwrap();
    let revision = store.capture(&task, &captured).unwrap();
    let first = store
        .prepare_preview(&revision.id, &directory, None)
        .unwrap();
    let response = inbox::call(&config, &directory, "submit_guide", first.request.clone())
        .await
        .unwrap();
    // Deliberately lose the response before writing its receipt locally.
    drop(store);
    let mut store = Store::open(&state).unwrap();
    let retried = store
        .prepare_preview(&revision.id, &directory, None)
        .unwrap();
    assert_eq!(first.request, retried.request);
    let replay = inbox::call(&config, &directory, "submit_guide", retried.request)
        .await
        .unwrap();
    assert_eq!(response["message_id"], replay["message_id"]);
    assert_eq!(replay["replayed"], true);
    store.confirm_preview(&revision.id, &replay).unwrap();
    std::fs::write(repo.join("example.txt"), "second revision\n").unwrap();
    let captured = git::capture(&config.tools.git, &worktree, &base)
        .await
        .unwrap();
    let revision2 = store.capture(&task, &captured).unwrap();
    let next = store
        .prepare_preview(&revision2.id, &directory, None)
        .unwrap();
    assert_eq!(next.request["reply_to"], response["message_id"]);
    let next_response = inbox::call(&config, &directory, "submit_guide", next.request)
        .await
        .unwrap();
    assert_eq!(next_response["thread_id"], response["thread_id"]);
    assert_ne!(
        next_response["guide"]["sha256"],
        response["guide"]["sha256"]
    );
    store
        .confirm_preview(&revision2.id, &next_response)
        .unwrap();
    let thread = inbox::call(
        &config,
        &directory,
        "read_thread",
        serde_json::json!({
            "thread_id":response["thread_id"],"format":"full"
        }),
    )
    .await
    .unwrap();
    assert_eq!(thread["thread"]["messages"].as_array().unwrap().len(), 2);
    assert!(
        thread["thread"]["messages"]
            .as_array()
            .unwrap()
            .iter()
            .all(|message| message["author"]["host"] == "tessera-preview")
    );
    // Exercise upstream on-demand restart, without login services or global configuration.
    let stopped = Command::new(&config.tools.plannotator)
        .args(["inbox", "stop"])
        .env("PLANNOTATOR_DATA_DIR", &directory)
        .output()
        .unwrap();
    assert!(stopped.status.success());
    let restored = inbox::call(
        &config,
        &directory,
        "read_thread",
        serde_json::json!({
            "thread_id":response["thread_id"],"format":"full"
        }),
    )
    .await
    .unwrap();
    assert_eq!(restored["thread"]["messages"].as_array().unwrap().len(), 2);
    println!(
        "Verified upstream preview publication, duplicate suppression, same-thread revisions, and restart recovery"
    );
}

async fn wait_idle(runtime: &Runtime, session: &str) -> Value {
    tokio::time::timeout(std::time::Duration::from_secs(120), async {
        loop {
            let state = runtime
                .api(Method::GET, &format!("/api/session/{session}"), None)
                .await
                .unwrap();
            let idle = state["time"]["idle"].as_f64().unwrap_or(0.0);
            let busy = state["time"]["busy"].as_f64().unwrap_or(0.0);
            if idle > busy {
                return state;
            }
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
    })
    .await
    .expect("OpenCode did not finish the test turn")
}

async fn wait_native_text(runtime: &Runtime, session: &str, marker: &str) {
    tokio::time::timeout(std::time::Duration::from_secs(120), async {
        loop {
            let messages = runtime
                .api(
                    Method::GET,
                    &format!("/api/session/{session}/message"),
                    None,
                )
                .await
                .unwrap();
            if messages.as_array().unwrap().iter().any(|m| {
                m["type"] == "assistant"
                    && m["content"].as_array().is_some_and(|parts| {
                        parts
                            .iter()
                            .any(|p| p["text"].as_str().is_some_and(|text| text.contains(marker)))
                    })
            }) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
    })
    .await
    .expect("Native OpenCode did not acknowledge the decision");
    assert_eq!(wait_idle(runtime, session).await["outcome"], "succeeded");
}

/// Real provider calls: opt in explicitly. The HTTP reply models the upstream
/// browser's Send action; this does not test a browser or remote phone access.
#[tokio::test]
#[ignore = "Requires TESSERA_TEST_OPENCODE, TESSERA_TEST_PLANNOTATOR and TESSERA_TEST_OPENAI=1; uses the existing OpenAI login"]
async fn native_opencode_plugin_delivers_feedback_to_the_exact_idle_session() {
    assert_eq!(std::env::var("TESSERA_TEST_OPENAI").as_deref(), Ok("1"));
    let temp = TempDir::new().unwrap();
    let repo = temp.path().join("repo");
    std::fs::create_dir(&repo).unwrap();
    git_command(&repo, &["init", "-b", "task/native-delivery"]);
    git_command(&repo, &["config", "user.name", "Tessera Test"]);
    git_command(&repo, &["config", "user.email", "test@example.invalid"]);
    git_command(&repo, &["config", "core.hooksPath", "/dev/null"]);
    git_command(&repo, &["config", "commit.gpgsign", "false"]);
    std::fs::write(repo.join("example.txt"), "before\n").unwrap();
    git_command(&repo, &["add", "."]);
    git_command(&repo, &["commit", "-m", "Initial test fixture"]);
    let mut config = Config::default();
    config.tools.opencode = std::env::var_os("TESSERA_TEST_OPENCODE")
        .expect("Set TESSERA_TEST_OPENCODE")
        .into();
    config.tools.plannotator = std::env::var_os("TESSERA_TEST_PLANNOTATOR")
        .expect("Set TESSERA_TEST_PLANNOTATOR")
        .into();
    let directory = temp.path().join("inbox");
    let _cleanup = InboxCleanup {
        executable: config.tools.plannotator.clone(),
        directory: directory.clone(),
    };
    let status = inbox::start(&config, &directory).await.unwrap();
    let mut candidate: Value =
        serde_json::from_str(&policy::render(&config, Harness::Opencode).unwrap().content).unwrap();
    let options = if std::env::var("TESSERA_TEST_OPENCODE_FULL_INBOX").as_deref() == Ok("1") {
        json!({})
    } else {
        json!({"mode":"review"})
    };
    candidate["plugins"] = json!([{"package":"@plannotator/opencode@0.29.25","options":options}]);
    // Keep real credentials in their native data directory; isolate configuration.
    candidate["policies"].as_array_mut().unwrap().extend([
        json!({"action":"provider.use","resource":"*","effect":"deny"}),
        json!({"action":"provider.use","resource":"openai","effect":"allow"}),
    ]);
    let profile = temp.path().join("config");
    std::fs::create_dir_all(profile.join("opencode")).unwrap();
    std::fs::write(
        profile.join("opencode/opencode.json"),
        serde_json::to_vec_pretty(&candidate).unwrap(),
    )
    .unwrap();
    let runtime = Runtime::start(
        &config.tools.opencode,
        &repo,
        &[
            ("XDG_CONFIG_HOME".into(), profile.into_os_string()),
            (
                "PLANNOTATOR_DATA_DIR".into(),
                directory.clone().into_os_string(),
            ),
            ("PLANNOTATOR_INBOX_TOOL".into(), "1".into()),
            ("PLANNOTATOR_OPENCODE_POSTINSTALL".into(), "0".into()),
            ("PLANNOTATOR_INBOX_CONNECT".into(), "0".into()),
            ("PLANNOTATOR_INBOX_NOTES".into(), "0".into()),
            ("PLANNOTATOR_BROWSER".into(), "none".into()),
            ("PLANNOTATOR_UPDATE_CHECK".into(), "0".into()),
            ("NO_ANON_PING".into(), "1".into()),
        ],
    )
    .await
    .unwrap();
    runtime
        .wait_permissions(&candidate["permissions"])
        .await
        .unwrap();
    runtime
        .wait_plugin("plannotator", "@plannotator/opencode@0.29.25", "0.29.25")
        .await
        .unwrap();
    let session = runtime
        .create_session("Tessera native delivery test")
        .await
        .unwrap();
    let unrelated = runtime
        .create_session("Tessera unrelated session")
        .await
        .unwrap();
    // Evaluate without executing Git. The same profile remains active for the model turns.
    let denied = runtime
        .api(
            Method::POST,
            &format!("/api/session/{session}/permission"),
            Some(json!({
                "action":"shell","resources":["git push origin HEAD"],"agent":"build"
            })),
        )
        .await
        .unwrap();
    assert_eq!(denied["effect"], "deny");
    runtime.api(Method::POST, &format!("/api/session/{session}/prompt"), Some(json!({
        "text":"Reply exactly TESSERA_PLUGIN_READY. Do not use tools now. Later Inbox feedback authorizes editing example.txt as requested, without commits or any other Git writes. For a later review approved without comments, acknowledge with exactly TESSERA_NATIVE_APPROVED and do not edit files. Process later explicitly requested review notes in this same session."
    }))).await.unwrap();
    assert_eq!(wait_idle(&runtime, &session).await["outcome"], "succeeded");
    let initial = runtime
        .api(
            Method::GET,
            &format!("/api/session/{session}/message"),
            None,
        )
        .await
        .unwrap();
    assert!(
        initial
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["model"]["providerID"] == "openai")
    );
    let before = git::inspect(&config.tools.git, &repo).await.unwrap();
    std::fs::write(repo.join("example.txt"), "broken\n").unwrap();
    let captured = git::capture(&config.tools.git, &before, &before.head)
        .await
        .unwrap();
    let guide = json!({"title":"Native delivery test","intent":"Review the captured task change.",
        "sections":[{"title":"Task change","overview":"Review example.txt.","diffs":[]}],"unplacedFiles":[]});
    let sent = inbox::call(&config, &directory, "submit_guide", json!({
        "project_path":repo,"agent_host":"opencode","agent_session":session,
        "agent_name":"OpenCode","subject":"Tessera delivery test","thread":"Tessera native delivery test",
        "body":"Ready for the isolated delivery test.","idempotency_key":"tessera-native-test-message",
            "guide":guide,"patch":String::from_utf8(captured.patch).unwrap()
    })).await.unwrap();
    let message = sent["message_id"].as_str().unwrap();
    let port = status["port"].as_u64().unwrap();
    let endpoint = format!("http://127.0.0.1:{port}/api/inbox");
    let http = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap();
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
    let comment_text = "Change this line to after (the word after followed by a newline). Do not modify anything else, do not commit, and reply TESSERA_FEEDBACK_FIXED when done.";
    let annotation: Value = http.post(format!("{endpoint}/messages/{message}/guide/annotations"))
        .json(&json!({"serverSession":list["serverSession"],"annotation":{
            "id":"tessera-line-1","type":"comment","scope":"line","filePath":"example.txt",
            "lineStart":1,"lineEnd":1,"side":"new","text":comment_text,"selectedText":"broken","createdAt":1
        }})).send().await.unwrap().error_for_status().unwrap().json().await.unwrap();
    assert_eq!(annotation["annotation"]["path"], "example.txt");
    assert_eq!(annotation["annotation"]["guide"]["line_start"], 1);
    assert_eq!(annotation["annotation"]["version"], sent["guide"]["sha256"]);
    // Same wire representation as the browser export, without asserting UI coverage.
    let feedback = format!(
        "# Feedback on the guided review\n\n## example.txt\n\n### Line 1 (new)\n\n{comment_text}\n\n**Highlighted text:**\n```\nbroken\n```"
    );
    let reply = json!({
        "serverSession":list["serverSession"],"idempotency_key":"tessera-native-test-reply",
        "words":"Please process the line comment on this captured review.",
        "feedback":feedback,"annotation_ids":["tessera-line-1"],"questions":[]
    });
    let response: Value = http
        .post(format!("{endpoint}/messages/{message}/reply"))
        .json(&reply)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    let reply_id = response["reply"]["id"]
        .as_str()
        .filter(|id| id.starts_with("msg_"))
        .expect("Inbox returned no reply identity");
    // Repeat the identical browser request: native idempotency, no custom queue.
    let replay: Value = http
        .post(format!("{endpoint}/messages/{message}/reply"))
        .json(&reply)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(Some(reply_id), replay["reply"]["id"].as_str());
    assert_eq!(replay["replayed"], true);
    tokio::time::timeout(std::time::Duration::from_secs(120), async {
        loop {
            let messages = runtime
                .api(
                    Method::GET,
                    &format!("/api/session/{session}/message"),
                    None,
                )
                .await
                .unwrap();
            if messages
                .as_array()
                .unwrap()
                .iter()
                .filter(|m| m["type"] == "assistant")
                .any(|m| {
                    m["content"].as_array().is_some_and(|parts| {
                        parts.iter().any(|part| {
                            part["text"]
                                .as_str()
                                .is_some_and(|text| text.contains("TESSERA_FEEDBACK_FIXED"))
                        })
                    })
                })
            {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        }
    })
    .await
    .expect("Native Inbox feedback did not produce the expected OpenCode response");
    assert_eq!(wait_idle(&runtime, &session).await["outcome"], "succeeded");
    assert_eq!(
        std::fs::read_to_string(repo.join("example.txt")).unwrap(),
        "after\n"
    );
    let after = git::inspect(&config.tools.git, &repo).await.unwrap();
    assert_eq!(
        before.head, after.head,
        "Feedback must not commit the fixture"
    );
    let next = git::capture(&config.tools.git, &after, &before.head)
        .await
        .unwrap();
    let settings = http
        .post(format!("{endpoint}/settings"))
        .json(&json!({"serverSession":list["serverSession"],"code_review":{"on":true}}))
        .send()
        .await
        .unwrap();
    assert!(settings.status().is_success());
    let second = inbox::call(&config, &directory, "submit_guide", json!({
        "project_path":repo,"agent_host":"opencode","agent_session":session,
        "agent_name":"OpenCode","reply_to":message,"body":"The line comment has been addressed.",
        "review":true,"guide":guide,"patch":String::from_utf8(next.patch).unwrap(),"idempotency_key":"tessera-native-second-revision"
    })).await.unwrap();
    assert_eq!(sent["thread_id"], second["thread_id"]);
    assert_ne!(sent["guide"]["sha256"], second["guide"]["sha256"]);
    let delivered = runtime
        .api(
            Method::GET,
            &format!("/api/session/{session}/message"),
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        delivered
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["type"] == "user"
                && m["text"]
                    .as_str()
                    .is_some_and(|text| text.contains(reply_id)))
            .count(),
        1,
        "This reply must occur once in the native session transcript"
    );
    let unrelated_messages = runtime
        .api(
            Method::GET,
            &format!("/api/session/{unrelated}/message"),
            None,
        )
        .await
        .unwrap();
    assert!(unrelated_messages.as_array().unwrap().is_empty());
    let review = second["message_id"].as_str().unwrap();
    if let Some(script) = std::env::var_os("TESSERA_TEST_INBOX_UI_CLOSE") {
        let artifacts = std::env::var_os("TESSERA_TEST_UI_ARTIFACTS")
            .expect("Set an artifact directory outside the checkout");
        let probe = tokio::process::Command::new("node")
            .arg(script)
            .arg(endpoint.trim_end_matches("/api/inbox"))
            .args([sent["thread_id"].as_str().unwrap(), review])
            .arg(artifacts)
            .kill_on_drop(true)
            .output();
        let output = tokio::time::timeout(std::time::Duration::from_secs(60), probe)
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
        let after_close = runtime
            .api(
                Method::GET,
                &format!("/api/session/{session}/message"),
                None,
            )
            .await
            .unwrap();
        assert_eq!(
            delivered, after_close,
            "UI close must not add a native agent turn"
        );
        assert_eq!(wait_idle(&runtime, &session).await["outcome"], "succeeded");
        println!(
            "Actual browser Close the review sent no reply; OpenCode transcript remained unchanged and idle"
        );
    }
    let empty = http.post(format!("{endpoint}/messages/{review}/reply"))
        .json(&json!({"serverSession":list["serverSession"],"idempotency_key":"empty-send","words":"","questions":[],"annotation_ids":[]}))
        .send().await.unwrap();
    assert!(empty.status().is_client_error());
    let after_empty = runtime
        .api(
            Method::GET,
            &format!("/api/session/{session}/message"),
            None,
        )
        .await
        .unwrap();
    assert_eq!(
        delivered, after_empty,
        "Empty Send must not add a native agent turn"
    );
    let approved: Value = http.post(format!("{endpoint}/messages/{review}/reply"))
        .json(&json!({"serverSession":list["serverSession"],"idempotency_key":"plain-approval",
            "words":"I approved your review.","review_verdict":"approved","questions":[],"annotation_ids":[]}))
        .send().await.unwrap().error_for_status().unwrap().json().await.unwrap();
    assert_eq!(approved["reply"]["review_verdict"]["comments"], 0);
    wait_native_text(&runtime, &session, "TESSERA_NATIVE_APPROVED").await;
    assert_eq!(
        std::fs::read_to_string(repo.join("example.txt")).unwrap(),
        "after\n"
    );
    let notes = "Change example.txt to final followed by a newline. Do not modify other files or commit. Reply with exactly TESSERA_NOTES_FIXED when done.";
    http.post(format!("{endpoint}/messages/{review}/guide/annotations"))
        .json(&json!({"serverSession":list["serverSession"],"annotation":{
            "id":"approval-note","type":"comment","scope":"line","filePath":"example.txt","side":"new",
            "lineStart":1,"lineEnd":1,"text":notes,"selectedText":"after","createdAt":2
        }}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    let with_notes: Value = http.post(format!("{endpoint}/messages/{review}/reply"))
        .json(&json!({"serverSession":list["serverSession"],"idempotency_key":"approval-with-notes",
            "words":"I approved your review with a comment. Please process the requested note now.",
            "review_verdict":"approved","feedback":notes,"questions":[],"annotation_ids":["approval-note"]}))
        .send().await.unwrap().error_for_status().unwrap().json().await.unwrap();
    assert_eq!(with_notes["reply"]["review_verdict"]["comments"], 1);
    wait_native_text(&runtime, &session, "TESSERA_NOTES_FIXED").await;
    assert_eq!(
        std::fs::read_to_string(repo.join("example.txt")).unwrap(),
        "final\n"
    );
    assert_eq!(
        git::inspect(&config.tools.git, &repo).await.unwrap().head,
        before.head
    );
    git_command(&repo, &["diff", "--cached", "--exit-code"]);
    for id in [&session, &unrelated] {
        runtime
            .api(Method::DELETE, &format!("/api/session/{id}"), None)
            .await
            .unwrap();
    }
    runtime.stop().await.unwrap();
    println!(
        "Verified native OpenCode line fix, same-thread revision, empty-send refusal, approval acknowledgment and approval-note fix in the exact session; optional UI-close probe, no remote publication test"
    );
}
