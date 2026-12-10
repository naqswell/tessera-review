//! Foreground final-result interoperability. Native Inbox owns sessions and delivery.
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::{
    ffi::{OsStr, OsString},
    fs::{self, File, OpenOptions},
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    process::{ExitCode, ExitStatus, Output, Stdio},
    time::{Duration, SystemTime},
};
use tokio::process::Command;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Target {
    pub(crate) host: String,
    pub(crate) session: String,
}

#[derive(Clone, Deserialize, Serialize)]
struct Binding {
    version: u8,
    worktree: String,
    to: Target,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    thread_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pending_receipt: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Request {
    to: Target,
    body: String,
    idempotency_key: String,
}

#[derive(Deserialize, Serialize)]
struct Receipt {
    version: u8,
    worktree: String,
    status: String,
    #[serde(default)]
    decision: Value,
    request: Request,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    thread_id: Option<String>,
    // Keep the existing on-disk reply_to key, including explicit null: retries
    // must not switch from a new-message endpoint to a reply endpoint.
    #[serde(flatten)]
    extra: Map<String, Value>,
}

pub(crate) fn state_dir() -> Result<PathBuf> {
    let folder = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/state")))
        .context("HOME or XDG_STATE_HOME is required")?;
    ensure!(folder.is_absolute(), "XDG_STATE_HOME must be absolute");
    Ok(folder.join("tessera/review"))
}

fn binding_file(root: &str) -> Result<PathBuf> {
    let hash: String = Sha256::digest(root.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(state_dir()?.join("bindings").join(format!("{hash}.json")))
}

fn read_binding(root: &str) -> Result<Option<Binding>> {
    let file = binding_file(root)?;
    if !file.exists() {
        return Ok(None);
    }
    let value: Binding = serde_json::from_slice(&fs::read(&file)?)
        .context("Invalid agent assignment; select it again with pln agent")?;
    ensure!(
        value.version == 1
            && value.worktree == root
            && !value.to.host.is_empty()
            && !value.to.session.is_empty(),
        "Invalid worktree agent assignment"
    );
    Ok(Some(value))
}

pub(crate) fn assigned_target(root: &str) -> Result<Option<Target>> {
    Ok(read_binding(root)?.map(|binding| binding.to))
}

pub(crate) fn pending_receipt(root: &str) -> Result<Option<String>> {
    Ok(read_binding(root)?.and_then(|binding| binding.pending_receipt))
}

pub(crate) fn clear_pending_receipt(root: &str, receipt: &Path) -> Result<()> {
    let _lock = assignment_lock(root)?;
    if let Some(mut binding) = read_binding(root)?
        && binding
            .pending_receipt
            .as_deref()
            .is_some_and(|saved| same_receipt(saved, receipt))
    {
        binding.pending_receipt = None;
        save(&binding_file(root)?, &binding)?;
    }
    Ok(())
}

#[derive(Debug)]
pub(crate) struct ReceiptState {
    pub(crate) status: String,
}

pub(crate) fn receipt_state(file: &Path) -> Result<ReceiptState> {
    let packet: Receipt = serde_json::from_slice(&fs::read(file)?)?;
    Ok(ReceiptState {
        status: packet.status,
    })
}

/// Persist a person-message batch before any network attempt, so a repeated
/// send can reuse the exact same native key and receipt.
pub(crate) fn write_outgoing(
    root: &str,
    file: &Path,
    to: &Target,
    body: String,
    idempotency_key: String,
    decision: Value,
) -> Result<()> {
    ensure!(
        !to.host.is_empty()
            && !to.session.is_empty()
            && !body.trim().is_empty()
            && idempotency_key.starts_with("tessera-review-"),
        "Invalid outgoing message"
    );
    let packet = Receipt {
        version: 1,
        worktree: root.to_owned(),
        status: "unconfirmed".into(),
        decision,
        request: Request {
            to: to.clone(),
            body,
            idempotency_key,
        },
        thread_id: None,
        extra: Map::new(),
    };
    save(file, &packet)
}

pub(crate) async fn deliver_receipt(native: &OsStr, file: &Path, root: &str) -> Result<()> {
    let mut packet: Receipt = serde_json::from_slice(&fs::read(file)?)?;
    deliver(native, file, &mut packet, root).await?;
    Ok(())
}

pub(crate) fn parent_dir(file: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(file.parent().context("State file has no parent")?)?;
    Ok(())
}

pub(crate) fn save(file: &Path, value: &impl Serialize) -> Result<()> {
    parent_dir(file)?;
    let mut temporary =
        tempfile::NamedTempFile::new_in(file.parent().context("State file has no parent")?)?;
    serde_json::to_writer_pretty(temporary.as_file_mut(), value)?;
    writeln!(temporary.as_file_mut())?;
    temporary.persist(file).map_err(|error| error.error)?;
    Ok(())
}

fn assignment_lock(root: &str) -> Result<File> {
    let file = binding_file(root)?.with_extension("lock");
    parent_dir(&file)?;
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let lock = options.open(file)?;
    lock.try_lock()
        .context("Another feedback operation is in progress for this worktree; retry later")?;
    Ok(lock)
}

fn valid_thread(thread: &str) -> bool {
    !thread.is_empty()
        && thread
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn same_receipt(saved: &str, file: &Path) -> bool {
    fs::canonicalize(saved)
        .ok()
        .zip(fs::canonicalize(file).ok())
        .is_some_and(|(a, b)| a == b)
}

fn remember_thread(root: &str, target: &Target, receipt: &Path, thread: &str) -> Result<()> {
    ensure!(
        valid_thread(thread),
        "Invalid native discussion id; assignment not changed"
    );
    if let Some(mut binding) = read_binding(root)?.filter(|binding| binding.to == *target) {
        binding.thread_id = Some(thread.to_owned());
        if binding
            .pending_receipt
            .as_deref()
            .is_some_and(|saved| same_receipt(saved, receipt))
        {
            binding.pending_receipt = None;
        }
        save(&binding_file(root)?, &binding)?;
    }
    Ok(())
}

fn prior_thread(root: &str, target: &Target) -> Result<Option<String>> {
    let folder = state_dir()?.join("receipts");
    if !folder.exists() {
        return Ok(None);
    }
    let mut files = fs::read_dir(folder)?.collect::<io::Result<Vec<_>>>()?;
    files.sort_by_key(|file| {
        std::cmp::Reverse(
            file.metadata()
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH),
        )
    });
    for file in files {
        if file.path().extension() != Some(OsStr::new("json")) {
            continue;
        }
        let packet: Receipt = serde_json::from_slice(&fs::read(file.path())?)?;
        if packet.worktree == root && packet.status == "accepted" && packet.request.to == *target {
            return Ok(packet.thread_id);
        }
    }
    Ok(None)
}

async fn output(program: &OsStr, args: &[OsString], seconds: u64) -> Result<Output> {
    let mut command = Command::new(program);
    command.args(args).stdin(Stdio::null()).kill_on_drop(true);
    Ok(
        tokio::time::timeout(Duration::from_secs(seconds), command.output())
            .await
            .context("Native/Git probe timed out")??,
    )
}

fn strings(values: &[&str]) -> Vec<OsString> {
    values.iter().map(OsString::from).collect()
}

pub(crate) async fn worktree(directory: Option<&OsStr>) -> Result<String> {
    let cwd = directory
        .map(OsString::from)
        .unwrap_or(std::env::current_dir()?.into_os_string());
    let result = output(
        OsStr::new("git"),
        &[
            strings(&["-C"]),
            vec![cwd],
            strings(&["rev-parse", "--show-toplevel"]),
        ]
        .concat(),
        10,
    )
    .await?;
    ensure!(
        result.status.success(),
        "Select a Git worktree before assigning an agent"
    );
    let text = String::from_utf8(result.stdout)?;
    let root = fs::canonicalize(text.trim())?;
    Ok(root
        .to_str()
        .context("Worktree path must be UTF-8")?
        .to_owned())
}

async fn common(root: &str) -> Result<Option<PathBuf>> {
    let result = output(
        OsStr::new("git"),
        &strings(&[
            "-C",
            root,
            "rev-parse",
            "--path-format=absolute",
            "--git-common-dir",
        ]),
        10,
    )
    .await?;
    if !result.status.success() {
        return Ok(None);
    }
    Ok(Some(fs::canonicalize(
        String::from_utf8(result.stdout)?.trim(),
    )?))
}

struct Inbox {
    client: reqwest::Client,
    base: String,
}

impl Inbox {
    async fn new(native: &OsStr) -> Result<Self> {
        let result = output(native, &strings(&["inbox", "status", "--json"]), 15).await?;
        ensure!(
            result.status.success(),
            "Start the native Plannotator Inbox and connect your agent first"
        );
        let status: Value = serde_json::from_slice(&result.stdout)?;
        let port = status["port"]
            .as_u64()
            .context("Native Inbox has no port")?;
        ensure!(
            status["running"] == true && (1..=65535).contains(&port),
            "Native Inbox is not running"
        );
        Ok(Self {
            base: format!("http://127.0.0.1:{port}"),
            client: reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(15))
                .build()?,
        })
    }

    async fn request(&self, route: &str, body: Option<Value>) -> Result<Value> {
        let url = format!("{}/api/inbox{route}", self.base);
        let request = if let Some(body) = body {
            self.client.post(url).json(&body)
        } else {
            self.client.get(url)
        };
        let response = request
            .send()
            .await
            .context("Native Inbox delivery could not be confirmed")?;
        let status = response.status();
        let bytes = response.bytes().await?;
        ensure!(
            status.is_success(),
            "Native Inbox refused delivery ({status}): {}",
            String::from_utf8_lossy(&bytes[..bytes.len().min(4096)])
        );
        Ok(serde_json::from_slice(&bytes)?)
    }

    async fn candidates(&self, root: &str) -> Result<Vec<Value>> {
        let owner = common(root).await?;
        let sessions = self.request("/sessions", None).await?;
        let mut rows = Vec::new();
        for group in sessions["projects"]
            .as_array()
            .context("Invalid native session list")?
        {
            let folder = group["project"]["root"]
                .as_str()
                .context("Native project has no root")?;
            if owner.is_none() || common(folder).await? != owner {
                continue;
            }
            for session in group["sessions"]
                .as_array()
                .context("Invalid native session group")?
            {
                let mut row = session.clone();
                row["project"] = group["project"].clone();
                rows.push(row);
            }
        }
        Ok(rows)
    }
}

fn assigned_live(rows: &[Value], target: &Target) -> bool {
    rows.iter()
        .any(|row| row["host"] == target.host && row["session"] == target.session)
}

fn valid_identity(value: &str, limit: usize) -> bool {
    !value.is_empty()
        && value.len() <= limit
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.' | ':')
        })
}

