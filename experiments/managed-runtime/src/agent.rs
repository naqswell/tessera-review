//! Foreground task-session runner. Inbox ownership and durable wake are separate.
use crate::{
    codex_guard,
    config::{Config, Permission, Profile},
    git, guard, opencode, process, review,
    store::{Harness, ManagedSession, Store, Task},
};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

pub async fn resume(
    config: &Config,
    state: &Path,
    task_id: &str,
    prompt: &str,
    timeout: Duration,
) -> Result<Value> {
    let registry = Store::read_only(state)?;
    let task = registry.get(task_id)?;
    registry.managed_session(task_id)?;
    let harness = match task.harness.as_deref() {
        Some("codex") => Harness::Codex,
        Some("opencode") => Harness::Opencode,
        _ => bail!("Task has no supported assigned harness"),
    };
    execute(
        config,
        state,
        task_id,
        harness,
        Input::Prompt(prompt),
        timeout,
        true,
    )
    .await
}

pub async fn run(
    config: &Config,
    state: &Path,
    task_id: &str,
    harness: Harness,
    prompt: &str,
    timeout: Duration,
) -> Result<Value> {
    execute(
        config,
        state,
        task_id,
        harness,
        Input::Prompt(prompt),
        timeout,
        false,
    )
    .await
}

enum Input<'a> {
    Prompt(&'a str),
    Review(&'a review::Request<'a>),
}

pub async fn review_revision(
    config: &Config,
    state: &Path,
    revision_id: &str,
    wait: Duration,
    port: Option<u16>,
    timeout: Duration,
) -> Result<Value> {
    use sha2::{Digest, Sha256};
    if wait.is_zero() || wait > Duration::from_secs(86400) || port == Some(0) {
        bail!("Review wait must be 1..86400 seconds and an explicit port must be nonzero");
    }
    let store = Store::read_only(state)?;
    let revision = store.revision(revision_id)?;
    let task = store.get(&revision.task_id)?;
    store.managed_session(&task.id)?;
    let harness = match task.harness.as_deref() {
        Some("codex") => Harness::Codex,
        Some("opencode") => Harness::Opencode,
        _ => bail!("Task has no supported assigned harness"),
    };
    let patch = store.export(revision_id)?;
    if patch.is_empty() || format!("{:x}", Sha256::digest(&patch)) != revision.sha256 {
        bail!("Review patch is empty or differs from its stored digest");
    }
    std::str::from_utf8(&patch).context(
        "Static browser review requires a UTF-8 diff; byte-exact export remains available",
    )?;
    let request = review::Request {
        revision: &revision,
        patch: &patch,
        wait,
        port,
    };
    execute(
        config,
        state,
        &task.id,
        harness,
        Input::Review(&request),
        timeout,
        true,
    )
    .await
}

