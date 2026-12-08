use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tessera_review::{Harness, Tools};

#[derive(Parser)]
#[command(
    version,
    about = "Check a native Plannotator setup without managing it"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Probe versions only; do not start services or change configuration
    Doctor {
        /// Probe only this harness; omit to inspect Git and Plannotator alone
        #[arg(long)]
        harness: Option<Harness>,
        #[arg(long, env = "TESSERA_GIT", default_value = "git")]
        git: PathBuf,
        #[arg(long, env = "TESSERA_PLANNOTATOR", default_value = "plannotator")]
        plannotator: PathBuf,
        #[arg(long, env = "TESSERA_CODEX", default_value = "codex")]
        codex: PathBuf,
        #[arg(long, env = "TESSERA_OPENCODE", default_value = "opencode")]
        opencode: PathBuf,
        #[arg(long)]
        json: bool,
    },
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<std::process::ExitCode, serde_json::Error> {
    let Command::Doctor {
        harness,
        git,
        plannotator,
        codex,
        opencode,
        json,
    } = Cli::parse().command;
    let report = tessera_review::doctor(
        &Tools {
            git,
            plannotator,
            codex,
            opencode,
        },
        harness,
    )
    .await;
    let code = u8::from(!report.versions_match);
    let output = serde_json::json!({"schema_version":1,"data":report});
    println!(
        "{}",
        if json {
            serde_json::to_string(&output)?
        } else {
            serde_json::to_string_pretty(&output)?
        }
    );
    Ok(std::process::ExitCode::from(code))
}
