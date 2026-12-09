use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tessera_review::{Harness, Tools};

#[derive(Parser)]
#[command(
    version,
    about = "Integrate native Plannotator feedback and inspect tool compatibility"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    #[command(hide = true, disable_help_flag = true)]
    NativeFeedback {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<std::ffi::OsString>,
    },
    #[command(hide = true)]
    Turn {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<std::ffi::OsString>,
    },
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
    let command = Cli::parse().command;
    if let Command::Turn { args } = command {
        return Ok(match tessera_review::turn::entry(&args).await {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Tessera: {error:#}");
                std::process::ExitCode::FAILURE
            }
        });
    }
    if let Command::NativeFeedback { args } = command {
        if args.get(1).and_then(|arg| arg.to_str()) == Some("turn") {
            let result = tessera_review::turn::entry(&args[2..]).await;
            return Ok(match result {
                Ok(()) => std::process::ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("Tessera: {error:#}");
                    std::process::ExitCode::FAILURE
                }
            });
        }
        if args.get(1).and_then(|arg| arg.to_str()) == Some("notes") {
            let Some(native) = args.first() else {
                eprintln!("Tessera: native command missing");
                return Ok(std::process::ExitCode::FAILURE);
            };
            let result = tessera_review::notes::entry(native, &args[2..]).await;
            return Ok(match result {
                Ok(()) => std::process::ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("Tessera: {error:#}");
                    std::process::ExitCode::FAILURE
                }
            });
        }
        return Ok(tessera_review::feedback::entry(args).await);
    }
    let Command::Doctor {
        harness,
        git,
        plannotator,
        codex,
        opencode,
        json,
    } = command
    else {
        unreachable!()
    };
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