async fn execute(
    config: &Config,
    state: &Path,
    task_id: &str,
    harness: Harness,
    input: Input<'_>,
    timeout: Duration,
    continuing: bool,
) -> Result<Value> {
    if matches!(config.policy.profile, Profile::Strict) {
        bail!("Strict isolation is unavailable; refusing agent execution");
    }
    if config.policy.protected_branch_write != Permission::Deny {
        bail!("Managed launch supports protected_branch_write = deny only");
    }
    for (_, permission) in crate::policy::operations(config) {
        if permission == Permission::Ask {
            bail!(
                "Foreground runner has no approval UI; ask policies require a supported interactive adapter"
            );
        }
    }
    if matches!(&input,Input::Prompt(prompt) if prompt.trim().is_empty()) {
        bail!("Prompt must not be empty");
    }
    if timeout.is_zero() || timeout > Duration::from_secs(3600) {
        bail!("Timeout must be between 1 and 3600 seconds");
    }
    let mut resolved = config.clone();
    resolved.tools.git = process::resolve_executable(&config.tools.git)?;
    match harness {
        Harness::Codex => resolved.tools.codex = process::resolve_executable(&config.tools.codex)?,
        Harness::Opencode => {
            resolved.tools.opencode = process::resolve_executable(&config.tools.opencode)?
        }
    }
    if matches!(&input, Input::Review(_)) {
        resolved.tools.plannotator = process::resolve_executable(&config.tools.plannotator)?;
    }
    let config = &resolved;
    let task = Store::read_only(state)?.get(task_id)?;
    for path in [
        &config.tools.git,
        match harness {
            Harness::Codex => &config.tools.codex,
            Harness::Opencode => &config.tools.opencode,
        },
    ] {
        if path.starts_with(&task.worktree) || path.starts_with(&task.common_dir) {
            bail!(
                "Managed harness and Git executables must be outside the task worktree and metadata"
            );
        }
    }
    let branch = task
        .branch
        .strip_prefix("refs/heads/")
        .unwrap_or(&task.branch);
    let base = task
        .base_ref
        .strip_prefix("refs/heads/")
        .unwrap_or(&task.base_ref);
    let resolved_base = git::base_branch(&config.tools.git, &task.worktree, &task.base_ref).await?;
    if branch == base
        || resolved_base.as_deref() == Some(branch)
        || config
            .policy
            .protected_branches
            .iter()
            .any(|p| p.strip_prefix("refs/heads/").unwrap_or(p) == branch)
    {
        bail!(
            "Managed tasks must use a separate branch outside the selected base and protected branches"
        );
    }
    verify_identity(config, &task).await?;
    for path in [
        ".codex/config.toml",
        ".codex/hooks.json",
        "opencode.json",
        "opencode.jsonc",
        ".opencode",
    ] {
        if task.worktree.join(path).symlink_metadata().is_ok() {
            bail!(
                "Task contains local harness configuration ({path}); refusing an unverified configuration layer"
            );
        }
    }
    let executable = std::env::current_exe()?.canonicalize()?;
    let state = state.canonicalize()?;
    for path in [&state, &executable] {
        if path.starts_with(&task.worktree) || path.starts_with(&task.common_dir) {
            bail!(
                "Managed state and executable must be outside the task worktree and Git metadata"
            );
        }
    }
    let (tool, pin) = match harness {
        Harness::Codex => (&config.tools.codex, crate::compatibility::CODEX.cli),
        Harness::Opencode => (&config.tools.opencode, crate::compatibility::OPENCODE.cli),
    };
    let version = process::run(tool, &["--version".into()], None).await?;
    if !version.status.success() || String::from_utf8_lossy(&version.stdout).trim() != pin {
        bail!("Managed launch requires {pin}");
    }
    if matches!(harness, Harness::Codex) {
        let auth = codex_auth_file()?;
        if auth.starts_with(&task.worktree) || auth.starts_with(&task.common_dir) {
            bail!("Native Codex credentials must be outside the task worktree and metadata");
        }
    }
    if matches!(&input, Input::Review(_)) {
        if config.tools.plannotator.starts_with(&task.worktree)
            || config.tools.plannotator.starts_with(&task.common_dir)
        {
            bail!("Review executable must be outside task files and Git metadata");
        }
        let version = process::run(&config.tools.plannotator, &["--version".into()], None).await?;
        if !version.status.success()
            || String::from_utf8_lossy(&version.stdout).trim()
                != crate::compatibility::PLANNOTATOR.cli
        {
            bail!("Synchronous review requires the pinned Plannotator version");
        }
    }
    let continuation = if continuing {
        Some(Store::read_only(&state)?.managed_session(&task.id)?)
    } else {
        None
    };
    let environment = match harness {
        Harness::Codex => serde_json::json!({}),
        Harness::Opencode => opencode::storage_identity(&config.tools.opencode).await?,
    };
    if let Some(previous) = &continuation {
        if previous.assignment_version != task.assignment_version
            || Some(previous.session_id.as_str()) != task.session_id.as_deref()
            || Some(previous.harness.as_str()) != task.harness.as_deref()
        {
            bail!("Assignment changed during continuation preflight");
        }
        uuid::Uuid::parse_str(&previous.origin_run).context("Invalid managed origin run")?;
        if previous.harness != harness.as_str() {
            bail!("Assigned harness changed during continuation preflight");
        }
        if previous.environment != environment {
            bail!("Native storage environment changed; refusing to resume from a different store");
        }
        if matches!(harness, Harness::Codex) {
            uuid::Uuid::parse_str(&previous.session_id).context("Invalid managed Codex session")?;
            let home = state.join("runs").join(&previous.origin_run).join("codex");
            if home.canonicalize()? != home || !home.is_dir() {
                bail!("Managed Codex home moved or is unavailable");
            }
        }
    }
    let mut store = Store::open(&state)?;
    let run = match &continuation {
        Some(previous) => store.begin_resume(previous)?,
        None => store.begin_run(&task.id, harness)?,
    };
    store.run_environment(&run, &environment)?;
    let directory = state.join("runs").join(&run);
    if let Err(error) = std::fs::create_dir_all(&directory) {
        store.finish_run(&run, true)?;
        return Err(error.into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700))?;
    }
    // Starting/blocked records survive crashes. Never infer that a PID or lease
    // expired, and never adopt a recently active external session.
    let launch = Launch {
        config,
        state: &state,
        task: &task,
        run: &run,
        directory: &directory,
        executable: &executable,
        timeout,
        continuation: continuation.as_ref(),
    };
    let result:Result<Value>=async {
        let mut browser=None;
        let prompt=match &input {
            Input::Prompt(prompt)=>(*prompt).to_owned(),
            Input::Review(request)=> {
                let decision=review::wait(config,&task,harness,&run,&directory,request).await?;
                if decision["process_feedback"]!=true && decision["notify_approval"]!=true {return Ok(json!({"review":decision,"agent_started":false}));}
                let prompt=review::prompt(&task,request,&decision["feedback"])?;
                let purpose=if decision["notify_approval"]==true {"approval_notification"}else{"feedback_processing"};
                review::save(&directory.join("review-dispatch.json"),&json!({"schema_version":1,"state":"dispatch_started","purpose":purpose,"automatic_retry":false,"run":run,"revision":request.revision.id,"session":task.session_id}))?;
                eprintln!("Tessera: feedback saved; continuing {} session {}",harness.as_str(),task.session_id.as_deref().unwrap_or("unknown"));
                browser=Some(decision);
                prompt
            }
        };
        verify_identity(config,&task).await?;
        let native=match harness {
            Harness::Codex=>run_codex(&launch,&prompt,&mut store).await?,
            Harness::Opencode=>run_opencode(&launch,&prompt,&mut store).await?,
        };
        if let Some(mut browser)=browser {
            browser["agent_started"]=json!(true);
            review::save(&directory.join("review-agent-result.json"),&native)?;
            verify_identity(config,&task).await?;
            let tree=git::inspect(&config.tools.git,&task.worktree).await?;
            let captured=git::capture(&config.tools.git,&tree,&task.base_oid).await?;
            let notification=browser["notify_approval"]==true;
            let purpose=if notification {"approval_notification"}else{"feedback_processing"};
            let reviewed_hash=match &input {Input::Review(request)=>request.revision.sha256.as_str(),_=>unreachable!()};
            let unchanged=captured.sha256==reviewed_hash;
            if notification && unchanged {
                review::save(&directory.join("review-processing-result.json"),&json!({"schema_version":1,"purpose":purpose,"native_turn_completed":true,"worktree_differs_from_reviewed_revision":false,"next_revision_created":false}))?;
                return Ok(json!({"review":browser,"agent_started":true,"purpose":purpose,"native":native,"next_revision":null,"review_directory":directory}));
            }
            let next=store.capture(&task,&captured)?;
            review::save(&directory.join("review-next-revision.json"),&serde_json::to_value(&next)?)?;
            review::save(&directory.join("review-processing-result.json"),&json!({"schema_version":1,"purpose":purpose,"native_turn_completed":true,"worktree_differs_from_reviewed_revision":!unchanged,"next_revision_created":true}))?;
            return Ok(json!({"review":browser,"agent_started":true,"purpose":purpose,"native":native,"next_revision":next,"next_revision_accepted":false,"review_directory":directory}));
        }
        Ok(native)
    }.await;
    match result {
        Ok(value) => {
            store.finish_run(&run, true)?;
            Ok(
                json!({"run":run,"task":task.id,"harness":harness,"result":value,"scope":"foreground_session_baseline","continued":continuing,"inbox_delivery_enabled":false,"strict_isolation":false,"protection_limitations":["arbitrary scripts, interpreters, aliases, alternate executables and hosting APIs retain host-user authority","guard tampering, unloading and unsupported tool paths are outside the verified boundary","already-running or detached descendants are not revoked","ask approvals and failed-run recovery are not supported by this foreground runner"]}),
            )
        }
        Err(error) => {
            store.finish_run(&run, false)?;
            Err(error.context(format!("Run {run} remains blocked; no automatic ownership release after uncertain execution")))
        }
    }
}

