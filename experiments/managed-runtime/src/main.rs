use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use serde::Serialize;
use std::{io::Write, path::PathBuf};
use tessera_review::{
    agent, codex_guard,
    config::{self, Config},
    doctor, git, guard, inbox, policy,
    store::{Harness, Store},
};

#[derive(Parser)]
#[command(
    version,
    about = "Portable task-bound code review for CLI coding agents"
)]
struct Cli {
    #[arg(long, global = true, env = "TESSERA_CONFIG")]
    config: Option<PathBuf>,
    #[arg(long, global = true, env = "TESSERA_STATE_DIR")]
    state_dir: Option<PathBuf>,
    #[arg(long, global = true, help = "Emit compact versioned JSON")]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run or continue managed foreground sessions; no Inbox delivery or strict isolation
    Agent {
        #[command(subcommand)]
        command: AgentCommand,
    },
    /// Prepare a task guard candidate or check a live assignment; does not launch agents
    Guard {
        #[command(subcommand)]
        command: GuardCommand,
    },
    /// Generate policy candidates and run scoped checks; never installs hooks
    Policy {
        #[command(subcommand)]
        command: PolicyCommand,
    },
    /// Inspect tools without starting services or changing configuration
    Doctor {
        /// Require the selected harness and skip probing unrelated harnesses
        #[arg(long)]
        harness: Option<Harness>,
    },
    /// Read or generate typed configuration
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
    /// Register worktrees and manage task ownership
    Task {
        #[command(subcommand)]
        command: TaskCommand,
    },
    /// Capture, export and process task-bound browser reviews
    Review {
        #[command(subcommand)]
        command: ReviewCommand,
    },
    /// Inspect the upstream Inbox without starting it
    Inbox {
        #[command(subcommand)]
        command: InboxCommand,
    },
}

#[derive(Subcommand)]
enum AgentCommand {
    /// Continue the exact session of a successfully stopped managed task
    Resume {
        #[arg(long)]
        task: String,
        #[arg(long)]
        prompt_file: PathBuf,
        #[arg(long, default_value_t = 300)]
        timeout_seconds: u64,
    },
    Run {
        #[arg(long)]
        task: String,
        #[arg(long)]
        harness: Harness,
        #[arg(long)]
        prompt_file: PathBuf,
        #[arg(long, default_value_t = 300)]
        timeout_seconds: u64,
    },
    Status {
        #[arg(long)]
        task: String,
    },
}

#[derive(Subcommand)]
enum GuardCommand {
    /// Native PreToolUse gate; returns a protocol denial on every check error
    Codex {
        #[arg(long)]
        binding: PathBuf,
    },
    /// Create a private OpenCode profile candidate in a new directory
    PrepareOpencode {
        #[arg(long)]
        task: String,
        #[arg(long)]
        output: PathBuf,
    },
    /// Read the live registry without creating or migrating it
    CheckAssignment {
        #[arg(long)]
        task: String,
        #[arg(long)]
        harness: Harness,
        #[arg(long)]
        session: String,
        #[arg(long)]
        version: i64,
        #[arg(long)]
        run: Option<String>,
    },
}

#[derive(Subcommand)]
enum PolicyCommand {
    Render {
        #[arg(long)]
        harness: Harness,
        #[arg(long)]
        output: PathBuf,
    },
    Verify {
        #[arg(long)]
        harness: Harness,
        #[arg(long)]
        file: PathBuf,
    },
}

#[derive(Subcommand)]
enum ConfigCommand {
    Show,
    /// Create a configuration file; refuse to overwrite an existing file
    Init {
        #[arg(long)]
        output: PathBuf,
    },
}

#[derive(Subcommand)]
enum TaskCommand {
    /// Release a recorded assignment; this does not stop a running agent
    Unassign {
        id: String,
    },
    Create {
        #[arg(long)]
        name: String,
        #[arg(long)]
        base: String,
        #[arg(long, default_value = ".")]
        repo: PathBuf,
    },
    List,
    Show {
        id: String,
    },
    Complete {
        id: String,
    },
    Resume {
        id: String,
    },
    /// Record a session assignment; this does not launch or notify an agent
    Assign {
        id: String,
        #[arg(long)]
        harness: Harness,
        #[arg(long)]
        session: String,
        #[arg(long)]
        replace: bool,
    },
}

