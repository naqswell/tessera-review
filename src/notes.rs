//! Editor review drafts and explicit batch delivery through the native Inbox.
//!
//! Drafts are local state outside repositories. Saving a note never sends.
//! Sending freezes one recipient and one native idempotency key per batch.
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    ffi::{OsStr, OsString},
    fs::{self, File, OpenOptions},
    io::{self, IsTerminal, Read},
    path::{Component, Path, PathBuf},
    process::Stdio,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::process::Command;

const MAX_TEXT: usize = 32 * 1024;
const MAX_EXCERPT: usize = 64 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Side {
    source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stage: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    patch: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Revision {
    kind: String,
    label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    left: Option<Side>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    right: Option<Side>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    iteration: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Anchor {
    path: String,
    side: String,
    line_start: u32,
    line_end: u32,
    excerpt: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Draft {
    id: String,
    created_at: u64,
    anchor: Anchor,
    text: String,
    revision: Revision,
    #[serde(default = "selected_default")]
    selected: bool,
    status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    batch: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    receipt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sent_at: Option<u64>,
}

fn selected_default() -> bool {
    true
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Store {
    version: u8,
    worktree: String,
    comments: Vec<Draft>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddInput {
    path: String,
    side: String,
    line_start: u32,
    line_end: u32,
    excerpt: String,
    text: String,
    revision: Revision,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateInput {
    id: String,
    #[serde(default)]
    selected: Option<bool>,
    #[serde(default)]
    text: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct SendInput {
    #[serde(default)]
    ids: Option<Vec<String>>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn hash(value: &str) -> String {
    Sha256::digest(value.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn store_file(root: &str) -> Result<PathBuf> {
    Ok(super::feedback::state_dir()?
        .join("drafts")
        .join(format!("{}.json", hash(root))))
}

fn lock_file(root: &str) -> Result<File> {
    let file = store_file(root)?.with_extension("lock");
    super::feedback::parent_dir(&file)?;
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let lock = options.open(file)?;
    lock.try_lock()
        .context("Another editor-note operation is in progress for this worktree; retry later")?;
    Ok(lock)
}

fn load(root: &str) -> Result<Store> {
    let file = store_file(root)?;
    if !file.exists() {
        return Ok(Store {
            version: 1,
            worktree: root.to_owned(),
            comments: Vec::new(),
        });
    }
    let store: Store = serde_json::from_slice(&fs::read(&file)?)
        .context("Invalid editor-note state; drafts were not changed")?;
    ensure!(
        store.version == 1 && store.worktree == root,
        "Invalid editor-note state; drafts were not changed"
    );
    Ok(store)
}

fn save_store(root: &str, store: &Store) -> Result<()> {
    ensure!(
        store.version == 1 && store.worktree == root,
        "Invalid editor-note state"
    );
    super::feedback::save(&store_file(root)?, store)
}

fn read_json<T: DeserializeOwned>() -> Result<T> {
    let mut text = String::new();
    if !io::stdin().is_terminal() {
        io::stdin().read_to_string(&mut text)?;
    }
    ensure!(
        !text.trim().is_empty(),
        "Expected a JSON editor-note request on stdin"
    );
    serde_json::from_str(&text).context("Invalid JSON editor-note request")
}

fn read_optional_json<T: DeserializeOwned + Default>() -> Result<T> {
    let mut text = String::new();
    if !io::stdin().is_terminal() {
        io::stdin().read_to_string(&mut text)?;
    }
    if text.trim().is_empty() {
        return Ok(T::default());
    }
    serde_json::from_str(&text).context("Invalid JSON editor-note request")
}

fn validate_path(path: &str) -> Result<()> {
    ensure!(!path.is_empty(), "A note needs a repository-relative path");
    ensure!(!path.contains('\0'), "Invalid note path");
    let parsed = Path::new(path);
    ensure!(
        parsed.is_relative(),
        "A note path must be relative to the worktree"
    );
    for component in parsed.components() {
        ensure!(
            matches!(component, Component::Normal(_)),
            "A note path must not contain parent or root components"
        );
    }
    Ok(())
}

fn valid_commit(value: &str) -> bool {
    (4..=64).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn validate_revision(revision: &Revision) -> Result<()> {
    ensure!(
        [
            "file",
            "working",
            "staged",
            "compare",
            "commit",
            "history",
            "last-turn",
        ]
        .contains(&revision.kind.as_str()),
        "Unsupported review revision kind"
    );
    ensure!(
        !revision.label.trim().is_empty(),
        "A review revision needs a label"
    );
    ensure!(
        revision.right.is_some(),
        "A review revision needs a reviewed side"
    );
    for side in [revision.left.as_ref(), revision.right.as_ref()]
        .into_iter()
        .flatten()
    {
        ensure!(
            ["working", "index", "commit", "patch"].contains(&side.source.as_str()),
            "Unsupported review side source"
        );
        if side.source == "patch" {
            ensure!(
                side.patch.as_deref().is_some_and(|path| !path.is_empty()),
                "A patch side needs a saved patch path"
            );
        }
        if side.source == "commit" {
            ensure!(
                side.commit.as_deref().is_some_and(valid_commit),
                "A commit side needs a commit id"
            );
        }
        if side.source == "index" {
            ensure!(
                side.stage.is_none() || side.stage == Some(0),
                "Only the index stage is supported"
            );
        }
    }
    Ok(())
}

fn validate_anchor(anchor: &Anchor) -> Result<()> {
    validate_path(&anchor.path)?;
    ensure!(
        ["old", "new", "file"].contains(&anchor.side.as_str()),
        "A note side must be old, new or file"
    );
    ensure!(
        anchor.line_start >= 1 && anchor.line_end >= anchor.line_start,
        "Invalid note line range"
    );
    ensure!(
        anchor.excerpt.len() <= MAX_EXCERPT,
        "The selected code is too large for a note"
    );
    Ok(())
}

fn checked_text(text: &str) -> Result<()> {
    ensure!(!text.trim().is_empty(), "A note needs comment text");
    ensure!(text.len() <= MAX_TEXT, "The note text is too large");
    ensure!(!text.contains('\0'), "The note text contains a null byte");
    Ok(())
}

fn side_for<'a>(anchor: &Anchor, revision: &'a Revision) -> Result<&'a Side> {
    match anchor.side.as_str() {
        "old" => revision
            .left
            .as_ref()
            .context("This note refers to a missing old side"),
        "new" | "file" => revision
            .right
            .as_ref()
            .context("This note refers to a missing reviewed side"),
        _ => bail!("Unsupported note side"),
    }
}

async fn git_bytes(root: &str, object: &str) -> Result<Option<Vec<u8>>> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(root)
        .args(["show", "--no-textconv", "--no-color", object])
        .stdin(Stdio::null())
        .kill_on_drop(true);
    let output = tokio::time::timeout(Duration::from_secs(15), command.output())
        .await
        .context("Git content read timed out")??;
    if !output.status.success() {
        return Ok(None);
    }
    Ok(Some(output.stdout))
}

async fn side_text(root: &str, side: &Side, path: &str) -> Result<Option<String>> {
    let bytes = match side.source.as_str() {
        "working" => {
            let full = Path::new(root).join(path);
            match fs::read(full) {
                Ok(bytes) => Some(bytes),
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                Err(error) => return Err(error.into()),
            }
        }
        "index" => git_bytes(root, &format!(":{path}")).await?,
        "commit" => {
            let commit = side.commit.as_deref().context("Commit side is missing")?;
            git_bytes(root, &format!("{commit}:{path}")).await?
        }
        "patch" => {
            let patch = side.patch.as_deref().context("Patch side is missing")?;
            match fs::read(patch) {
                Ok(bytes) => Some(bytes),
                Err(error) if error.kind() == io::ErrorKind::NotFound => None,
                Err(error) => return Err(error.into()),
            }
        }
        _ => bail!("Unsupported review side source"),
    };
    Ok(bytes.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()))
}

async fn current_excerpt(root: &str, draft: &Draft) -> Result<Option<String>> {
    let side = side_for(&draft.anchor, &draft.revision)?;
    let Some(content) = side_text(root, side, &draft.anchor.path).await? else {
        return Ok(None);
    };
    let lines: Vec<&str> = content.lines().collect();
    let start = draft.anchor.line_start as usize;
    let end = draft.anchor.line_end as usize;
    if start > lines.len() || end > lines.len() {
        return Ok(None);
    }
    Ok(Some(lines[start - 1..end].join("\n")))
}

fn reconcile(root: &str, store: &mut Store) -> Result<()> {
    for draft in &mut store.comments {
        if draft.status != "sending" {
            continue;
        }
        let Some(receipt) = draft.receipt.as_deref() else {
            continue;
        };
        if !Path::new(receipt).exists() {
            // The process stopped before the receipt was persisted. No native
            // request exists, so the note is safe to offer for a fresh batch.
            draft.status = "draft".into();
            draft.batch = None;
            draft.receipt = None;
            continue;
        }
        if let Ok(state) = super::feedback::receipt_state(Path::new(receipt))
            && state.status == "accepted"
        {
            draft.status = "sent".into();
            draft.sent_at = Some(now());
            let _ = super::feedback::clear_pending_receipt(root, Path::new(receipt));
        }
    }
    Ok(())
}

fn pending(store: &Store) -> Vec<(String, String, usize)> {
    let mut rows: Vec<(String, String, usize)> = Vec::new();
    for draft in store
        .comments
        .iter()
        .filter(|draft| draft.status == "sending")
    {
        let (Some(batch), Some(receipt)) = (draft.batch.as_ref(), draft.receipt.as_ref()) else {
            continue;
        };
        if let Some(row) = rows.iter_mut().find(|row| &row.0 == batch) {
            row.2 += 1;
        } else {
            rows.push((batch.clone(), receipt.clone(), 1));
        }
    }
    rows
}

async fn draft_view(root: &str, draft: &Draft) -> Value {
    let current = current_excerpt(root, draft).await;
    let (changed, unavailable) = match current {
        Ok(Some(current)) => (current != draft.anchor.excerpt, false),
        Ok(None) => (true, true),
        Err(_) => (true, true),
    };
    json!({
        "id": draft.id,
        "created_at": draft.created_at,
        "path": draft.anchor.path,
        "side": draft.anchor.side,
        "line_start": draft.anchor.line_start,
        "line_end": draft.anchor.line_end,
        "excerpt": draft.anchor.excerpt,
        "text": draft.text,
        "revision": draft.revision,
        "selected": draft.selected,
        "status": draft.status,
        "batch": draft.batch,
        "receipt": draft.receipt,
        "sent_at": draft.sent_at,
        "changed": changed,
        "unavailable": unavailable,
    })
}

async fn list(root: &str, json_output: bool) -> Result<()> {
    let (comments, pending) = {
        let _lock = lock_file(root)?;
        let mut store = load(root)?;
        reconcile(root, &mut store)?;
        save_store(root, &store)?;
        let comments: Vec<Draft> = store
            .comments
            .iter()
            .filter(|draft| draft.status != "sent")
            .cloned()
            .collect();
        let pending: Vec<Value> = pending(&store)
            .into_iter()
            .map(|(batch, receipt, count)| json!({"batch":batch,"receipt":receipt,"count":count}))
            .collect();
        (comments, pending)
    };
    let recipient = super::feedback::assigned_target(root)?;
    let mut drafts = Vec::new();
    for draft in &comments {
        drafts.push(draft_view(root, draft).await);
    }
    if json_output {
        println!(
            "{}",
            json!({
                "version": 1,
                "worktree": root,
                "recipient": recipient,
                "drafts": drafts,
                "pending": pending,
            })
        );
        return Ok(());
    }
    match &recipient {
        Some(target) => println!(
            "{} editor note(s) for {root} → {} {}",
            drafts.len(),
            target.host,
            target.session
        ),
        None => println!(
            "{} editor note(s) for {root} · no assigned agent (send remains blocked)",
            drafts.len()
        ),
    }
    for (index, draft) in drafts.iter().enumerate() {
        let mark = if draft["selected"] == true { "x" } else { " " };
        let changed = if draft["unavailable"] == true {
            " · Code unavailable"
        } else if draft["changed"] == true {
            " · Code changed"
        } else {
            ""
        };
        println!(
            "{index}. [{mark}] {path}{changed} ({id}) · {start}-{end}{text}",
            index = index + 1,
            mark = mark,
            path = draft["path"].as_str().unwrap_or(""),
            changed = changed,
            id = draft["id"]
                .as_str()
                .map(|id| id.chars().take(8).collect::<String>())
                .unwrap_or_default(),
            start = draft["line_start"],
            end = draft["line_end"],
            text = draft["text"]
                .as_str()
                .map(|text| format!(" · {}", text.lines().next().unwrap_or("")))
                .unwrap_or_default()
        );
    }
    for row in pending {
        println!(
            "Pending delivery: {} note(s), receipt {}",
            row["count"], row["receipt"]
        );
    }
    Ok(())
}

async fn add(root: &str) -> Result<()> {
    let input: AddInput = read_json()?;
    checked_text(&input.text)?;
    validate_revision(&input.revision)?;
    let mut draft = Draft {
        id: uuid::Uuid::new_v4().to_string(),
        created_at: now(),
        anchor: Anchor {
            path: input.path,
            side: input.side,
            line_start: input.line_start,
            line_end: input.line_end,
            excerpt: input.excerpt,
        },
        text: input.text,
        revision: input.revision,
        selected: true,
        status: "draft".into(),
        batch: None,
        receipt: None,
        sent_at: None,
    };
    validate_anchor(&draft.anchor)?;
    let current = current_excerpt(root, &draft)
        .await?
        .context("The reviewed code is no longer available at that range")?;
    ensure!(
        current == draft.anchor.excerpt,
        "The reviewed code changed before the note was saved; select it again"
    );
    draft.anchor.excerpt = current;
    let _lock = lock_file(root)?;
    let mut store = load(root)?;
    store.comments.push(draft.clone());
    save_store(root, &store)?;
    println!("{}", serde_json::to_string(&json!({"draft": draft}))?);
    Ok(())
}

async fn update(root: &str) -> Result<()> {
    let input: UpdateInput = read_json()?;
    if let Some(text) = &input.text {
        checked_text(text)?;
    }
    let _lock = lock_file(root)?;
    let mut store = load(root)?;
    let draft = store
        .comments
        .iter_mut()
        .find(|draft| draft.id == input.id)
        .context("That editor note does not exist")?;
    if draft.status != "draft" {
        bail!("A note awaiting or after delivery cannot be changed");
    }
    if let Some(selected) = input.selected {
        draft.selected = selected;
    }
    if let Some(text) = input.text {
        draft.text = text;
    }
    let output = draft.clone();
    save_store(root, &store)?;
    println!("{}", serde_json::to_string(&json!({"draft": output}))?);
    Ok(())
}

async fn delete(root: &str, id: &str) -> Result<()> {
    ensure!(!id.is_empty(), "A note id is required");
    let _lock = lock_file(root)?;
    let mut store = load(root)?;
    let index = store
        .comments
        .iter()
        .position(|draft| draft.id == id)
        .context("That editor note does not exist")?;
    ensure!(
        store.comments[index].status == "draft",
        "A note awaiting or after delivery cannot be deleted"
    );
    store.comments.remove(index);
    save_store(root, &store)?;
    println!("{}", json!({"deleted": id}));
    Ok(())
}

fn fence(text: &str) -> String {
    let mut longest = 0;
    let mut run = 0;
    for byte in text.bytes() {
        if byte == b'~' {
            run += 1;
            longest = longest.max(run);
        } else {
            run = 0;
        }
    }
    "~".repeat((longest + 1).max(3))
}

fn revision_sides(revision: &Revision) -> String {
    match (&revision.left, &revision.right) {
        (Some(left), Some(right)) => {
            format!("{} → {}", side_label(left), side_label(right))
        }
        (None, Some(right)) => side_label(right),
        _ => "reviewed revision".into(),
    }
}

fn side_label(side: &Side) -> String {
    match side.source.as_str() {
        "working" => "working tree".into(),
        "index" => "index".into(),
        "commit" => side
            .commit
            .as_deref()
            .map(|commit| format!("commit {}", commit.chars().take(12).collect::<String>()))
            .unwrap_or_else(|| "commit".into()),
        "patch" => "last-turn patch".into(),
        _ => side.source.clone(),
    }
}

fn batch_body(root: &str, drafts: &[Draft]) -> String {
    let mut body = String::new();
    body.push_str("Tessera editor feedback for this worktree.\n");
    body.push_str(&format!("Worktree: {root}\n\n"));
    body.push_str(
        "Please assess each note and make the fixes that are justified. If a note asks a question or explicitly requests no edit, answer it instead of editing. Explain any disagreement. Give your response in this existing agent conversation as well as replying in Inbox. The noted line ranges refer to the reviewed revision; verify the current code before acting.\n",
    );
    for (index, draft) in drafts.iter().enumerate() {
        let fence = fence(&draft.anchor.excerpt);
        if draft.revision.kind == "last-turn" {
            body.push_str(&format!(
                "\n## Note {} — {} (Last Turn patch lines {}-{}, {})\n",
                index + 1,
                draft.anchor.path,
                draft.anchor.line_start,
                draft.anchor.line_end,
                draft.anchor.side
            ));
        } else {
            body.push_str(&format!(
                "\n## Note {} — {}:{}-{} ({})\n",
                index + 1,
                draft.anchor.path,
                draft.anchor.line_start,
                draft.anchor.line_end,
                draft.anchor.side
            ));
        }
        body.push_str(&format!(
            "Revision: {} ({})\n",
            draft.revision.label,
            revision_sides(&draft.revision)
        ));
        body.push_str("Reviewed code:\n");
        body.push_str(&format!("{fence}text\n{}\n{fence}\n", draft.anchor.excerpt));
        body.push_str("Note:\n");
        body.push_str(&draft.text);
        if !draft.text.ends_with('\n') {
            body.push('\n');
        }
    }
    body
}

async fn send(root: &str, native: &OsStr) -> Result<()> {
    let input: SendInput = read_optional_json()?;
    let _lock = lock_file(root)?;
    let mut store = load(root)?;
    reconcile(root, &mut store)?;
    save_store(root, &store)?;
    if !pending(&store).is_empty() {
        let rows = pending(&store);
        println!(
            "{}",
            json!({
                "status": "pending",
                "message": "A batch is awaiting delivery confirmation; retry it or discard it before sending new notes.",
                "pending": rows.iter().map(|(batch, receipt, count)| json!({
                    "batch": batch, "receipt": receipt, "count": count
                })).collect::<Vec<_>>(),
            })
        );
        return Ok(());
    }
    if let Some(receipt) = super::feedback::pending_receipt(root)? {
        println!(
            "{}",
            json!({
                "status": "pending",
                "message": "An earlier feedback receipt is awaiting confirmation; confirm or discard it first.",
                "receipt": receipt,
            })
        );
        return Ok(());
    }
    let mut selected: Vec<Draft> = match &input.ids {
        Some(ids) => {
            let mut rows = Vec::new();
            let mut seen = std::collections::HashSet::new();
            for id in ids {
                ensure!(seen.insert(id.as_str()), "Duplicate editor note in batch");
                let draft = store
                    .comments
                    .iter()
                    .find(|draft| &draft.id == id)
                    .with_context(|| format!("Unknown editor note: {id}"))?;
                ensure!(
                    draft.status == "draft",
                    "Only unsent saved notes can be sent"
                );
                rows.push(draft.clone());
            }
            rows
        }
        None => store
            .comments
            .iter()
            .filter(|draft| draft.status == "draft" && draft.selected)
            .cloned()
            .collect(),
    };
    selected.sort_by(|a, b| {
        a.anchor
            .path
            .cmp(&b.anchor.path)
            .then(a.anchor.line_start.cmp(&b.anchor.line_start))
            .then(a.created_at.cmp(&b.created_at))
    });
    if selected.is_empty() {
        println!(
            "{}",
            json!({"status":"empty","message":"No selected unsent editor notes."})
        );
        return Ok(());
    }
    let target = super::feedback::assigned_target(root)?
        .context("No agent is assigned to this worktree; select one first")?;
    let batch = uuid::Uuid::new_v4().to_string();
    let receipt = super::feedback::state_dir()?
        .join("receipts")
        .join(format!("notes-{batch}.json"));
    let key = format!("tessera-review-notes-{batch}");
    let body = batch_body(root, &selected);
    let ids: Vec<&str> = selected.iter().map(|draft| draft.id.as_str()).collect();
    for draft in &mut store.comments {
        if selected.iter().any(|selected| selected.id == draft.id) {
            draft.status = "sending".into();
            draft.batch = Some(batch.clone());
            draft.receipt = Some(
                receipt
                    .to_str()
                    .context("Receipt path must be UTF-8")?
                    .to_owned(),
            );
        }
    }
    save_store(root, &store)?;
    super::feedback::write_outgoing(
        root,
        &receipt,
        &target,
        body,
        key,
        json!({
            "kind": "editor_notes",
            "batch": batch,
            "worktree": root,
            "comment_ids": ids,
            "comments": &selected,
        }),
    )?;
    drop(_lock);

    let delivery = super::feedback::deliver_receipt(native, &receipt, root).await;
    let mut reconciled = false;
    if let Ok(_lock) = lock_file(root)
        && let Ok(mut store) = load(root)
    {
        let _ = reconcile(root, &mut store);
        let _ = save_store(root, &store);
        reconciled = true;
    }
    match delivery {
        Ok(()) => {
            println!(
                "{}",
                json!({
                    "status": "accepted",
                    "batch": batch,
                    "receipt": receipt,
                    "recipient": target,
                    "count": selected.len(),
                    "pending": !reconciled,
                })
            );
            Ok(())
        }
        Err(error) => {
            println!(
                "{}",
                json!({
                    "status": "unconfirmed",
                    "batch": batch,
                    "receipt": receipt,
                    "recipient": target,
                    "count": selected.len(),
                    "error": format!("{error:#}"),
                })
            );
            Ok(())
        }
    }
}

async fn discard(root: &str) -> Result<()> {
    let _lock = lock_file(root)?;
    let mut store = load(root)?;
    reconcile(root, &mut store)?;
    let mut receipts = Vec::new();
    let mut count = 0;
    for draft in &mut store.comments {
        if draft.status == "sending" {
            if let Some(receipt) = draft.receipt.take() {
                receipts.push(receipt);
            }
            draft.status = "draft".into();
            draft.batch = None;
            draft.selected = false;
            count += 1;
        }
    }
    if count == 0 {
        println!(
            "{}",
            json!({"status":"empty","message":"No editor-note batch is awaiting confirmation."})
        );
        return Ok(());
    }
    save_store(root, &store)?;
    drop(_lock);
    for receipt in receipts {
        let _ = super::feedback::clear_pending_receipt(root, Path::new(&receipt));
    }
    println!(
        "{}",
        json!({
            "status": "discarded",
            "count": count,
            "warning": "A native request that was accepted but not confirmed may already exist; a later send can duplicate it.",
        })
    );
    Ok(())
}

async fn retry(root: &str, native: &OsStr) -> Result<()> {
    let _lock = lock_file(root)?;
    let mut store = load(root)?;
    reconcile(root, &mut store)?;
    save_store(root, &store)?;
    let rows = pending(&store);
    if rows.is_empty() {
        println!(
            "{}",
            json!({"status":"empty","message":"No editor-note batch is awaiting confirmation."})
        );
        return Ok(());
    }
    ensure!(
        rows.len() == 1,
        "Multiple editor-note batches await confirmation; keep the saved receipts for explicit retry"
    );
    let (batch, receipt, count) = rows[0].clone();
    let target = super::feedback::assigned_target(root)?
        .context("The worktree has no current agent assignment; the saved receipt is retained")?;
    drop(_lock);
    let delivery = super::feedback::deliver_receipt(native, Path::new(&receipt), root).await;
    if let Ok(_lock) = lock_file(root)
        && let Ok(mut store) = load(root)
    {
        let _ = reconcile(root, &mut store);
        let _ = save_store(root, &store);
    }
    match delivery {
        Ok(()) => println!(
            "{}",
            json!({"status":"accepted","batch":batch,"receipt":receipt,"recipient":target,"count":count})
        ),
        Err(error) => println!(
            "{}",
            json!({"status":"unconfirmed","batch":batch,"receipt":receipt,"recipient":target,"count":count,
                "error":format!("{error:#}")})
        ),
    }
    Ok(())
}

async fn dispatch(root: &str, native: &OsStr, args: &[OsString]) -> Result<()> {
    match args.first().and_then(|arg| arg.to_str()) {
        Some("list" | "notes" | "ls") => {
            let json_output = args.iter().any(|arg| arg == "--json");
            list(root, json_output).await
        }
        Some("add") if args.len() == 1 => add(root).await,
        Some("update") if args.len() == 1 => update(root).await,
        Some("delete") if args.len() == 2 => {
            delete(root, args[1].to_str().context("Invalid note id")?).await
        }
        Some("send") if args.len() == 1 => send(root, native).await,
        Some("retry") if args.len() == 1 => retry(root, native).await,
        Some("discard") if args.len() == 1 => discard(root).await,
        _ => bail!(
            "Usage: tessera-review native-feedback NATIVE notes list|add|update|delete|send|retry|discard [--json]"
        ),
    }
}

pub async fn entry(native: &OsStr, args: &[OsString]) -> Result<()> {
    let root = super::feedback::worktree(None).await?;
    dispatch(&root, native, args).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn revision() -> Revision {
        Revision {
            kind: "working".into(),
            label: "Working changes".into(),
            left: Some(Side {
                source: "index".into(),
                commit: None,
                stage: Some(0),
                patch: None,
            }),
            right: Some(Side {
                source: "working".into(),
                commit: None,
                stage: None,
                patch: None,
            }),
            iteration: None,
        }
    }

    #[test]
    fn rejects_paths_and_ranges_that_escape_the_review() {
        for path in ["", "/tmp/x", "../x", "a/../../b", "./x"] {
            assert!(validate_path(path).is_err(), "{path}");
        }
        for (start, end) in [(0, 1), (3, 2)] {
            assert!(
                validate_anchor(&Anchor {
                    path: "src/main.rs".into(),
                    side: "new".into(),
                    line_start: start,
                    line_end: end,
                    excerpt: String::new(),
                })
                .is_err()
            );
        }
    }

    #[test]
    fn batch_body_preserves_each_revision_and_fences_reviewed_code() {
        let draft = Draft {
            id: "one".into(),
            created_at: 1,
            anchor: Anchor {
                path: "src/main.rs".into(),
                side: "new".into(),
                line_start: 2,
                line_end: 3,
                excerpt: "one\n~~~inside".into(),
            },
            text: "Проверь это".into(),
            revision: revision(),
            selected: true,
            status: "draft".into(),
            batch: None,
            receipt: None,
            sent_at: None,
        };
        let body = batch_body("/worktree", &[draft]);
        assert!(body.contains("index → working tree"));
        assert!(body.contains("src/main.rs:2-3"));
        assert!(body.contains("Проверь это"));
        assert!(body.contains("~~~~text"));
    }

    #[test]
    fn selection_defaults_on_and_pending_groups_by_batch() {
        let draft = Draft {
            id: "one".into(),
            created_at: 1,
            anchor: Anchor {
                path: "a".into(),
                side: "new".into(),
                line_start: 1,
                line_end: 1,
                excerpt: "x".into(),
            },
            text: "note".into(),
            revision: revision(),
            selected: true,
            status: "sending".into(),
            batch: Some("batch".into()),
            receipt: Some("/receipt".into()),
            sent_at: None,
        };
        let store = Store {
            version: 1,
            worktree: "/worktree".into(),
            comments: vec![draft],
        };
        assert_eq!(
            pending(&store),
            vec![("batch".into(), "/receipt".into(), 1)]
        );
        assert!(selected_default());
    }
}
