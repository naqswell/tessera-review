//! Last Turn iteration capture. Snapshots use a temporary Git index and an
//! isolated object directory, then persist self-contained patches.
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::process::Command;

const STATE_VERSION: u8 = 1;

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Change {
    status: String,
    path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    old_path: Option<String>,
    #[serde(default)]
    additions: Option<u64>,
    #[serde(default)]
    deletions: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Turn {
    id: String,
    harness: String,
    session: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    turn_id: Option<String>,
    status: String,
    started_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stopped_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ended_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    before_tree: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    after_tree: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    patch: Option<String>,
    #[serde(default)]
    files: Vec<Change>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    #[serde(default = "boundary_default")]
    boundary: String,
    #[serde(default)]
    referenced: bool,
}

fn boundary_default() -> String {
    "unverified".into()
}

fn boundary_for(harness: &str) -> &'static str {
    match harness {
        "codex" => "prompt-stop",
        "opencode" => "execution-idle",
        _ => "unverified",
    }
}

#[derive(Deserialize, Serialize)]
struct Store {
    version: u8,
    worktree: String,
    iterations: Vec<Turn>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Diagnostic {
    version: u8,
    worktree: String,
    event: String,
    session: String,
    assigned: Option<super::feedback::Target>,
    reason: String,
    at: u64,
}

#[derive(Deserialize)]
struct HookInput {
    #[serde(default)]
    session_id: Option<String>,
    #[serde(default)]
    session: Option<String>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    hook_event_name: Option<String>,
    #[serde(default)]
    event: Option<String>,
    #[serde(default)]
    turn_id: Option<String>,
    #[serde(default)]
    last_assistant_message: Option<String>,
    #[serde(default)]
    reason: Option<String>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn hash(value: &str) -> String {
    Sha256::digest(value.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn state_root() -> Result<PathBuf> {
    Ok(super::feedback::state_dir()?.join("last-turn"))
}

fn worktree_state(root: &str) -> Result<PathBuf> {
    Ok(state_root()?.join(hash(root)))
}

fn store_file(root: &str) -> Result<PathBuf> {
    Ok(state_root()?.join(format!("{}.json", hash(root))))
}

fn diagnostic_file(root: &str) -> Result<PathBuf> {
    Ok(state_root()?.join(format!("{}.diagnostic.json", hash(root))))
}

fn write_diagnostic(
    root: &str,
    event: &str,
    session: &str,
    assigned: Option<super::feedback::Target>,
    reason: &str,
) {
    let value = Diagnostic {
        version: 1,
        worktree: root.to_owned(),
        event: event.to_owned(),
        session: session.to_owned(),
        assigned,
        reason: reason.to_owned(),
        at: now(),
    };
    if let Ok(file) = diagnostic_file(root) {
        let _ = super::feedback::save(&file, &value);
    }
}

fn read_diagnostic(root: &str) -> Option<Diagnostic> {
    let file = diagnostic_file(root).ok()?;
    if !file.exists() {
        return None;
    }
    let value: Diagnostic = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
    (value.version == 1 && value.worktree == root).then_some(value)
}

pub(crate) fn clear_diagnostic(root: &str) {
    if let Ok(file) = diagnostic_file(root) {
        let _ = fs::remove_file(file);
    }
}

fn patch_dir(root: &str) -> Result<PathBuf> {
    Ok(worktree_state(root)?.join("patches"))
}

fn patch_file(root: &str, id: &str) -> Result<PathBuf> {
    Ok(patch_dir(root)?.join(format!("{id}.patch")))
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
        .context("Another Last Turn capture is in progress for this worktree; retry later")?;
    Ok(lock)
}

fn lock_file_wait(root: &str, wait_ms: u64) -> Result<File> {
    let deadline = now().saturating_add(wait_ms);
    loop {
        match lock_file(root) {
            Ok(lock) => return Ok(lock),
            Err(error) if now() < deadline => {
                std::thread::sleep(Duration::from_millis(50));
                let _ = error;
            }
            Err(error) => return Err(error),
        }
    }
}

fn load(root: &str) -> Result<Store> {
    let file = store_file(root)?;
    if !file.exists() {
        return Ok(Store {
            version: STATE_VERSION,
            worktree: root.to_owned(),
            iterations: Vec::new(),
        });
    }
    let store: Store = serde_json::from_slice(&fs::read(&file)?)
        .context("Invalid Last Turn state; captures were not changed")?;
    ensure!(
        store.version == STATE_VERSION && store.worktree == root,
        "Invalid Last Turn state; captures were not changed"
    );
    Ok(store)
}

fn save_store(root: &str, store: &Store) -> Result<()> {
    ensure!(
        store.version == STATE_VERSION && store.worktree == root,
        "Invalid Last Turn state"
    );
    super::feedback::save(&store_file(root)?, store)
}

async fn git(root: &str, args: &[&str], timeout_secs: u64) -> Result<std::process::Output> {
    git_env(root, args, &[], None, timeout_secs).await
}

async fn git_env(
    root: &str,
    args: &[&str],
    envs: &[(&str, &Path)],
    stdin: Option<&Path>,
    timeout_secs: u64,
) -> Result<std::process::Output> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .kill_on_drop(true);
    for (name, value) in envs {
        command.env(name, value);
    }
    if let Some(path) = stdin {
        command.stdin(Stdio::from(File::open(path)?));
    } else {
        command.stdin(Stdio::null());
    }
    let output = tokio::time::timeout(Duration::from_secs(timeout_secs), command.output())
        .await
        .context("Git snapshot command timed out")??;
    Ok(output)
}

async fn object_paths(root: &str) -> Result<(PathBuf, PathBuf)> {
    let result = git(
        root,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "objects",
        ],
        10,
    )
    .await?;
    ensure!(
        result.status.success(),
        "Cannot locate the repository object directory: {}",
        String::from_utf8_lossy(&result.stderr[..result.stderr.len().min(2048)])
    );
    let real = fs::canonicalize(String::from_utf8(result.stdout)?.trim())?;
    let folder = worktree_state(root)?;
    fs::create_dir_all(folder.join("objects"))?;
    fs::create_dir_all(folder.join("tmp"))?;
    Ok((folder.join("objects"), real))
}

fn snapshot_error(output: &std::process::Output, action: &str) -> String {
    format!(
        "Cannot {action}: {}",
        String::from_utf8_lossy(&output.stderr[..output.stderr.len().min(2048)])
    )
}

async fn snapshot_tree(root: &str, objects: &Path, real: &Path) -> Result<String> {
    let temp = worktree_state(root)?.join("tmp");
    let folder = tempfile::TempDir::new_in(&temp)?;
    let index = folder.path().join("index");
    let envs = [
        ("GIT_INDEX_FILE", index.as_path()),
        ("GIT_OBJECT_DIRECTORY", objects),
        ("GIT_ALTERNATE_OBJECT_DIRECTORIES", real),
    ];
    let empty = git_env(root, &["read-tree", "--empty"], &envs, None, 30).await?;
    ensure!(
        empty.status.success(),
        "{}",
        snapshot_error(&empty, "initialize a snapshot index")
    );
    let listed = git(
        root,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
        60,
    )
    .await?;
    ensure!(
        listed.status.success(),
        "{}",
        snapshot_error(&listed, "list worktree files")
    );
    let mut paths = std::collections::BTreeSet::new();
    for field in listed.stdout.split(|byte| *byte == 0) {
        if field.is_empty() {
            continue;
        }
        paths.insert(
            String::from_utf8(field.to_vec())
                .context("The worktree contains a non-UTF-8 path; Last Turn is incomplete")?,
        );
    }

    let staged = git(root, &["ls-files", "-z", "--stage"], 60).await?;
    ensure!(
        staged.status.success(),
        "{}",
        snapshot_error(&staged, "read index modes")
    );
    let mut gitlinks = std::collections::BTreeMap::new();
    for field in staged.stdout.split(|byte| *byte == 0) {
        let entry = String::from_utf8_lossy(field);
        let Some(tab) = entry.find('\t') else {
            continue;
        };
        let meta = &entry[..tab];
        let path = entry[tab + 1..].to_owned();
        let mut parts = meta.split(' ');
        let (Some(mode), Some(object)) = (parts.next(), parts.next()) else {
            continue;
        };
        if mode == "160000" {
            gitlinks.insert(path, object.to_owned());
        }
    }

    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let mut regular = Vec::new();
    let mut regular_modes = Vec::new();
    let mut index_lines = Vec::new();
    for path in &paths {
        let full = Path::new(root).join(path);
        let metadata = match fs::symlink_metadata(&full) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        let file_type = metadata.file_type();
        if file_type.is_symlink() {
            let target = fs::read_link(&full)?;
            let mut value = tempfile::NamedTempFile::new_in(&temp)?;
            value.write_all(target.as_os_str().as_encoded_bytes())?;
            let result = git_env(
                root,
                &[
                    "hash-object",
                    "--no-filters",
                    "-w",
                    value
                        .path()
                        .to_str()
                        .context("Temporary path must be UTF-8")?,
                ],
                &envs,
                None,
                30,
            )
            .await?;
            ensure!(
                result.status.success(),
                "{}",
                snapshot_error(&result, "hash a symlink")
            );
            index_lines.push(format!(
                "120000 {}\t{path}",
                String::from_utf8(result.stdout)?.trim()
            ));
        } else if file_type.is_file() {
            ensure!(
                !path.contains('\n') && !path.contains('\t'),
                "A path with a newline or tab cannot be snapshotted"
            );
            regular.push(path.clone());
            #[cfg(unix)]
            let mode = if metadata.permissions().mode() & 0o111 != 0 {
                "100755"
            } else {
                "100644"
            };
            #[cfg(not(unix))]
            let mode = "100644";
            regular_modes.push(mode);
        } else if file_type.is_dir() {
            let Some(object) = gitlinks.get(path) else {
                bail!("Unsupported directory in the worktree snapshot: {path}");
            };
            index_lines.push(format!("160000 {object}\t{path}"));
        } else {
            bail!("Unsupported file type in the worktree snapshot: {path}");
        }
    }

    if !regular.is_empty() {
        let mut paths_file = tempfile::NamedTempFile::new_in(&temp)?;
        for path in &regular {
            writeln!(paths_file, "{path}")?;
        }
        let result = git_env(
            root,
            &["hash-object", "--no-filters", "-w", "--stdin-paths"],
            &envs,
            Some(paths_file.path()),
            120,
        )
        .await?;
        ensure!(
            result.status.success(),
            "{}",
            snapshot_error(&result, "hash worktree files")
        );
        let hash_output = String::from_utf8(result.stdout)?;
        let hashes: Vec<&str> = hash_output
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect();
        ensure!(
            hashes.len() == regular.len(),
            "The snapshot hash count did not match the worktree file count"
        );
        for ((path, mode), object) in regular.iter().zip(regular_modes).zip(hashes) {
            index_lines.push(format!("{mode} {object}\t{path}"));
        }
    }

    let mut index_file = tempfile::NamedTempFile::new_in(&temp)?;
    for line in &index_lines {
        writeln!(index_file, "{line}")?;
    }
    let updated = git_env(
        root,
        &["update-index", "--index-info"],
        &envs,
        Some(index_file.path()),
        120,
    )
    .await?;
    ensure!(
        updated.status.success(),
        "{}",
        snapshot_error(&updated, "build the snapshot index")
    );
    let written = git_env(root, &["write-tree"], &envs, None, 30).await?;
    ensure!(
        written.status.success(),
        "Cannot write the snapshot tree: {}",
        String::from_utf8_lossy(&written.stderr[..written.stderr.len().min(2048)])
    );
    Ok(String::from_utf8(written.stdout)?.trim().to_owned())
}

async fn changes(
    root: &str,
    before: &str,
    after: &str,
    objects: &Path,
    real: &Path,
) -> Result<Vec<Change>> {
    let envs = [
        ("GIT_OBJECT_DIRECTORY", objects),
        ("GIT_ALTERNATE_OBJECT_DIRECTORIES", real),
    ];
    let numstat = git_env(
        root,
        &[
            "diff",
            "--numstat",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            before,
            after,
            "--",
        ],
        &envs,
        None,
        60,
    )
    .await?;
    ensure!(
        numstat.status.success(),
        "Cannot read snapshot statistics: {}",
        String::from_utf8_lossy(&numstat.stderr[..numstat.stderr.len().min(2048)])
    );
    let mut stats = std::collections::BTreeMap::new();
    for line in String::from_utf8_lossy(&numstat.stdout).lines() {
        let mut parts = line.split('\t');
        let additions = parts.next().and_then(|value| value.parse::<u64>().ok());
        let deletions = parts.next().and_then(|value| value.parse::<u64>().ok());
        let Some(path) = parts.next() else {
            continue;
        };
        stats.insert(path.to_owned(), (additions, deletions));
    }
    let names = git_env(
        root,
        &[
            "diff",
            "--name-status",
            "-z",
            "--no-ext-diff",
            "--no-textconv",
            before,
            after,
            "--",
        ],
        &envs,
        None,
        60,
    )
    .await?;
    ensure!(
        names.status.success(),
        "Cannot read snapshot files: {}",
        String::from_utf8_lossy(&names.stderr[..names.stderr.len().min(2048)])
    );
    let mut fields = names
        .stdout
        .split(|byte| *byte == 0)
        .map(|field| String::from_utf8_lossy(field).into_owned());
    let mut rows = Vec::new();
    while let Some(status) = fields.next() {
        if status.is_empty() {
            continue;
        }
        let path = fields.next().unwrap_or_default();
        let (path, old_path) = if status.starts_with('R') || status.starts_with('C') {
            let new_path = fields.next().unwrap_or_default();
            (new_path, Some(path))
        } else {
            (path, None)
        };
        let (additions, deletions) = stats.get(&path).copied().unwrap_or((None, None));
        rows.push(Change {
            status,
            path,
            old_path,
            additions,
            deletions,
        });
    }
    Ok(rows)
}

async fn capture_end(
    root: &str,
    turn: &mut Turn,
    status: &str,
    error: Option<String>,
) -> Result<()> {
    let mut failure = error;
    let paths = object_paths(root).await;
    if let Ok((objects, real)) = paths {
        match snapshot_tree(root, &objects, &real).await {
            Ok(tree) => turn.after_tree = Some(tree),
            Err(error) => failure = Some(format!("Cannot capture the end snapshot: {error:#}")),
        }
        if let (Some(before), Some(after)) = (&turn.before_tree, &turn.after_tree) {
            let patch = git_env(
                root,
                &[
                    "diff",
                    "--binary",
                    "--full-index",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--no-color",
                    before,
                    after,
                    "--",
                ],
                &[
                    ("GIT_OBJECT_DIRECTORY", objects.as_path()),
                    ("GIT_ALTERNATE_OBJECT_DIRECTORIES", real.as_path()),
                ],
                None,
                120,
            )
            .await;
            match patch {
                Ok(patch) if patch.status.success() => {
                    if patch.stdout.len() > 64 * 1024 * 1024 {
                        failure = Some(
                            "The snapshot patch is too large; this iteration is incomplete".into(),
                        );
                    } else {
                        let file = patch_file(root, &turn.id)?;
                        super::feedback::parent_dir(&file)?;
                        let mut temporary = tempfile::NamedTempFile::new_in(
                            file.parent().context("Patch has no parent directory")?,
                        )?;
                        temporary.as_file_mut().write_all(&patch.stdout)?;
                        temporary.persist(&file).map_err(|error| error.error)?;
                        turn.patch = Some(
                            file.to_str()
                                .context("Last Turn patch path must be UTF-8")?
                                .to_owned(),
                        );
                        match changes(root, before, after, &objects, &real).await {
                            Ok(rows) => turn.files = rows,
                            Err(error) => {
                                failure = Some(format!("Cannot read snapshot files: {error:#}"))
                            }
                        }
                    }
                }
                Ok(patch) => {
                    failure = Some(format!(
                        "Cannot create the snapshot patch: {}",
                        String::from_utf8_lossy(&patch.stderr[..patch.stderr.len().min(2048)])
                    ))
                }
                Err(error) => {
                    failure = Some(format!("Cannot create the snapshot patch: {error:#}"))
                }
            }
        } else if failure.is_none() {
            failure = Some("The iteration has no usable before/after snapshot".into());
        }
    } else if failure.is_none() {
        failure = Some("Cannot locate the Git object directory".into());
    }
    if let Some(error) = failure {
        turn.error = Some(error);
    }
    let has_patch = turn
        .patch
        .as_deref()
        .is_some_and(|patch| Path::new(patch).exists());
    turn.status = if turn.error.is_some() || !has_patch {
        if matches!(status, "interrupted" | "failed") {
            status.into()
        } else {
            "incomplete".into()
        }
    } else {
        status.into()
    };
    turn.ended_at = Some(now());
    Ok(())
}

fn active(store: &Store) -> Option<&Turn> {
    store
        .iterations
        .iter()
        .find(|turn| matches!(turn.status.as_str(), "running" | "stopping"))
}

fn active_mut(store: &mut Store) -> Option<&mut Turn> {
    store
        .iterations
        .iter_mut()
        .find(|turn| matches!(turn.status.as_str(), "running" | "stopping"))
}

fn grace_ms() -> u64 {
    std::env::var("TESSERA_LAST_TURN_GRACE_MS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(2000)
}

fn retention_limit() -> usize {
    std::env::var("TESSERA_LAST_TURN_LIMIT")
        .ok()
        .and_then(|value| value.parse().ok())
        .filter(|value| (1..=1000).contains(value))
        .unwrap_or(10)
}

fn finalize_stale(store: &mut Store) -> bool {
    let now = now();
    let grace = grace_ms();
    let stale = std::env::var("TESSERA_LAST_TURN_STALE_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(24 * 60 * 60 * 1000);
    let mut changed = false;
    for turn in &mut store.iterations {
        if turn.status == "running" && now.saturating_sub(turn.started_at) >= stale {
            turn.status = "incomplete".into();
            turn.error = Some("No lifecycle event was observed for this running iteration".into());
            turn.ended_at = Some(now);
            changed = true;
        }
        if turn.status == "stopping"
            && turn
                .stopped_at
                .is_some_and(|stopped| now.saturating_sub(stopped) >= grace)
        {
            let has_patch = turn
                .patch
                .as_deref()
                .is_some_and(|patch| Path::new(patch).exists());
            turn.status = if turn.error.is_some() || !has_patch {
                "incomplete".into()
            } else {
                "completed".into()
            };
            turn.ended_at = turn.stopped_at;
            changed = true;
        }
    }
    changed
}

async fn finalize_orphans(root: &str, store: &mut Store) -> Result<bool> {
    let target = super::feedback::assigned_target(root)?;
    let mut changed = false;
    for index in 0..store.iterations.len() {
        let turn = &store.iterations[index];
        if !matches!(turn.status.as_str(), "running" | "stopping") {
            continue;
        }
        let belongs = target.as_ref().is_some_and(|target| {
            target.session == turn.session && target.host.eq_ignore_ascii_case(&turn.harness)
        });
        if belongs {
            continue;
        }
        let turn = &mut store.iterations[index];
        capture_end(
            root,
            turn,
            "incomplete",
            Some("The worktree assignment changed before an idle boundary".into()),
        )
        .await?;
        changed = true;
    }
    Ok(changed)
}

fn prune_with_limit(store: &mut Store, limit: usize) -> Result<Vec<PathBuf>> {
    if store.iterations.len() <= limit {
        return Ok(Vec::new());
    }
    let mut order: Vec<(usize, u64)> = store
        .iterations
        .iter()
        .enumerate()
        .map(|(index, turn)| (index, turn.started_at))
        .collect();
    order.sort_by_key(|(_, started)| std::cmp::Reverse(*started));
    let keep: std::collections::HashSet<usize> = order
        .into_iter()
        .enumerate()
        .filter(|(rank, (index, _))| *rank < limit || store.iterations[*index].referenced)
        .map(|(_, (index, _))| index)
        .collect();
    let mut kept = Vec::new();
    let mut removed = Vec::new();
    for (index, turn) in store.iterations.drain(..).enumerate() {
        if keep.contains(&index) {
            kept.push(turn);
        } else if let Some(patch) = turn.patch {
            removed.push(PathBuf::from(patch));
        }
    }
    store.iterations = kept;
    Ok(removed)
}

fn session_of(input: &HookInput) -> Option<String> {
    input.session_id.clone().or_else(|| input.session.clone())
}

fn event_of(input: &HookInput, harness: &str) -> Option<String> {
    if let Some(event) = &input.event {
        return Some(event.to_ascii_lowercase());
    }
    let event = match harness {
        "codex" => input.hook_event_name.as_deref()?,
        _ => return None,
    };
    Some(
        match event {
            "UserPromptSubmit" => "prompt",
            "Stop" => "idle",
            "Interrupt" => "interrupt",
            "SessionEnd" => "end",
            _ => return None,
        }
        .into(),
    )
}

async fn worktree_from(cwd: Option<&str>) -> Result<Option<String>> {
    let dir = cwd
        .map(OsString::from)
        .unwrap_or(std::env::current_dir()?.into_os_string());
    Ok(super::feedback::worktree(Some(dir.as_os_str())).await.ok())
}

fn assigned(harness: &str, session: &str, target: &super::feedback::Target) -> bool {
    target.host.eq_ignore_ascii_case(harness) && target.session == session
}

async fn hook(harness: &str, _args: &[OsString]) -> Result<()> {
    let mut text = String::new();
    io::stdin().read_to_string(&mut text)?;
    ensure!(!text.trim().is_empty(), "Hook input is empty");
    let input: HookInput = serde_json::from_str(&text).context("Invalid hook payload")?;
    let Some(event) = event_of(&input, harness) else {
        return Ok(());
    };
    let Some(session) = session_of(&input) else {
        return Ok(());
    };
    let Some(root) = worktree_from(input.cwd.as_deref()).await? else {
        return Ok(());
    };
    let target = super::feedback::assigned_target(&root)?;
    if let Some(target) = &target {
        if !assigned(harness, &session, target) {
            write_diagnostic(
                &root,
                &event,
                &session,
                Some(target.clone()),
                "session-mismatch",
            );
            return Ok(());
        }
    } else {
        write_diagnostic(&root, &event, &session, None, "not-assigned");
        return Ok(());
    }
    let _lock = lock_file_wait(&root, 30_000)?;
    let mut store = load(&root)?;
    finalize_stale(&mut store);
    finalize_orphans(&root, &mut store).await?;
    match event.as_str() {
        "prompt" => {
            let mut resume = false;
            if let Some(index) = store
                .iterations
                .iter()
                .position(|turn| matches!(turn.status.as_str(), "running" | "stopping"))
            {
                let same_session = store.iterations[index].session == session;
                let stopped = store.iterations[index].status == "stopping";
                let referenced = store.iterations[index].referenced;
                let different_turn = store.iterations[index].turn_id.is_some()
                    && input.turn_id.is_some()
                    && store.iterations[index].turn_id != input.turn_id;
                if !same_session || (stopped && different_turn) || referenced {
                    let turn = &mut store.iterations[index];
                    if (stopped && different_turn) || (referenced && stopped) {
                        turn.status = if turn.patch.is_some() && turn.error.is_none() {
                            "completed".into()
                        } else {
                            "incomplete".into()
                        };
                        turn.ended_at = turn.stopped_at.or(Some(now()));
                    } else {
                        capture_end(
                            &root,
                            turn,
                            "incomplete",
                            Some("The model session was reassigned before an idle boundary".into()),
                        )
                        .await?;
                    }
                } else {
                    resume = true;
                }
            }
            if resume {
                if let Some(turn) = active_mut(&mut store) {
                    turn.status = "running".into();
                    turn.stopped_at = None;
                    turn.ended_at = None;
                    turn.after_tree = None;
                    if let Some(patch) = turn.patch.take() {
                        let _ = fs::remove_file(patch);
                    }
                    turn.files.clear();
                    turn.error = None;
                    if turn.turn_id.is_none() {
                        turn.turn_id = input.turn_id.clone();
                    }
                }
            } else {
                let captured = match object_paths(&root).await {
                    Ok((objects, real)) => snapshot_tree(&root, &objects, &real).await,
                    Err(error) => Err(error),
                };
                let (tree, error) = match captured {
                    Ok(tree) => (Some(tree), None),
                    Err(error) => (
                        None,
                        Some(format!(
                            "The initial worktree snapshot was unavailable: {error:#}"
                        )),
                    ),
                };
                let turn = Turn {
                    id: uuid::Uuid::new_v4().to_string(),
                    harness: harness.into(),
                    session,
                    turn_id: input.turn_id.clone(),
                    status: if tree.is_some() {
                        "running"
                    } else {
                        "incomplete"
                    }
                    .into(),
                    started_at: now(),
                    stopped_at: None,
                    ended_at: None,
                    before_tree: tree,
                    after_tree: None,
                    patch: None,
                    files: Vec::new(),
                    error,
                    boundary: boundary_for(harness).into(),
                    referenced: false,
                };
                store.iterations.push(turn);
            }
        }
        "idle" | "stop" => {
            if let Some(turn) = active_mut(&mut store) {
                capture_end(&root, turn, "stopping", None).await?;
                turn.stopped_at = Some(now());
            } else {
                let duplicate = input.turn_id.as_ref().is_some_and(|turn_id| {
                    store.iterations.iter().any(|turn| {
                        turn.session == session && turn.turn_id.as_deref() == Some(turn_id.as_str())
                    })
                });
                if !duplicate && input.turn_id.is_some() {
                    store.iterations.push(Turn {
                        id: uuid::Uuid::new_v4().to_string(),
                        harness: harness.into(),
                        session,
                        turn_id: input.turn_id.clone(),
                        status: "incomplete".into(),
                        started_at: now(),
                        stopped_at: None,
                        ended_at: Some(now()),
                        before_tree: None,
                        after_tree: None,
                        patch: None,
                        files: Vec::new(),
                        error: Some(
                            "No baseline was available for this turn; the iteration is incomplete"
                                .into(),
                        ),
                        boundary: "missing-baseline".into(),
                        referenced: false,
                    });
                }
            }
        }
        "interrupt" => {
            if let Some(index) = store
                .iterations
                .iter()
                .position(|turn| matches!(turn.status.as_str(), "running" | "stopping"))
            {
                {
                    let turn = &mut store.iterations[index];
                    turn.status = "interrupted".into();
                    turn.error = Some("The turn was interrupted".into());
                    turn.ended_at = Some(now());
                }
                save_store(&root, &store)?;
                let turn = &mut store.iterations[index];
                capture_end(
                    &root,
                    turn,
                    "interrupted",
                    Some("The turn was interrupted".into()),
                )
                .await?;
            }
        }
        "failed" | "error" => {
            if let Some(turn) = active_mut(&mut store) {
                capture_end(
                    &root,
                    turn,
                    "failed",
                    Some(
                        input
                            .reason
                            .clone()
                            .or(input.last_assistant_message.clone())
                            .unwrap_or_else(|| "The harness reported an execution error".into()),
                    ),
                )
                .await?;
            }
        }
        "end" => {
            if let Some(turn) = active_mut(&mut store) {
                if turn.status == "stopping" {
                    let has_patch = turn
                        .patch
                        .as_deref()
                        .is_some_and(|patch| Path::new(patch).exists());
                    turn.status = if has_patch && turn.error.is_none() {
                        "completed".into()
                    } else {
                        "incomplete".into()
                    };
                    turn.ended_at = turn.stopped_at.or(Some(now()));
                } else {
                    // SessionEnd is limited to three seconds by Codex; do not
                    // start a long snapshot that would be killed mid-write.
                    turn.status = "incomplete".into();
                    turn.error = Some("The session ended before an idle boundary".into());
                    turn.ended_at = Some(now());
                    save_store(&root, &store)?;
                }
            }
        }
        _ => {}
    }
    let removed = prune_with_limit(&mut store, retention_limit())?;
    save_store(&root, &store)?;
    for path in removed {
        let _ = fs::remove_file(path);
    }
    clear_diagnostic(&root);
    Ok(())
}

fn view(turn: &Turn) -> Value {
    let patch_exists = turn
        .patch
        .as_deref()
        .is_some_and(|patch| Path::new(patch).exists());
    json!({
        "id": turn.id,
        "harness": turn.harness,
        "session": turn.session,
        "turn_id": turn.turn_id,
        "status": turn.status,
        "started_at": turn.started_at,
        "stopped_at": turn.stopped_at,
        "ended_at": turn.ended_at,
        "patch": turn.patch,
        "patch_exists": patch_exists,
        "files": turn.files,
        "error": turn.error,
        "boundary": turn.boundary,
        "referenced": turn.referenced,
    })
}

fn list_summary(store: &Store) -> Vec<Value> {
    let mut turns: Vec<&Turn> = store.iterations.iter().collect();
    turns.sort_by_key(|turn| std::cmp::Reverse(turn.started_at));
    turns.iter().map(|turn| view(turn)).collect()
}

async fn current(root: &str, json_output: bool) -> Result<()> {
    let _lock = lock_file_wait(root, 1000)?;
    let mut store = load(root)?;
    let mut changed = finalize_orphans(root, &mut store).await?;
    changed |= finalize_stale(&mut store);
    if changed {
        save_store(root, &store)?;
    }
    let latest = store.iterations.iter().max_by_key(|turn| turn.started_at);
    let active = active(&store);
    if json_output {
        println!(
            "{}",
            json!({
                "version": 1,
                "worktree": root,
                "assigned": super::feedback::assigned_target(root)?,
                "last_ignored": read_diagnostic(root),
                "current": active.map(view),
                "latest": latest.map(view),
                "iterations": list_summary(&store),
                "count": store.iterations.len(),
            })
        );
        return Ok(());
    }
    match latest {
        Some(turn) => println!(
            "{} {} · {} · {} file(s)",
            turn.status,
            turn.harness,
            turn.session,
            turn.files.len()
        ),
        None => {
            println!("No Last Turn iterations captured for {root}");
            if let Some(diagnostic) = read_diagnostic(root) {
                if let Some(assigned) = diagnostic.assigned {
                    println!(
                        "Last {} from {} was ignored: {} (assigned {} {})",
                        diagnostic.event,
                        diagnostic.session,
                        diagnostic.reason,
                        assigned.host,
                        assigned.session
                    );
                } else {
                    println!(
                        "Last {} from {} was ignored: {} (no agent assigned)",
                        diagnostic.event, diagnostic.session, diagnostic.reason
                    );
                }
            }
        }
    }
    if let Some(turn) = active {
        println!("Running: {} (started {})", turn.id, turn.started_at);
    }
    Ok(())
}

async fn list(root: &str, json_output: bool) -> Result<()> {
    let _lock = lock_file_wait(root, 1000)?;
    let mut store = load(root)?;
    let mut changed = finalize_orphans(root, &mut store).await?;
    changed |= finalize_stale(&mut store);
    if changed {
        save_store(root, &store)?;
    }
    if json_output {
        println!(
            "{}",
            json!({
                "version": 1,
                "worktree": root,
                "limit": retention_limit(),
                "iterations": list_summary(&store),
            })
        );
        return Ok(());
    }
    for turn in list_summary(&store) {
        println!(
            "{} {} · {} · {} file(s)",
            turn["status"].as_str().unwrap_or(""),
            turn["id"].as_str().unwrap_or(""),
            turn["harness"].as_str().unwrap_or(""),
            turn["files"].as_array().map(Vec::len).unwrap_or(0)
        );
    }
    Ok(())
}

async fn patch(root: &str, id: &str) -> Result<()> {
    let _lock = lock_file(root)?;
    let mut store = load(root)?;
    finalize_stale(&mut store);
    let turn = store
        .iterations
        .iter()
        .find(|turn| turn.id == id)
        .context("Unknown Last Turn iteration")?;
    let patch = turn
        .patch
        .as_deref()
        .context("This iteration has no patch")?;
    io::stdout().write_all(&fs::read(patch)?)?;
    Ok(())
}

async fn reference(root: &str, id: &str, referenced: bool) -> Result<()> {
    let _lock = lock_file(root)?;
    let mut store = load(root)?;
    let turn = store
        .iterations
        .iter_mut()
        .find(|turn| turn.id == id)
        .context("Unknown Last Turn iteration")?;
    turn.referenced = referenced;
    let removed = prune_with_limit(&mut store, retention_limit())?;
    save_store(root, &store)?;
    for path in removed {
        let _ = fs::remove_file(path);
    }
    Ok(())
}

async fn dispatch(root: &str, args: &[OsString]) -> Result<()> {
    match args.first().and_then(|arg| arg.to_str()) {
        Some("hook") if args.len() == 2 => {
            let harness = args[1].to_str().context("Invalid harness")?;
            ensure!(
                harness == "codex" || harness == "opencode",
                "Unsupported Last Turn harness"
            );
            hook(harness, &args[2..]).await
        }
        Some("current") => current(root, args.iter().any(|arg| arg == "--json")).await,
        Some("list" | "ls") => list(root, args.iter().any(|arg| arg == "--json")).await,
        Some("patch") if args.len() == 2 => {
            patch(root, args[1].to_str().context("Invalid iteration id")?).await
        }
        Some("reference") if args.len() == 2 => {
            reference(
                root,
                args[1].to_str().context("Invalid iteration id")?,
                true,
            )
            .await
        }
        Some("unreference") if args.len() == 2 => {
            reference(
                root,
                args[1].to_str().context("Invalid iteration id")?,
                false,
            )
            .await
        }
        _ => bail!(
            "Usage: tessera-review turn current|list|patch ID|reference ID|unreference ID|hook HARNESS"
        ),
    }
}

pub async fn entry(args: &[OsString]) -> Result<()> {
    if args.first().and_then(|arg| arg.to_str()) == Some("hook") {
        let harness = args
            .get(1)
            .and_then(|arg| arg.to_str())
            .context("Invalid harness")?;
        ensure!(
            harness == "codex" || harness == "opencode",
            "Unsupported Last Turn harness"
        );
        return hook(harness, &args[2..]).await;
    }
    let root = super::feedback::worktree(None).await?;
    dispatch(&root, args).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retention_keeps_limit_and_referenced_patches() {
        let root = tempfile::TempDir::new().unwrap();
        let worktree = root.path().join("worktree");
        fs::create_dir(&worktree).unwrap();
        let tree = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";
        let mut store = Store {
            version: 1,
            worktree: worktree.to_str().unwrap().into(),
            iterations: Vec::new(),
        };
        let folder = patch_dir(store.worktree.as_str()).unwrap();
        fs::create_dir_all(&folder).unwrap();
        for index in 0..4 {
            let patch = folder.join(format!("{index}.patch"));
            fs::write(&patch, "patch").unwrap();
            store.iterations.push(Turn {
                id: index.to_string(),
                harness: "codex".into(),
                session: "s".into(),
                turn_id: None,
                status: "completed".into(),
                started_at: index,
                stopped_at: None,
                ended_at: None,
                before_tree: Some(tree.into()),
                after_tree: Some(tree.into()),
                patch: Some(patch.to_str().unwrap().into()),
                files: Vec::new(),
                error: None,
                boundary: "unverified".into(),
                referenced: index == 0,
            });
        }
        let removed = prune_with_limit(&mut store, 2).unwrap();
        for path in removed {
            let _ = fs::remove_file(path);
        }
        assert!(store.iterations.iter().any(|turn| turn.id == "0"));
        assert!(store.iterations.iter().any(|turn| turn.id == "3"));
        assert_eq!(store.iterations.len(), 3);
        assert!(!folder.join("1.patch").exists());
        assert!(folder.join("2.patch").exists());
    }

    #[test]
    fn hook_events_are_normalized_and_sessions_must_match() {
        let codex = HookInput {
            session_id: Some("s".into()),
            session: None,
            cwd: None,
            hook_event_name: Some("UserPromptSubmit".into()),
            event: None,
            turn_id: Some("t".into()),
            last_assistant_message: None,
            reason: None,
        };
        assert_eq!(event_of(&codex, "codex").as_deref(), Some("prompt"));
        let opencode = HookInput {
            session_id: Some("s".into()),
            session: None,
            cwd: None,
            hook_event_name: None,
            event: Some("idle".into()),
            turn_id: None,
            last_assistant_message: None,
            reason: None,
        };
        assert_eq!(event_of(&opencode, "opencode").as_deref(), Some("idle"));
        let target = super::super::feedback::Target {
            host: "codex".into(),
            session: "s".into(),
        };
        assert!(assigned("Codex", "s", &target));
        assert!(!assigned("codex", "other", &target));
    }
}