#[derive(Subcommand)]
enum ReviewCommand {
    /// Inspect synchronous review artifacts without launching, acknowledging or retrying delivery
    RunStatus { run: String },
    /// Wait for browser feedback on a stored patch, then continue its assigned managed session
    Run {
        revision: String,
        #[arg(long, default_value_t = 3600)]
        wait_seconds: u64,
        #[arg(long, default_value_t = 300)]
        timeout_seconds: u64,
        /// Bind only on local loopback; no remote publication is configured
        #[arg(long)]
        port: Option<u16>,
    },
    /// Inspect saved Inbox records without acknowledging agent delivery
    Feedback { revision: String },
    /// Publish a stored revision without automatic agent delivery
    Preview {
        revision: String,
        #[arg(long)]
        guide: Option<PathBuf>,
    },
    /// Inspect durable publication intent and receipt
    Status { revision: String },
    /// List retained revisions for a task, including completed tasks
    List {
        #[arg(long)]
        task: String,
    },
    /// Capture tracked and non-ignored untracked changes without changing the index
    Capture {
        #[arg(long)]
        task: String,
    },
    /// Export an exact stored patch; refuse to overwrite an existing file
    Export {
        revision: String,
        #[arg(long)]
        output: PathBuf,
    },
}

#[derive(Subcommand)]
enum InboxCommand {
    Status,
    /// Start a managed local Inbox without global connectors or browser publication
    Start,
    /// Fetch the upstream guide schema and authoring instructions
    Brief,
}

fn emit<T: Serialize>(json: bool, data: T) -> Result<()> {
    let value = serde_json::json!({ "schema_version": 1, "data": data });
    if json {
        println!("{}", serde_json::to_string(&value)?);
    } else {
        println!("{}", serde_json::to_string_pretty(&value)?);
    }
    Ok(())
}