async fn agent(native: &OsStr, args: &[OsString]) -> Result<i32> {
    let root = worktree(None).await?;
    let file = binding_file(&root)?;
    if args == strings(&["--clear"]) {
        let _lock = assignment_lock(&root)?;
        if file.exists() {
            fs::remove_file(file)?;
        }
        println!("Agent assignment cleared for this worktree.");
        return Ok(0);
    }
    if args.len() == 3 && args[0] == OsStr::new("--bind") {
        let host = args[1].to_str().context("Invalid host")?;
        let session = args[2].to_str().context("Invalid session")?;
        ensure!(
            valid_identity(host, 64),
            "Invalid host; use letters, digits, -_.: only"
        );
        ensure!(
            valid_identity(session, 256),
            "Invalid session; use letters, digits, -_.: only"
        );
        let target = Target {
            host: host.to_owned(),
            session: session.to_owned(),
        };
        let _lock = assignment_lock(&root)?;
        let current = read_binding(&root)?;
        let mut binding = current
            .as_ref()
            .filter(|binding| binding.to == target)
            .cloned()
            .unwrap_or(Binding {
                version: 1,
                worktree: root.clone(),
                to: target,
                thread_id: None,
                pending_receipt: None,
            });
        if let Some(current) = current {
            binding.thread_id = current.thread_id;
        }
        save(&file, &binding)?;
        super::turn::clear_diagnostic(&root);
        println!(
            "Agent assignment: {} {} (this worktree only; Last Turn uses this exact session).",
            binding.to.host, binding.to.session
        );
        return Ok(0);
    }
    let inbox = Inbox::new(native).await?;
    let rows = inbox.candidates(&root).await?;
    let current = read_binding(&root)?;
    if args == strings(&["--json"]) {
        println!(
            "{}",
            json!({"worktree":root,"current":current,"agents":rows})
        );
        return Ok(0);
    }
    let target = if args.len() == 2 {
        let target = Target {
            host: args[0].to_str().context("Invalid host")?.to_owned(),
            session: args[1].to_str().context("Invalid session")?.to_owned(),
        };
        ensure!(
            assigned_live(&rows, &target),
            "That exact agent session is not connected; nothing assigned"
        );
        target
    } else if args.is_empty() && io::stdin().is_terminal() {
        ensure!(
            !rows.is_empty(),
            "No connected agent sessions; make a native Inbox call from the intended agent first"
        );
        for (index, row) in rows.iter().enumerate() {
            println!(
                "{}: {} · {} · {} · {}",
                index + 1,
                row["host"].as_str().unwrap_or("Agent"),
                row["label"].as_str().unwrap_or(""),
                row["worktree"]
                    .as_str()
                    .or(row["project"]["root"].as_str())
                    .unwrap_or(""),
                row["session"].as_str().unwrap_or("")
            );
        }
        print!("Send feedback from this worktree to [number]: ");
        io::stdout().flush()?;
        let mut choice = String::new();
        io::stdin().read_line(&mut choice)?;
        let index: usize = choice
            .trim()
            .parse()
            .context("No agent selected; nothing assigned")?;
        ensure!(
            (1..=rows.len()).contains(&index),
            "No agent selected; nothing assigned"
        );
        Target {
            host: rows[index - 1]["host"]
                .as_str()
                .context("Invalid native host")?
                .to_owned(),
            session: rows[index - 1]["session"]
                .as_str()
                .context("Invalid native session")?
                .to_owned(),
        }
    } else {
        bail!("Usage: pln agent [--json | --clear | --bind HOST SESSION | HOST SESSION]")
    };
    let _lock = assignment_lock(&root)?;
    let current = read_binding(&root)?;
    let mut binding = current
        .as_ref()
        .filter(|b| b.to == target)
        .cloned()
        .unwrap_or(Binding {
            version: 1,
            worktree: root.clone(),
            to: target,
            thread_id: None,
            pending_receipt: None,
        });
    if let Some(current) = current {
        binding.thread_id = current.thread_id;
    }
    save(&file, &binding)?;
    super::turn::clear_diagnostic(&root);
    println!(
        "Feedback recipient: {} {} (this worktree only).",
        binding.to.host, binding.to.session
    );
    Ok(0)
}