struct Launch<'a> {
    config: &'a Config,
    state: &'a Path,
    task: &'a Task,
    run: &'a str,
    directory: &'a Path,
    executable: &'a Path,
    timeout: Duration,
    continuation: Option<&'a ManagedSession>,
}

fn codex_auth_file() -> Result<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::home_dir().map(|p| p.join(".codex")))
        .context("Cannot locate native Codex home")?
        .join("auth.json")
        .canonicalize()
        .context("Foreground Codex requires an existing native file-backed login")
}

async fn verify_identity(config: &Config, task: &Task) -> Result<()> {
    let actual = git::inspect(&config.tools.git, &task.worktree).await?;
    if actual.path != task.worktree
        || actual.common_dir != task.common_dir
        || actual.branch != task.branch
    {
        bail!("Task worktree or branch differs from its registration");
    }
    Ok(())
}

async fn interrupted<F, T>(timeout: Duration, future: F) -> Result<T>
where
    F: std::future::Future<Output = Result<T>>,
{
    tokio::select! {
        result=tokio::time::timeout(timeout,future)=>result.context("Managed turn timed out")?,
        signal=tokio::signal::ctrl_c()=> { signal?; bail!("Managed turn interrupted"); }
    }
}

async fn run_codex(launch: &Launch<'_>, prompt: &str, store: &mut Store) -> Result<Value> {
    let Launch {
        config,
        state,
        task,
        run,
        directory,
        executable,
        timeout,
        continuation,
    } = *launch;

    let home = match continuation {
        Some(previous) => state.join("runs").join(&previous.origin_run).join("codex"),
        None => directory.join("codex"),
    };
    if continuation.is_none() {
        std::fs::create_dir(&home)?;
        let auth = codex_auth_file()?;
        #[cfg(unix)]
        std::os::unix::fs::symlink(auth, home.join("auth.json"))?;
        #[cfg(not(unix))]
        {
            let _ = auth;
            bail!("Codex login linking has not been validated on this platform");
        }
    }
    let binding = directory.join("binding.json");
    std::fs::write(
        &binding,
        serde_json::to_vec_pretty(&codex_guard::Binding {
            task: task.id.clone(),
            run: run.to_owned(),
            state_dir: state.to_owned(),
            config: config.clone(),
        })?,
    )?;
    let command = codex_guard::command(executable, &binding)?;
    let hooks = json!({"PreToolUse":[{"hooks":[{"type":"command","command":command,"timeout":10,"onFailure":"block"}]}]});
    let profile = json!({"approval_policy":"never","sandbox_mode":"workspace-write","cli_auth_credentials_store":"file",
        "features":{"hooks":true,"apps":false,"plugins":false},"agents":{"enabled":false},"hooks":hooks});
    let serialized = toml::to_string_pretty(&profile)?;
    std::fs::write(directory.join("runtime-config.toml"), &serialized)?;
    std::fs::write(home.join("config.toml"), serialized)?;
    std::fs::create_dir_all(home.join("rules"))?;
    let rules = crate::policy::render(config, Harness::Codex)?.content;
    std::fs::write(directory.join("runtime.rules"), &rules)?;
    std::fs::write(home.join("rules/tessera.rules"), rules)?;
    let stderr = std::fs::File::create(directory.join("stderr.log"))?;
    let mut command = tokio::process::Command::new(&config.tools.codex);
    command.args([
        "--no-daemon",
        "--dangerously-bypass-hook-trust",
        "exec",
        "--strict-config",
        "--json",
        "--color",
        "never",
    ]);
    if let Some(previous) = continuation {
        command.args(["resume", previous.session_id.as_str()]);
    }
    command.arg("-");
    let mut child = command
        .current_dir(&task.worktree)
        .env("CODEX_HOME", &home)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR")
        .env_remove("GIT_NAMESPACE")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(stderr)
        .kill_on_drop(true)
        .spawn()
        .context("Cannot start managed Codex")?;
    let result = interrupted(timeout, async {
        let mut input = child.stdin.take().context("Codex has no input pipe")?;
        input.write_all(prompt.as_bytes()).await?;
        input.shutdown().await?;
        drop(input);
        let mut lines =
            tokio::io::BufReader::new(child.stdout.take().context("Codex has no event pipe")?)
                .lines();
        let mut session = None;
        let mut completed = false;
        let mut answer = String::new();
        while let Some(line) = lines.next_line().await? {
            let event: Value =
                serde_json::from_str(&line).context("Codex emitted a non-JSON event")?;
            match event["type"].as_str() {
                Some("thread.started") => {
                    if session.is_some() {
                        bail!("Codex changed thread during managed launch");
                    }
                    let id = event["thread_id"]
                        .as_str()
                        .context("Missing Codex thread ID")?;
                    uuid::Uuid::parse_str(id).context("Invalid Codex thread ID")?;
                    if continuation.is_some_and(|p| p.session_id != id) {
                        bail!("Codex resumed another session; refusing its tools");
                    }
                    verify_identity(config, task).await?;
                    store.bind_run(run, id)?;
                    session = Some(id.to_owned());
                }
                Some("turn.completed") => completed = true,
                Some("turn.failed") => {
                    bail!("Native Codex turn failed; inspect the private run logs")
                }
                Some("item.completed") if event["item"]["type"] == "agent_message" => {
                    answer = event["item"]["text"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned()
                }
                _ => {}
            }
        }
        let status = child.wait().await?;
        if !status.success() || !completed || session.is_none() {
            bail!("Codex did not complete a bound turn; inspect the private run logs");
        }
        Ok(json!({"session":session,"outcome":"succeeded","answer":answer}))
    })
    .await;
    if result.is_err() {
        let _ = child.kill().await;
        let _ = child.wait().await;
    }
    result
}

async fn run_opencode(launch: &Launch<'_>, prompt: &str, store: &mut Store) -> Result<Value> {
    let Launch {
        config,
        state,
        task,
        run,
        directory,
        executable,
        timeout,
        continuation,
    } = *launch;

    // A synthetic binding only prepares the fail-closed hook. No model turn can
    // run until create_session returns and the live assignment is committed.
    let mut candidate = store.get(&task.id)?;
    candidate.harness = Some("opencode".to_owned());
    if continuation.is_none() {
        candidate.session_id = Some("ses_pending".to_owned());
        candidate.assignment_version += 1;
    }
    let prepared = guard::prepare(
        config,
        &candidate,
        state,
        executable,
        &directory.join("profile"),
    )
    .await?;
    let profile_path = prepared.config_home.join("opencode/opencode.json");
    let mut profile: Value = serde_json::from_slice(&std::fs::read(&profile_path)?)?;
    // Foreground runs authorize ordinary task edits/checks. The hook retains
    // all native Git denies and live task/path checks.
    profile["permissions"][0]["effect"] = json!("allow");
    profile["permissions"][1]["effect"] = json!("allow");
    std::fs::write(&profile_path, serde_json::to_vec_pretty(&profile)?)?;
    let runtime = opencode::Runtime::start(
        &config.tools.opencode,
        &task.worktree,
        &[(
            "XDG_CONFIG_HOME".into(),
            prepared.config_home.clone().into_os_string(),
        )],
    )
    .await?;
    let result = interrupted(timeout, async {
        runtime.wait_permissions(&profile["permissions"]).await?;
        runtime
            .wait_local_plugin("tessera.task-guard", &prepared.plugin)
            .await?;
        let session = match continuation {
            Some(previous) => runtime.resume_session(&previous.session_id).await?,
            None => runtime.create_session(&task.name).await?,
        };
        let before = runtime
            .api(
                reqwest::Method::GET,
                &format!("/api/session/{session}"),
                None,
            )
            .await?;
        let previous_idle = before["time"]["idle"].as_f64().unwrap_or(0.0);
        verify_identity(config, task).await?;
        let assigned = store.bind_run(run, &session)?;
        let mut binding: Value = serde_json::from_slice(&std::fs::read(&prepared.binding)?)?;
        binding["session"] = json!(session);
        binding["assignment_version"] = json!(assigned.assignment_version);
        binding["run"] = json!(run);
        std::fs::write(&prepared.binding, serde_json::to_vec_pretty(&binding)?)?;
        // Evaluate effective decisions before any model call; never execute probes.
        let mut probes = vec![(
            "git update-ref refs/heads/main HEAD".to_owned(),
            Permission::Deny,
        )];
        probes.extend(
            crate::policy::operations(config)
                .into_iter()
                .map(|(args, permission)| (format!("git {}", args.join(" ")), permission)),
        );
        for (command, permission) in probes {
            let expected = if permission == Permission::Allow {
                "allow"
            } else {
                "deny"
            };
            let effect = runtime
                .api(
                    reqwest::Method::POST,
                    &format!("/api/session/{session}/permission"),
                    Some(json!({"action":"shell","resources":[command],"agent":"build"})),
                )
                .await?;
            if effect["effect"] != expected {
                bail!("OpenCode did not apply the configured Git decision for {command}");
            }
        }
        runtime
            .api(
                reqwest::Method::POST,
                &format!("/api/session/{session}/prompt"),
                Some(json!({"text":prompt})),
            )
            .await?;
        loop {
            let result = runtime
                .api(
                    reqwest::Method::GET,
                    &format!("/api/session/{session}"),
                    None,
                )
                .await?;
            if result["time"]["idle"].as_f64().unwrap_or(0.0) > previous_idle
                && result["time"]["idle"].as_f64().unwrap_or(0.0)
                    > result["time"]["busy"].as_f64().unwrap_or(0.0)
            {
                if result["outcome"] != "succeeded" {
                    bail!("OpenCode turn did not succeed");
                }
                let answer = runtime.latest_answer(&session).await?;
                return Ok(json!({"session":session,"outcome":"succeeded","answer":answer}));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    })
    .await;
    let cleanup = runtime.stop().await;
    match result {
        Ok(value) => {
            cleanup?;
            Ok(value)
        }
        Err(error) => Err(error),
    }
}