fn write_new(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(path).with_context(|| {
        format!(
            "Cannot create {}; existing files are never overwritten",
            path.display()
        )
    })?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

async fn execute(cli: &Cli) -> Result<u8> {
    let config = Config::load(cli.config.as_deref())?;
    match &cli.command {
        Command::Agent { command } => {
            let state = cli
                .state_dir
                .clone()
                .map(Ok)
                .unwrap_or_else(config::default_state_dir)?;
            match command {
                AgentCommand::Run {
                    task,
                    harness,
                    prompt_file,
                    timeout_seconds,
                } => {
                    let prompt = std::fs::read_to_string(prompt_file)
                        .context("Cannot read UTF-8 prompt file")?;
                    emit(
                        cli.json,
                        agent::run(
                            &config,
                            &state,
                            task,
                            *harness,
                            &prompt,
                            std::time::Duration::from_secs(*timeout_seconds),
                        )
                        .await?,
                    )?;
                }
                AgentCommand::Resume {
                    task,
                    prompt_file,
                    timeout_seconds,
                } => {
                    let prompt = std::fs::read_to_string(prompt_file)
                        .context("Cannot read UTF-8 prompt file")?;
                    emit(
                        cli.json,
                        agent::resume(
                            &config,
                            &state,
                            task,
                            &prompt,
                            std::time::Duration::from_secs(*timeout_seconds),
                        )
                        .await?,
                    )?;
                }
                AgentCommand::Status { task } => {
                    emit(cli.json, Store::read_only(&state)?.runs(task)?)?
                }
            }
            return Ok(0);
        }
        Command::Review {
            command:
                ReviewCommand::Run {
                    revision,
                    wait_seconds,
                    timeout_seconds,
                    port,
                },
        } => {
            let state = cli
                .state_dir
                .clone()
                .map(Ok)
                .unwrap_or_else(config::default_state_dir)?;
            emit(
                cli.json,
                agent::review_revision(
                    &config,
                    &state,
                    revision,
                    std::time::Duration::from_secs(*wait_seconds),
                    *port,
                    std::time::Duration::from_secs(*timeout_seconds),
                )
                .await?,
            )?;
            return Ok(0);
        }
        Command::Review {
            command: ReviewCommand::RunStatus { run },
        } => {
            let state = cli
                .state_dir
                .clone()
                .map(Ok)
                .unwrap_or_else(config::default_state_dir)?;
            emit(cli.json, tessera_review::review::status(&state, run)?)?;
            return Ok(0);
        }
        Command::Guard { command } => {
            let state = cli
                .state_dir
                .clone()
                .map(Ok)
                .unwrap_or_else(config::default_state_dir)?;
            match command {
                GuardCommand::Codex { binding } => {
                    use std::io::Read;
                    let mut bytes = Vec::new();
                    std::io::stdin()
                        .take(1024 * 1024 + 1)
                        .read_to_end(&mut bytes)?;
                    let result = async {
                        if bytes.len() > 1024 * 1024 {
                            bail!("Hook input exceeds limit");
                        }
                        let input = serde_json::from_slice(&bytes).context("Invalid hook input")?;
                        codex_guard::check(binding, &input).await
                    }
                    .await;
                    let value = match result {
                        Ok(()) => serde_json::json!({}),
                        Err(error) => {
                            serde_json::json!({"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":format!("Tessera: {error:#}")}})
                        }
                    };
                    if let Some(parent) = binding.parent() {
                        use std::fs::OpenOptions;
                        let mut log = OpenOptions::new()
                            .create(true)
                            .append(true)
                            .open(parent.join("guard-events.jsonl"))?;
                        writeln!(
                            log,
                            "{}",
                            serde_json::json!({"at":tessera_review::timestamp(),"allowed":value.get("hookSpecificOutput").is_none()})
                        )?;
                    }
                    println!("{}", serde_json::to_string(&value)?);
                }
                GuardCommand::PrepareOpencode { task, output } => {
                    let task = Store::read_only(&state)?.get(task)?;
                    emit(
                        cli.json,
                        guard::prepare(&config, &task, &state, &std::env::current_exe()?, output)
                            .await?,
                    )?;
                }
                GuardCommand::CheckAssignment {
                    task,
                    harness,
                    session,
                    version,
                    run,
                } => {
                    guard::check_assignment(&state, task, *harness, session, *version)?;
                    if let Some(run) = run {
                        Store::read_only(&state)?.check_run(run, task, *harness, session)?;
                    }
                    emit(
                        cli.json,
                        serde_json::json!({"allowed":true,"scope":"live_assignment_only"}),
                    )?;
                }
            }
            return Ok(0);
        }
        Command::Policy { command } => {
            match command {
                PolicyCommand::Render { harness, output } => {
                    let artifact = policy::render(&config, *harness)?;
                    write_new(output, artifact.content.as_bytes())?;
                    emit(
                        cli.json,
                        serde_json::json!({"file":output,"artifact":artifact}),
                    )?;
                }
                PolicyCommand::Verify { harness, file } => {
                    emit(cli.json, policy::verify(&config, *harness, file).await?)?
                }
            }
            return Ok(0);
        }
        Command::Doctor { harness } => {
            let report = doctor::inspect_harness(&config, *harness).await;
            let code = u8::from(!report.compatibility_ready);
            emit(cli.json, report)?;
            return Ok(code);
        }
        Command::Config { command } => {
            match command {
                ConfigCommand::Show => emit(cli.json, &config)?,
                ConfigCommand::Init { output } => {
                    write_new(output, toml::to_string_pretty(&config)?.as_bytes())?;
                    emit(cli.json, serde_json::json!({"configuration": output}))?;
                }
            }
            return Ok(0);
        }
        Command::Inbox { command } => {
            let directory = cli
                .state_dir
                .clone()
                .map(Ok)
                .unwrap_or_else(config::default_state_dir)?;
            let inbox_directory = inbox::data_dir(&config, &directory);
            let result = match command {
                InboxCommand::Status => inbox::status(&config, &inbox_directory).await?,
                InboxCommand::Start => inbox::start(&config, &inbox_directory).await?,
                InboxCommand::Brief => {
                    inbox::call(
                        &config,
                        &inbox_directory,
                        "get_guide_brief",
                        serde_json::json!({}),
                    )
                    .await?
                }
            };
            emit(cli.json, result)?;
            return Ok(0);
        }
        _ => {}
    }
    let directory = cli
        .state_dir
        .clone()
        .map(Ok)
        .unwrap_or_else(config::default_state_dir)?;
    let inbox_directory = inbox::data_dir(&config, &directory);
    let mut store = Store::open(&directory)?;
    match &cli.command {
        Command::Task { command } => match command {
            TaskCommand::Unassign { id } => emit(cli.json, store.unassign(id)?)?,
            TaskCommand::Create { name, base, repo } => {
                let worktree = git::inspect(&config.tools.git, repo).await?;
                let base_oid = git::base(&config.tools.git, &worktree.path, base).await?;
                emit(cli.json, store.create(name, &worktree, base, &base_oid)?)?;
            }
            TaskCommand::List => emit(cli.json, store.list()?)?,
            TaskCommand::Show { id } => emit(cli.json, store.get(id)?)?,
            TaskCommand::Complete { id } => emit(cli.json, store.state(id, "completed")?)?,
            TaskCommand::Resume { id } => emit(cli.json, store.state(id, "active")?)?,
            TaskCommand::Assign {
                id,
                harness,
                session,
                replace,
            } => emit(cli.json, store.assign(id, *harness, session, *replace)?)?,
        },
        Command::Review { command } => match command {
            ReviewCommand::RunStatus { .. } => {
                unreachable!("Synchronous review status returned before opening the registry")
            }
            ReviewCommand::Run { .. } => {
                unreachable!("Synchronous review returned before opening the registry")
            }
            ReviewCommand::Feedback { revision } => {
                let publication = store
                    .preview(revision)?
                    .context("Revision has not been published")?;
                let receipt = publication
                    .receipt
                    .context("Publication is pending; retry preview to reconcile it first")?;
                let result = inbox::call(
                    &config,
                    std::path::Path::new(&publication.inbox_dir),
                    "read_thread",
                    serde_json::json!({"thread_id":receipt["thread_id"],"format":"full"}),
                )
                .await?;
                emit(cli.json, result)?;
            }
            ReviewCommand::Status { revision } => emit(cli.json, store.preview(revision)?)?,
            ReviewCommand::Preview { revision, guide } => {
                let guide = guide
                    .as_ref()
                    .map(|path| -> Result<serde_json::Value> {
                        serde_json::from_slice(&std::fs::read(path)?)
                            .context("Guide must be valid JSON")
                    })
                    .transpose()?;
                let absolute_inbox = if inbox_directory.is_absolute() {
                    inbox_directory.clone()
                } else {
                    std::env::current_dir()?.join(&inbox_directory)
                };
                let mut publication = store.prepare_preview(revision, &absolute_inbox, guide)?;
                if publication.state != "confirmed" {
                    // Always inspect the supported schema before submitting; no model call is made.
                    inbox::call(
                        &config,
                        &absolute_inbox,
                        "get_guide_brief",
                        serde_json::json!({}),
                    )
                    .await?;
                    let receipt = inbox::call(
                        &config,
                        &absolute_inbox,
                        "submit_guide",
                        publication.request.clone(),
                    )
                    .await?;
                    publication = store.confirm_preview(revision, &receipt)?;
                }
                let status = inbox::ensure_running(&config, &absolute_inbox).await?;
                let browser_url = inbox::thread_url(
                    &status,
                    publication
                        .receipt
                        .as_ref()
                        .context("Publication has no receipt")?,
                )?;
                emit(
                    cli.json,
                    serde_json::json!({"publication":publication,"browser_url":browser_url}),
                )?;
            }
            ReviewCommand::List { task } => emit(cli.json, store.revisions(task)?)?,
            ReviewCommand::Capture { task } => {
                let task = store.get(task)?;
                if task.state != "active" {
                    bail!("Resume a completed task before capturing a new review");
                }
                let worktree = git::inspect(&config.tools.git, &task.worktree).await?;
                if worktree.path != task.worktree
                    || worktree.common_dir != task.common_dir
                    || worktree.branch != task.branch
                {
                    bail!("Worktree identity or branch differs from the registered task");
                }
                let capture = git::capture(&config.tools.git, &worktree, &task.base_oid).await?;
                emit(cli.json, store.capture(&task, &capture)?)?;
            }
            ReviewCommand::Export { revision, output } => {
                write_new(output, &store.export(revision)?)?;
                emit(
                    cli.json,
                    serde_json::json!({"revision": revision, "patch": output}),
                )?;
            }
        },
        _ => unreachable!("Read-only commands returned before opening the registry"),
    }
    Ok(0)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::process::ExitCode {
    let cli = Cli::parse();
    match execute(&cli).await {
        Ok(code) => std::process::ExitCode::from(code),
        Err(error) => {
            if cli.json {
                eprintln!(
                    "{}",
                    serde_json::json!({"schema_version": 1, "error": {"message": format!("{error:#}")}})
                );
            } else {
                eprintln!("Error: {error:#}");
            }
            std::process::ExitCode::from(2)
        }
    }
}