async fn deliver(native: &OsStr, file: &Path, packet: &mut Receipt, root: &str) -> Result<i32> {
    ensure!(
        packet.version == 1 && packet.worktree == root,
        "This receipt does not belong to the current worktree"
    );
    ensure!(
        !packet.request.to.host.is_empty()
            && !packet.request.to.session.is_empty()
            && !packet.request.body.trim().is_empty()
            && packet
                .request
                .idempotency_key
                .starts_with("tessera-review-"),
        "Invalid receipt request"
    );
    let _lock = assignment_lock(root)?;
    if packet.status == "accepted" {
        remember_thread(
            root,
            &packet.request.to,
            file,
            packet
                .thread_id
                .as_deref()
                .context("Accepted receipt has no discussion")?,
        )?;
        eprintln!("Native Inbox already accepted this feedback; nothing resent.");
        return Ok(0);
    }
    ensure!(packet.status == "unconfirmed", "Invalid receipt status");
    let inbox = Inbox::new(native).await?;
    let mut binding = read_binding(root)?
        .context("The worktree assignment changed; receipt retained without sending")?;
    ensure!(
        binding.to == packet.request.to,
        "The worktree assignment changed; nothing sent to the previous agent"
    );
    if let Some(pending) = &binding.pending_receipt {
        ensure!(
            same_receipt(pending, file),
            "Confirm the earlier receipt first: pln send {pending}"
        );
    }
    if !packet.extra.contains_key("reply_to") {
        let thread = match binding.thread_id.clone() {
            Some(thread) => Some(thread),
            None => prior_thread(root, &binding.to)?,
        };
        packet.extra.insert("reply_to".into(), json!(thread));
        save(file, packet)?;
    }
    let thread = match &packet.extra["reply_to"] {
        Value::Null => None,
        Value::String(thread) if valid_thread(thread) => Some(thread.clone()),
        _ => bail!("Invalid saved discussion id; nothing sent"),
    };
    binding.pending_receipt = Some(
        file.to_str()
            .context("Receipt path must be UTF-8")?
            .to_owned(),
    );
    save(&binding_file(root)?, &binding)?;
    let nonce = inbox.request("/sessions", None).await?["serverSession"]
        .as_str()
        .context("Native Inbox has no serverSession")?
        .to_owned();
    let (route, body) = if let Some(thread) = &thread {
        (
            format!("/messages/{thread}/reply"),
            json!({"words":packet.request.body,"to":packet.request.to,"idempotency_key":packet.request.idempotency_key,"serverSession":nonce}),
        )
    } else {
        (
            "/messages".into(),
            json!({"body":packet.request.body,"to":packet.request.to,"idempotency_key":packet.request.idempotency_key,"serverSession":nonce}),
        )
    };
    let response = inbox.request(&route, Some(body)).await?;
    let message = &response[if thread.is_some() { "reply" } else { "message" }];
    ensure!(
        message["to"] == serde_json::to_value(&packet.request.to)?,
        "Native Inbox returned an unexpected recipient"
    );
    let thread_id = if thread.is_some() {
        message["thread_id"].as_str()
    } else {
        response["thread_id"].as_str()
    }
    .context("Native Inbox returned no discussion")?;
    ensure!(valid_thread(thread_id), "Invalid native discussion id");
    packet.status = "accepted".into();
    packet.thread_id = Some(thread_id.into());
    save(file, packet)?;
    remember_thread(root, &packet.request.to, file, thread_id)?;
    eprintln!(
        "Feedback accepted by native Inbox for {}. Agent processing is separate. Receipt: {}",
        packet.request.to.host,
        file.display()
    );
    Ok(0)
}

