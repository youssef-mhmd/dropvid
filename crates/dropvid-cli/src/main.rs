//! `dropvid-cli` — drive the engine without the UI.
//!
//! M0 only reports versions and paths. `engine status|update` arrive in M1 and
//! `download <url>` in M2 (see `docs/MILESTONES.md`).

use anyhow::Result;
use clap::{Parser, Subcommand};
use dropvid_engine::Paths;
use dropvid_engine::logging::{self, LogOptions};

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
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let paths = Paths::from_os()?;
    let _log_guard = logging::init(&paths.log_dir(), LogOptions { stderr: true })?;
    tracing::debug!(?cli, "starting");

    match cli.command {
        Command::Version => println!("dropvid-engine {}", dropvid_engine::VERSION),
        Command::Paths => {
            println!("data:   {}", paths.data_dir().display());
            println!("bin:    {}", paths.bin_dir().display());
            println!("logs:   {}", paths.log_dir().display());
            println!("config: {}", paths.config_dir().display());
        }
    }
    Ok(())
}
