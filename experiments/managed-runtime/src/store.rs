use crate::{git::Worktree, timestamp};
use anyhow::{Context, Result, bail};
use clap::ValueEnum;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
pub enum Harness {
    Codex,
    Opencode,
}

impl Harness {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Opencode => "opencode",
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Task {
    pub id: String,
    pub host_id: String,
    pub name: String,
    pub worktree: PathBuf,
    pub common_dir: PathBuf,
    pub branch: String,
    pub base_ref: String,
    pub base_oid: String,
    pub state: String,
    pub harness: Option<String>,
    pub session_id: Option<String>,
    pub assignment_version: i64,
    pub created_at: i64,
}

#[derive(Debug, Serialize)]
pub struct Revision {
    pub id: String,
    pub task_id: String,
    pub base_oid: String,
    pub head_oid: String,
    pub sha256: String,
    pub bytes: usize,
    pub untracked_count: usize,
    pub created_at: i64,
}

#[derive(Debug, Serialize)]
pub struct ManagedSession {
    pub task_id: String,
    pub assignment_version: i64,
    pub harness: String,
    pub session_id: String,
    pub origin_run: String,
    pub last_run: String,
    pub environment: Value,
}

pub struct Store {
    connection: Connection,
}

#[derive(Debug, Serialize)]
pub struct Preview {
    pub revision_id: String,
    pub inbox_dir: String,
    #[serde(skip_serializing)]
    pub request: Value,
    pub receipt: Option<Value>,
    pub state: String,
}

impl Store {
    /// Permission guards must never create, migrate, or chmod the registry.
    pub fn read_only(directory: &Path) -> Result<Self> {
        let connection = Connection::open_with_flags(
            directory.join("registry.sqlite3"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        connection.busy_timeout(std::time::Duration::from_millis(200))?;
        let version: u32 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version != 4 {
            bail!(
                "Guard requires registry schema 4; refusing to migrate during a permission check"
            );
        }
        Ok(Self { connection })
    }

    pub fn open(directory: &Path) -> Result<Self> {
        if !directory.exists() {
            std::fs::create_dir_all(directory)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700))?;
            }
        }
        let database = directory.join("registry.sqlite3");
        let mut connection = Connection::open(&database).context("Cannot open task registry")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&database, std::fs::Permissions::from_mode(0o600))?;
        }
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        // Serialize schema initialization across concurrent CLI processes.
        let transaction =
            connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let version: u32 =
            transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version > 4 {
            bail!("Registry schema {version} is newer than supported schema 4");
        }
        transaction.execute_batch(
            "CREATE TABLE IF NOT EXISTS metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE TABLE IF NOT EXISTS tasks (
                id TEXT PRIMARY KEY, host_id TEXT NOT NULL, name TEXT NOT NULL,
                worktree TEXT NOT NULL UNIQUE, common_dir TEXT NOT NULL, branch TEXT NOT NULL,
                base_ref TEXT NOT NULL, base_oid TEXT NOT NULL,
                state TEXT NOT NULL CHECK(state IN ('active','completed')),
                harness TEXT, session_id TEXT, assignment_version INTEGER NOT NULL DEFAULT 0,
                created_at INTEGER NOT NULL,
                CHECK((harness IS NULL) = (session_id IS NULL))
             );
             CREATE TABLE IF NOT EXISTS revisions (
                id TEXT PRIMARY KEY, task_id TEXT NOT NULL REFERENCES tasks(id),
                base_oid TEXT NOT NULL, head_oid TEXT NOT NULL, sha256 TEXT NOT NULL,
                patch BLOB NOT NULL, untracked_count INTEGER NOT NULL, created_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS preview_publications (
                revision_id TEXT PRIMARY KEY REFERENCES revisions(id),
                inbox_dir TEXT NOT NULL, request_json TEXT NOT NULL, receipt_json TEXT,
                state TEXT NOT NULL CHECK(state IN ('pending','confirmed'))
             );
             CREATE UNIQUE INDEX IF NOT EXISTS active_session_assignment
                ON tasks(harness,session_id) WHERE state='active' AND session_id IS NOT NULL;
             CREATE TABLE IF NOT EXISTS agent_runs (
                id TEXT PRIMARY KEY, task_id TEXT NOT NULL REFERENCES tasks(id),
                harness TEXT NOT NULL, session_id TEXT,
                state TEXT NOT NULL CHECK(state IN ('starting','running','stopped','blocked')),
                created_at INTEGER NOT NULL
             );
             CREATE UNIQUE INDEX IF NOT EXISTS exclusive_agent_run
                ON agent_runs(task_id) WHERE state != 'stopped';
             CREATE TABLE IF NOT EXISTS managed_sessions (
                task_id TEXT NOT NULL REFERENCES tasks(id), assignment_version INTEGER NOT NULL,
                harness TEXT NOT NULL, session_id TEXT NOT NULL,
                origin_run TEXT NOT NULL REFERENCES agent_runs(id),
                last_run TEXT NOT NULL REFERENCES agent_runs(id),
                environment_json TEXT NOT NULL,
                PRIMARY KEY(task_id,assignment_version)
             );
             CREATE TABLE IF NOT EXISTS run_environments (
                run_id TEXT PRIMARY KEY REFERENCES agent_runs(id), environment_json TEXT NOT NULL
             );
             PRAGMA user_version = 4;",
        )?;
        transaction.execute(
            "INSERT OR IGNORE INTO metadata VALUES ('host_id', ?1)",
            [Uuid::new_v4().to_string()],
        )?;
        transaction.commit()?;
        connection.pragma_update(None, "foreign_keys", true)?;
        Ok(Self { connection })
    }

    pub fn create(
        &self,
        name: &str,
        worktree: &Worktree,
        base_ref: &str,
        base_oid: &str,
    ) -> Result<Task> {
        if name.trim().is_empty() || name.contains(['\n', '\r']) || name.chars().count() > 120 {
            bail!("Task name must be a non-empty single line of at most 120 characters");
        }
        let path = worktree
            .path
            .to_str()
            .context("Non-UTF-8 worktree path is unsupported")?;
        let common = worktree
            .common_dir
            .to_str()
            .context("Non-UTF-8 Git common directory is unsupported")?;
        let id = Uuid::new_v4().to_string();
        self.connection.execute(
            "INSERT INTO tasks (id, host_id, name, worktree, common_dir, branch, base_ref, base_oid, state, created_at)
             VALUES (?1, (SELECT value FROM metadata WHERE key='host_id'), ?2, ?3, ?4, ?5, ?6, ?7, 'active', ?8)",
            params![id, name, path, common, worktree.branch, base_ref, base_oid, timestamp()]
        ).context("Cannot register task; a worktree can belong to only one task")?;
        self.get(&id)
    }

    fn task_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Task> {
        Ok(Task {
            id: row.get(0)?,
            host_id: row.get(1)?,
            name: row.get(2)?,
            worktree: PathBuf::from(row.get::<_, String>(3)?),
            common_dir: PathBuf::from(row.get::<_, String>(4)?),
            branch: row.get(5)?,
            base_ref: row.get(6)?,
            base_oid: row.get(7)?,
            state: row.get(8)?,
            harness: row.get(9)?,
            session_id: row.get(10)?,
            assignment_version: row.get(11)?,
            created_at: row.get(12)?,
        })
    }

    pub fn get(&self, id: &str) -> Result<Task> {
        self.connection
            .query_row("SELECT * FROM tasks WHERE id=?1", [id], Self::task_row)
            .optional()?
            .with_context(|| format!("Unknown task {id}"))
    }

    pub fn list(&self) -> Result<Vec<Task>> {
        let mut statement = self
            .connection
            .prepare("SELECT * FROM tasks ORDER BY created_at, id")?;
        Ok(statement
            .query_map([], Self::task_row)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn state(&mut self, id: &str, state: &str) -> Result<Task> {
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        Self::require_no_run(&transaction, id)?;
        if transaction.execute("UPDATE tasks SET state=?1 WHERE id=?2", params![state, id])? != 1 {
            bail!("Unknown task {id}");
        }
        transaction.commit()?;
        self.get(id)
    }

    pub fn assign(
        &mut self,
        id: &str,
        harness: Harness,
        session: &str,
        replace: bool,
    ) -> Result<Task> {
        if session.trim().is_empty() {
            bail!("Session ID cannot be empty");
        }
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        Self::require_no_run(&transaction, id)?;
        let current = transaction
            .query_row("SELECT * FROM tasks WHERE id=?1", [id], Self::task_row)
            .optional()?
            .with_context(|| format!("Unknown task {id}"))?;
        if current.state != "active" {
            bail!("Resume a completed task before assigning an agent");
        }
        if current.session_id.is_some() && !replace {
            bail!("Task already has an assigned agent; use --replace for an explicit handoff");
        }
        transaction.execute(
            "UPDATE tasks SET harness=?1, session_id=?2, assignment_version=assignment_version+1 WHERE id=?3",
            params![harness.as_str(), session, id]
        )?;
        transaction.commit()?;
        self.get(id)
    }

    pub fn unassign(&mut self, id: &str) -> Result<Task> {
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        Self::require_no_run(&transaction, id)?;
        let task = transaction
            .query_row("SELECT * FROM tasks WHERE id=?1", [id], Self::task_row)
            .optional()?
            .with_context(|| format!("Unknown task {id}"))?;
        if task.session_id.is_some() {
            transaction.execute("UPDATE tasks SET harness=NULL,session_id=NULL,assignment_version=assignment_version+1 WHERE id=?1",[id])?;
        }
        transaction.commit()?;
        self.get(id)
    }

    fn require_no_run(connection: &Connection, task: &str) -> Result<()> {
        let active: bool = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM agent_runs WHERE task_id=?1 AND state!='stopped')",
            [task],
            |row| row.get(0),
        )?;
        if active {
            bail!(
                "Task has an active or unresolved managed run; stop and verify its process before changing ownership or task state"
            );
        }
        Ok(())
    }

    /// Reserve before spawning. Uncertain process cleanup retains the reservation.
    pub fn begin_run(&mut self, task: &str, harness: Harness) -> Result<String> {
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        Self::require_no_run(&transaction, task)?;
        let current =
            transaction.query_row("SELECT * FROM tasks WHERE id=?1", [task], Self::task_row)?;
        if current.state != "active" || current.session_id.is_some() {
            bail!(
                "First managed launch requires an active, unassigned task; existing sessions are never adopted"
            );
        }
        let run = Uuid::new_v4().to_string();
        transaction.execute(
            "INSERT INTO agent_runs VALUES (?1,?2,?3,NULL,'starting',?4)",
            params![run, task, harness.as_str(), timestamp()],
        )?;
        transaction.commit()?;
        Ok(run)
    }

    pub fn run_environment(&self, run: &str, environment: &Value) -> Result<()> {
        let encoded = serde_json::to_string(environment)?;
        if self.connection.execute("INSERT INTO run_environments SELECT id,?2 FROM agent_runs WHERE id=?1 AND state='starting'",params![run,encoded])? != 1 {
            bail!("Only a starting run can record its native environment");
        }
        Ok(())
    }

    pub fn managed_session(&self, task: &str) -> Result<ManagedSession> {
        Self::managed_session_at(&self.connection, task)
    }

    fn managed_session_at(connection: &Connection, task: &str) -> Result<ManagedSession> {
        let row=connection.query_row(
            "SELECT m.task_id,m.assignment_version,m.harness,m.session_id,m.origin_run,m.last_run,m.environment_json FROM managed_sessions m JOIN tasks t ON t.id=m.task_id JOIN agent_runs r ON r.id=m.last_run JOIN agent_runs o ON o.id=m.origin_run WHERE r.task_id=m.task_id AND r.harness=m.harness AND r.session_id=m.session_id AND o.task_id=m.task_id AND o.harness=m.harness AND o.session_id=m.session_id AND o.state='stopped' AND t.id=?1 AND t.state='active' AND t.assignment_version=m.assignment_version AND t.harness=m.harness AND t.session_id=m.session_id AND r.state='stopped'",[task],|row|Ok((row.get::<_,String>(0)?,row.get::<_,i64>(1)?,row.get::<_,String>(2)?,row.get::<_,String>(3)?,row.get::<_,String>(4)?,row.get::<_,String>(5)?,row.get::<_,String>(6)?)))
            .optional()?.context("No matching managed session with a verified stopped run; external, legacy or changed assignments cannot be resumed")?;
        Ok(ManagedSession {
            task_id: row.0,
            assignment_version: row.1,
            harness: row.2,
            session_id: row.3,
            origin_run: row.4,
            last_run: row.5,
            environment: serde_json::from_str(&row.6)?,
        })
    }

    pub fn begin_resume(&mut self, expected: &ManagedSession) -> Result<String> {
        let tx = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        Self::require_no_run(&tx, &expected.task_id)?;
        let actual = Self::managed_session_at(&tx, &expected.task_id)?;
        if actual.assignment_version != expected.assignment_version
            || actual.session_id != expected.session_id
            || actual.harness != expected.harness
            || actual.origin_run != expected.origin_run
            || actual.last_run != expected.last_run
            || actual.environment != expected.environment
        {
            bail!("Managed session changed after continuation preflight");
        }
        let run = Uuid::new_v4().to_string();
        tx.execute(
            "INSERT INTO agent_runs VALUES (?1,?2,?3,?4,'starting',?5)",
            params![
                run,
                actual.task_id,
                actual.harness,
                actual.session_id,
                timestamp()
            ],
        )?;
        tx.execute(
            "UPDATE managed_sessions SET last_run=?1 WHERE task_id=?2 AND assignment_version=?3",
            params![run, actual.task_id, actual.assignment_version],
        )?;
        tx.commit()?;
        Ok(run)
    }

    pub fn bind_run(&mut self, run: &str, session: &str) -> Result<Task> {
        if session.trim().is_empty() {
            bail!("Managed session ID cannot be empty");
        }
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let (task, harness, existing): (String, String, Option<String>) = transaction.query_row(
            "SELECT task_id,harness,session_id FROM agent_runs WHERE id=?1 AND state='starting'",
            [run],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        if let Some(expected) = existing {
            if expected != session {
                bail!("Native runtime returned another session during continuation");
            }
            let valid:bool=transaction.query_row("SELECT EXISTS(SELECT 1 FROM managed_sessions m JOIN tasks t ON t.id=m.task_id WHERE t.id=?1 AND t.state='active' AND t.harness=?2 AND t.session_id=?3 AND m.assignment_version=t.assignment_version AND m.session_id=t.session_id AND m.harness=t.harness AND m.last_run=?4)",params![task,harness,session,run],|row|row.get(0))?;
            if !valid {
                bail!("Continuation lost its assignment provenance");
            }
        } else {
            if transaction.execute("UPDATE tasks SET harness=?1,session_id=?2,assignment_version=assignment_version+1 WHERE id=?3 AND state='active' AND session_id IS NULL",params![harness,session,task])?!=1 { bail!("Task changed before the native session could be bound"); }
            transaction.execute("INSERT INTO managed_sessions SELECT id,assignment_version,harness,session_id,?1,?1,COALESCE((SELECT environment_json FROM run_environments WHERE run_id=?1),'{}') FROM tasks WHERE id=?2",params![run,task])?;
        }
        transaction.execute(
            "UPDATE agent_runs SET session_id=?1,state='running' WHERE id=?2",
            params![session, run],
        )?;
        transaction.commit()?;
        self.get(&task)
    }

    pub fn check_run(&self, run: &str, task: &str, harness: Harness, session: &str) -> Result<()> {
        let valid: bool = self.connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM agent_runs r JOIN tasks t ON t.id=r.task_id WHERE r.id=?1 AND r.task_id=?2 AND r.harness=?3 AND r.session_id=?4 AND r.state='running' AND t.state='active' AND t.harness=r.harness AND t.session_id=r.session_id)",
            params![run,task,harness.as_str(),session],|row|row.get(0))?;
        if !valid {
            bail!("Managed run does not own this active task session");
        }
        Ok(())
    }

    pub fn finish_run(&self, run: &str, process_stopped: bool) -> Result<()> {
        let state = if process_stopped {
            "stopped"
        } else {
            "blocked"
        };
        if self.connection.execute(
            "UPDATE agent_runs SET state=?1 WHERE id=?2 AND state!='stopped'",
            params![state, run],
        )? != 1
        {
            bail!("Managed run is missing or already stopped");
        }
        Ok(())
    }

    pub fn run(&self, id: &str) -> Result<Value> {
        self.connection.query_row("SELECT task_id,harness,session_id,state,created_at FROM agent_runs WHERE id=?1",[id],|row|Ok(json!({"id":id,"task_id":row.get::<_,String>(0)?,"harness":row.get::<_,String>(1)?,"session_id":row.get::<_,Option<String>>(2)?,"state":row.get::<_,String>(3)?,"created_at":row.get::<_,i64>(4)?}))).optional()?.context("Unknown managed run")
    }

    pub fn runs(&self, task: &str) -> Result<Vec<Value>> {
        self.get(task)?;
        let mut statement=self.connection.prepare("SELECT id,harness,session_id,state,created_at FROM agent_runs WHERE task_id=?1 ORDER BY created_at,rowid")?;
        Ok(statement.query_map([task],|row|Ok(json!({"id":row.get::<_,String>(0)?,"harness":row.get::<_,String>(1)?,"session_id":row.get::<_,Option<String>>(2)?,"state":row.get::<_,String>(3)?,"created_at":row.get::<_,i64>(4)?})))?.collect::<rusqlite::Result<_>>()?)
    }

    pub fn capture(&self, task: &Task, capture: &crate::git::Capture) -> Result<Revision> {
        let revision = Revision {
            id: Uuid::new_v4().to_string(),
            task_id: task.id.clone(),
            base_oid: task.base_oid.clone(),
            head_oid: capture.head.clone(),
            sha256: capture.sha256.clone(),
            bytes: capture.patch.len(),
            untracked_count: capture.untracked_count,
            created_at: timestamp(),
        };
        let inserted = self.connection.execute(
            "INSERT INTO revisions (id,task_id,base_oid,head_oid,sha256,patch,untracked_count,created_at)
             SELECT ?1,?2,?3,?4,?5,?6,?7,?8 FROM tasks
             WHERE id=?2 AND state='active' AND base_oid=?3",
            params![
                revision.id,
                task.id,
                task.base_oid,
                capture.head,
                capture.sha256,
                capture.patch,
                i64::try_from(capture.untracked_count)?,
                revision.created_at
            ],
        )?;
        if inserted != 1 {
            bail!("Task was completed or its base changed during capture; no revision was stored");
        }
        Ok(revision)
    }

    pub fn export(&self, id: &str) -> Result<Vec<u8>> {
        self.connection
            .query_row("SELECT patch FROM revisions WHERE id=?1", [id], |row| {
                row.get(0)
            })
            .optional()?
            .with_context(|| format!("Unknown review revision {id}"))
    }

    pub fn revision(&self, id: &str) -> Result<Revision> {
        let task: String = self
            .connection
            .query_row("SELECT task_id FROM revisions WHERE id=?1", [id], |row| {
                row.get(0)
            })
            .optional()?
            .context("Unknown review revision")?;
        self.revisions(&task)?
            .into_iter()
            .find(|revision| revision.id == id)
            .context("Review revision disappeared")
    }

    pub fn revisions(&self, task: &str) -> Result<Vec<Revision>> {
        self.get(task)?;
        let mut statement = self.connection.prepare(
            "SELECT id,task_id,base_oid,head_oid,sha256,length(patch),untracked_count,created_at
             FROM revisions WHERE task_id=?1 ORDER BY created_at,id",
        )?;
        let rows = statement.query_map([task], |row| {
            Ok(Revision {
                id: row.get(0)?,
                task_id: row.get(1)?,
                base_oid: row.get(2)?,
                head_oid: row.get(3)?,
                sha256: row.get(4)?,
                bytes: usize::try_from(row.get::<_, i64>(5)?)
                    .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(5, -1))?,
                untracked_count: usize::try_from(row.get::<_, i64>(6)?)
                    .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(6, -1))?,
                created_at: row.get(7)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn preview(&self, revision: &str) -> Result<Option<Preview>> {
        let row: Option<(String,String,Option<String>,String)> = self.connection.query_row(
            "SELECT inbox_dir,request_json,receipt_json,state FROM preview_publications WHERE revision_id=?1",
            [revision], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?))).optional()?;
        row.map(|(inbox_dir, request, receipt, state)| {
            Ok(Preview {
                revision_id: revision.into(),
                inbox_dir,
                request: serde_json::from_str(&request)?,
                receipt: receipt
                    .map(|value| serde_json::from_str(&value))
                    .transpose()?,
                state,
            })
        })
        .transpose()
    }

    pub fn prepare_preview(
        &mut self,
        revision: &str,
        directory: &Path,
        guide: Option<Value>,
    ) -> Result<Preview> {
        let directory = directory
            .to_str()
            .context("Non-UTF-8 Inbox directory is unsupported")?;
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let (task_id, base_oid, patch): (String, String, Vec<u8>) = transaction
            .query_row(
                "SELECT task_id,base_oid,patch FROM revisions WHERE id=?1",
                [revision],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?
            .with_context(|| format!("Unknown review revision {revision}"))?;
        let task = transaction.query_row(
            "SELECT * FROM tasks WHERE id=?1",
            [&task_id],
            Self::task_row,
        )?;
        if task.state != "active" {
            bail!("Resume a completed task before publishing a review");
        }
        let existing: Option<(String, String)> = transaction
            .query_row(
                "SELECT inbox_dir,request_json FROM preview_publications WHERE revision_id=?1",
                [revision],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        if let Some((previous_directory, previous_request)) = existing {
            if previous_directory != directory {
                bail!("Revision is already bound to another Inbox data directory");
            }
            let previous: Value = serde_json::from_str(&previous_request)?;
            if guide
                .as_ref()
                .is_some_and(|guide| previous.get("guide") != Some(guide))
            {
                bail!(
                    "A publication retry must use the original guide; capture a new revision for a new guide"
                );
            }
        } else {
            if patch.is_empty() {
                bail!("Review revision contains no changes");
            }
            let patch = String::from_utf8(patch).context(
                "Inbox requires a UTF-8 unified diff; byte-exact export is still available",
            )?;
            let anchor: Option<String> = transaction.query_row(
                "SELECT receipt_json FROM preview_publications p JOIN revisions r ON r.id=p.revision_id
                 WHERE r.task_id=?1 AND p.state='confirmed' AND p.inbox_dir=?2
                 ORDER BY r.created_at,r.rowid LIMIT 1", params![task_id,directory], |row| row.get(0)).optional()?;
            let guide = guide.unwrap_or_else(||json!({
                "title": task.name, "intent":"Review the exact task changes. This overview was generated mechanically by Tessera.",
                "sections":[{"title":"Task changes","overview":"All captured changes are available in this review.","diffs":[]}],
                "unplacedFiles":[]
            }));
            let mut request = json!({
                "project_path":task.worktree,"agent_host":"tessera-preview",
                "agent_session":format!("tessera-preview:{}:{}",task.host_id,task.id),
                "agent_name":"Tessera preview","guide":guide,"patch":patch,
                "body":format!("Tessera preview for task {}, revision {}. Base: {}. Feedback is saved in this Inbox; automatic agent delivery is disabled.",task.id,revision,base_oid),
                "idempotency_key":format!("tessera-preview:{revision}")
            });
            if let Some(anchor) = anchor {
                let receipt: Value = serde_json::from_str(&anchor)?;
                request["reply_to"] = receipt
                    .get("message_id")
                    .filter(|id| id.is_string())
                    .context("Stored Inbox receipt has no message ID")?
                    .clone();
            } else {
                request["thread"] = json!(format!("Tessera task {}", task.id));
            }
            transaction.execute(
                "INSERT INTO preview_publications VALUES (?1,?2,?3,NULL,'pending')",
                params![revision, directory, serde_json::to_string(&request)?],
            )?;
        }
        transaction.commit()?;
        self.preview(revision)?
            .context("Publication intent was not stored")
    }

    pub fn confirm_preview(&mut self, revision: &str, receipt: &Value) -> Result<Preview> {
        for field in ["message_id", "thread_id"] {
            if !receipt[field]
                .as_str()
                .is_some_and(|id| id.starts_with("msg_"))
            {
                bail!("Inbox returned no valid {field}; publication remains pending");
            }
        }
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let existing: Option<String> = transaction
            .query_row(
                "SELECT receipt_json FROM preview_publications WHERE revision_id=?1",
                [revision],
                |row| row.get(0),
            )
            .optional()?
            .context("Publication intent is missing")?;
        if let Some(existing) = existing {
            let existing: Value = serde_json::from_str(&existing)?;
            if existing["message_id"] != receipt["message_id"] || existing["thread_id"] != receipt["thread_id"] {
                bail!("A confirmed publication cannot change its message or thread identity");
            }
        } else if transaction.execute("UPDATE preview_publications SET receipt_json=?1,state='confirmed' WHERE revision_id=?2",
            params![serde_json::to_string(receipt)?,revision])? != 1 { bail!("Publication intent is missing"); }
        transaction.commit()?;
        self.preview(revision)?
            .context("Publication receipt was not stored")
    }
}