fn exit_code(status: ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return 128 + signal;
        }
    }
    status.code().unwrap_or(1)
}

async fn native_call(native: &OsStr, command: &str, args: &[OsString]) -> Result<i32> {
    Ok(exit_code(
        Command::new(native)
            .arg(command)
            .args(args)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .kill_on_drop(true)
            .status()
            .await?,
    ))
}

async fn open_inbox(native: &OsStr, args: &[OsString]) -> Result<i32> {
    if !args.is_empty() && args != strings(&["--open"]) {
        return native_call(native, "inbox", args).await;
    }
    let Ok(root) = worktree(None).await else {
        return native_call(native, "inbox", &strings(&["--open"])).await;
    };
    let thread = {
        let _lock = assignment_lock(&root)?;
        if let Some(mut binding) = read_binding(&root)? {
            let thread = match binding.thread_id.clone() {
                Some(thread) => Some(thread),
                None => prior_thread(&root, &binding.to)?,
            };
            if let Some(thread) = &thread {
                ensure!(
                    valid_thread(thread),
                    "Invalid saved discussion id; nothing opened"
                );
            }
            binding.thread_id = thread.clone();
            save(&binding_file(&root)?, &binding)?;
            thread
        } else {
            None
        }
    };
    let mut args = strings(&["--open"]);
    if let Some(thread) = thread {
        args.push(thread.into());
    }
    native_call(native, "inbox", &args).await
}

