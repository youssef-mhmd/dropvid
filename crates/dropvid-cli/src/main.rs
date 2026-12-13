//! `dropvid-cli` — drive the engine without the UI.
//!
//! `download <url>` arrives in M2 (see `docs/MILESTONES.md`).

use std::io::Write;
use std::sync::Arc;

use anyhow::Result;
use clap::{Parser, Subcommand};
use dropvid_engine::logging::{self, LogOptions};
use dropvid_engine::tools::ToolId;
use dropvid_engine::updater::{ToolOutcome, UpdateEvent, UpdateReport, Updater};
use dropvid_engine::{Paths, Platform};

#[derive(Debug, Parser)]
#[command(name = "dropvid-cli", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print the engine version.
    Version,
    /// Print where DropVid keeps its binaries, logs and settings.
    Paths,
    /// Manage the yt-dlp and FFmpeg binaries.
    Engine {
        #[command(subcommand)]
        command: EngineCommand,
    },
}

#[derive(Debug, Subcommand)]
enum EngineCommand {
    /// Show installed tool versions (no network).
    Status {
        /// Print the raw manifest as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Check GitHub for new releases and install them.
    Update {
        /// Print the report as JSON.
        #[arg(long)]
        json: bool,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let paths = Paths::from_os()?;
    paths.ensure_exist()?;
    let _log_guard = logging::init(&paths.log_dir(), LogOptions { stderr: false })?;
    tracing::debug!(?cli, "starting");

    match cli.command {
        Command::Version => println!("dropvid-engine {}", dropvid_engine::VERSION),
        Command::Paths => {
            println!("data:   {}", paths.data_dir().display());
            println!("bin:    {}", paths.bin_dir().display());
            println!("logs:   {}", paths.log_dir().display());
            println!("config: {}", paths.config_dir().display());
        }
        Command::Engine { command } => engine(paths, command).await?,
    }
    Ok(())
}

async fn engine(paths: Paths, command: EngineCommand) -> Result<()> {
    match command {
        EngineCommand::Status { json } => {
            let updater = Updater::new(paths)?;
            let manifest = updater.store().manifest();
            if json {
                println!("{}", serde_json::to_string_pretty(&manifest)?);
                return Ok(());
            }
            println!("platform: {}", Platform::current()?);
            for tool in ToolId::ALL {
                match manifest.tools.get(&tool) {
                    Some(t) => println!(
                        "{tool:<7} {}  (release {} from {}, dir {})",
                        t.version, t.release_tag, t.repo, t.dir
                    ),
                    None => println!("{tool:<7} not installed"),
                }
            }
        }
        EngineCommand::Update { json } => {
            let updater = Updater::new(paths)?.on_event(Arc::new(print_event));
            let report = updater.check_now().await?;
            eprintln!();
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                print_report(&report);
            }
        }
    }
    Ok(())
}

fn print_event(event: UpdateEvent) {
    let mut err = std::io::stderr();
    let _ = match event {
        UpdateEvent::Checking { tool } => write!(err, "\n{tool}: checking…"),
        UpdateEvent::Downloading {
            asset,
            downloaded,
            total,
            ..
        } => {
            let mb = |b: u64| b as f64 / 1_048_576.0;
            match total {
                Some(t) if t > 0 => write!(
                    err,
                    "\r  downloading {asset}: {:.1}/{:.1} MB ({:.0}%)   ",
                    mb(downloaded),
                    mb(t),
                    downloaded as f64 * 100.0 / t as f64
                ),
                _ => write!(err, "\r  downloading {asset}: {:.1} MB   ", mb(downloaded)),
            }
        }
        UpdateEvent::Installing { .. } => write!(err, "\n  verifying and installing…"),
        UpdateEvent::Finished { .. } => Ok(()),
    };
    let _ = err.flush();
}

fn print_report(report: &UpdateReport) {
    for r in &report.tools {
        let tool = r.tool;
        match &r.outcome {
            ToolOutcome::UpToDate { version } => println!("{tool:<7} {version}  up to date"),
            ToolOutcome::Updated { from, to } => println!(
                "{tool:<7} {to}  updated from {}",
                from.as_deref().unwrap_or("nothing")
            ),
            ToolOutcome::CheckFailed { version, reason } => {
                println!("{tool:<7} {version}  check failed, using installed version: {reason}")
            }
            ToolOutcome::UpdateFailed { version, reason } => {
                println!("{tool:<7} {version}  update failed, using installed version: {reason}")
            }
        }
    }
}