async fn review_root(args: &[OsString]) -> Result<Option<String>> {
    let mut paths = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let Some(word) = args[index].to_str() else {
            return Ok(None);
        };
        if [
            "--base",
            "--diff-type",
            "--patch-file",
            "--guide",
            "--title",
        ]
        .contains(&word)
        {
            index += 2;
            continue;
        }
        if ![
            "--git",
            "--gitbutler",
            "--local",
            "--no-local",
            "--no-git-remote-check",
            "--tailscale",
            "--cloudflare-access",
            "--gate",
            "--json",
        ]
        .contains(&word)
        {
            if word.starts_with('-') || !Path::new(word).is_dir() {
                return Ok(None);
            }
            paths.push(args[index].clone());
        }
        index += 1;
    }
    if paths.len() > 1 {
        return Ok(None);
    }
    Ok(worktree(paths.first().map(OsString::as_os_str)).await.ok())
}

async fn review(native: &OsStr, args: &[OsString]) -> Result<i32> {
    if args.iter().any(|s| s == "--help" || s == "-h") {
        return native_call(native, "review", args).await;
    }
    let root = review_root(args).await?;
    let binding = root.as_deref().map(read_binding).transpose()?.flatten();
    let (Some(root), Some(binding)) = (root, binding) else {
        eprintln!(
            "Local inspection only: use pln agent once in this worktree to deliver final feedback."
        );
        return native_call(native, "review", args).await;
    };
    if let Some(pending) = &binding.pending_receipt {
        bail!("Confirm the earlier receipt first: pln send {pending}");
    }
    let inbox = Inbox::new(native).await?;
    ensure!(
        assigned_live(&inbox.candidates(&root).await?, &binding.to),
        "The assigned agent is not connected; explicitly reconnect or select pln agent. No fallback used"
    );
    eprintln!(
        "Send Feedback will go to {} {}.",
        binding.to.host, binding.to.session
    );
    let suffix = format!(
        " · {} {}",
        binding.to.host,
        binding.to.session.chars().take(8).collect::<String>()
    );
    let mut args = args.to_vec();
    if let Some(index) = args
        .iter()
        .position(|s| s == "--title")
        .filter(|i| i + 1 < args.len())
    {
        args[index + 1].push(&suffix);
    } else {
        args.extend([
            OsString::from("--title"),
            OsString::from(format!(
                "{}{suffix}",
                Path::new(&root)
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
            )),
        ]);
    }
    if !args.iter().any(|s| s == "--json") {
        args.push("--json".into());
    }
    let output = Command::new(native)
        .arg("review")
        .args(args)
        .stdin(Stdio::inherit())
        .stderr(Stdio::inherit())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .output()
        .await?;
    if !output.status.success() {
        io::stdout().write_all(&output.stdout)?;
        return Ok(exit_code(output.status));
    }
    let mut decision: Value = match serde_json::from_slice(&output.stdout) {
        Ok(value) => value,
        Err(error) => {
            io::stdout().write_all(&output.stdout)?;
            return Err(error).context("Native output was not a decision JSON; nothing delivered");
        }
    };
    let Some(message) = decision["message"].as_str() else {
        io::stdout().write_all(&output.stdout)?;
        bail!("Native decision has no text message; nothing delivered");
    };
    if decision["decision"] == "dismissed" || message.trim().is_empty() {
        io::stdout().write_all(&output.stdout)?;
        return Ok(0);
    }
    let outcome = decision["decision"]
        .as_str()
        .context("Unknown native decision")?;
    if !["approved", "annotated"].contains(&outcome) {
        io::stdout().write_all(&output.stdout)?;
        bail!("Unknown native decision; nothing delivered");
    }
    let identifier = uuid::Uuid::new_v4().to_string();
    let body = format!(
        "Worktree: {root}\nReview decision: {outcome}\n\nGive your full response in this existing agent conversation, and also reply to this Inbox message to keep the review history. Do not make the Inbox the only place where the person can read your answer.\n\n{message}"
    );
    let mut packet = Receipt {
        version: 1,
        worktree: root.clone(),
        status: "unconfirmed".into(),
        decision: decision.clone(),
        request: Request {
            to: binding.to.clone(),
            body,
            idempotency_key: format!("tessera-review-{identifier}"),
        },
        thread_id: None,
        extra: Map::new(),
    };
    let file = state_dir()?
        .join("receipts")
        .join(format!("{identifier}.json"));
    if let Err(error) = save(&file, &packet) {
        io::stdout().write_all(&output.stdout)?;
        return Err(error);
    }
    match deliver(native, &file, &mut packet, &root).await {
        Ok(code) => {
            decision["tessera"] = json!({"status":"accepted","to":binding.to,"thread_id":packet.thread_id,"receipt":file});
            println!("{decision}");
            Ok(code)
        }
        Err(error) => {
            decision["tessera"] = json!({"status":"unconfirmed","receipt":file});
            println!("{decision}");
            eprintln!(
                "Feedback saved. Retry the same receipt: pln send {}",
                file.display()
            );
            Err(error)
        }
    }
}

async fn dispatch(args: &[OsString]) -> Result<i32> {
    if args == strings(&["--probe"]) {
        println!(
            "{}",
            json!({"protocol":"tessera-final-feedback","version":1})
        );
        return Ok(0);
    }
    ensure!(
        args.len() >= 2,
        "Internal usage: native-feedback NATIVE agent|review|inbox|send [arguments]"
    );
    let native = args[0].as_os_str();
    let rest = &args[2..];
    match args[1].to_str() {
        Some("agent") => agent(native, rest).await,
        Some("inbox") => open_inbox(native, rest).await,
        Some("review") => review(native, rest).await,
        Some("send") if rest.len() == 1 => {
            let file = Path::new(&rest[0]);
            let mut packet: Receipt = serde_json::from_slice(&fs::read(file)?)?;
            let root = worktree(None).await?;
            deliver(native, file, &mut packet, &root).await
        }
        _ => bail!("Usage: pln agent | pln send RECEIPT | pln review [options]"),
    }
}

pub async fn entry(args: Vec<OsString>) -> ExitCode {
    match dispatch(&args).await {
        Ok(code) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Err(error) => {
            eprintln!("Tessera: {error:#}");
            ExitCode::FAILURE
        }
    }
}
