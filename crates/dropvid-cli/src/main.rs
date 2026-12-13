//! `dropvid-cli` — drive the engine without the UI.
//!
use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use clap::{Parser, Subcommand};
use dropvid_engine::collections::DEFAULT_PAGE;
use dropvid_engine::jobs::{AudioFormat, Container, DownloadOptions, JobEvent, Quality, Stage};
use dropvid_engine::logging::{self, LogOptions};
use dropvid_engine::providers::{ChannelTab, Validation};
use dropvid_engine::tools::ToolId;
use dropvid_engine::updater::{ToolOutcome, UpdateEvent, UpdateReport, Updater};
use dropvid_engine::{Engine, Paths, Platform};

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
    /// Say whether DropVid can download a link (no network).
    Check {
        /// A link, or text containing one.
        text: String,
    },
    /// Download a video.
    Download {
        /// A link, or text containing one.
        text: String,
        /// best, 2160p, 1440p, 1080p, 720p, 480p, 360p or audio.
        #[arg(short, long, default_value = "best")]
        quality: Quality,
        /// Audio-only format: m4a or mp3.
        #[arg(long, default_value = "m4a")]
        audio_format: AudioFormat,
        /// Always use MKV instead of preferring MP4.
        #[arg(long)]
        mkv: bool,
        /// Output folder (default: your Downloads folder).
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// List the videos of a playlist or channel, a page at a time.
    List {
        /// A playlist or channel link, or text containing one.
        text: String,
        /// Channel tab: videos, shorts or streams.
        #[arg(long)]
        tab: Option<Tab>,
        /// 1-based position of the first video.
        #[arg(long, default_value_t = 1)]
        start: usize,
        /// How many videos.
        #[arg(short = 'n', long, default_value_t = DEFAULT_PAGE)]
        count: usize,
        /// Print the page as JSON.
        #[arg(long)]
        json: bool,
    },
    /// Manage the yt-dlp and FFmpeg binaries.
    Engine {
        #[command(subcommand)]
        command: EngineCommand,
    },
}

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum Tab {
    Videos,
    Shorts,
    Streams,
}

impl From<Tab> for ChannelTab {
    fn from(t: Tab) -> Self {
        match t {
            Tab::Videos => ChannelTab::Videos,
            Tab::Shorts => ChannelTab::Shorts,
            Tab::Streams => ChannelTab::Streams,
        }
    }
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
        Command::Check { text } => {
            let validation = Engine::new(paths)?.validate(&text);
            println!("{}", validation.message());
            match validation {
                Validation::Supported(url) => println!("{}", url.url()),
                Validation::Collection(c) => println!("{}", c.url()),
                _ => std::process::exit(2),
            }
        }
        Command::Download {
            text,
            quality,
            audio_format,
            mkv,
            out,
        } => {
            let out = match out.or_else(dropvid_engine::paths::default_download_dir) {
                Some(out) => out,
                None => anyhow::bail!("no Downloads folder found; pass --out"),
            };
            let options = DownloadOptions {
                quality,
                audio_format,
                container: if mkv { Container::Mkv } else { Container::Mp4 },
                output_dir: out,
            };
            let ok = download(Engine::new(paths)?, &text, options).await?;
            if !ok {
                std::process::exit(1);
            }
        }
        Command::List {
            text,
            tab,
            start,
            count,
            json,
        } => {
            let engine = Engine::new(paths)?;
            let collection = match engine.validate(&text) {
                Validation::Collection(c) => c,
                other => anyhow::bail!("{} (not a playlist or channel)", other.message()),
            };
            let listed = match engine
                .list(&collection, tab.map(Into::into), start, count)
                .await
            {
                Ok(listed) => listed,
                Err(failure) => {
                    eprintln!("error: {}", failure.message);
                    if let Some(details) = failure.details {
                        eprintln!("\n{details}");
                    }
                    std::process::exit(1);
                }
            };
            let page = listed.page;
            if json {
                println!("{}", serde_json::to_string_pretty(&page)?);
            } else {
                println!(
                    "{} {}{}",
                    page.info.kind,
                    page.info.title.as_deref().unwrap_or("(untitled)"),
                    page.info
                        .count
                        .map(|n| format!(" ({n} videos)"))
                        .unwrap_or_default()
                );
                for (i, e) in page.entries.iter().enumerate() {
                    println!(
                        "{:>4}. {}  {}",
                        page.start + i,
                        e.url,
                        e.title.as_deref().unwrap_or("(untitled)")
                    );
                }
                if page.hidden > 0 {
                    println!("({} unavailable hidden)", page.hidden);
                }
                if page.has_more {
                    println!("… more from --start {}", page.start + count);
                }
            }
        }
        Command::Engine { command } => engine(paths, command).await?,
    }
    Ok(())
}

async fn download(engine: Engine, text: &str, options: DownloadOptions) -> Result<bool> {
    let url = match engine.validate(text) {
        Validation::Supported(url) => url,
        other => {
            eprintln!("{}", other.message());
            return Ok(false);
        }
    };
    let job = engine.download(url, options);
    let cancel = job.cancel_token();
    tokio::spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            eprintln!("\ncancelling…");
            cancel.cancel();
        }
    });

    let last = job.wait(print_job_event).await;
    eprintln!();
    Ok(match last {
        JobEvent::Done { path } => {
            println!("{}", path.display());
            true
        }
        JobEvent::Failed { failure } => {
            eprintln!("error: {}", failure.message);
            if let Some(details) = failure.details {
                eprintln!("\n{details}");
            }
            false
        }
        _ => {
            eprintln!("cancelled");
            false
        }
    })
}

fn print_job_event(event: &JobEvent) {
    let mut err = std::io::stderr();
    let _ = match event {
        JobEvent::Stage { stage } => write!(err, "\n{}", stage_label(*stage)),
        JobEvent::Engine { report } => {
            for r in report.tools.iter().filter(|r| r.outcome.is_degraded()) {
                let _ = write!(
                    err,
                    "\nnote: {} update check failed, using {}",
                    r.tool,
                    r.outcome.version()
                );
            }
            Ok(())
        }
        JobEvent::Info { info } => write!(
            err,
            "\n{}{}",
            info.title.as_deref().unwrap_or("(untitled)"),
            info.duration
                .map(|d| format!(" [{}:{:02}]", d as u64 / 60, d as u64 % 60))
                .unwrap_or_default()
        ),
        JobEvent::Progress { progress: p } => {
            let mb = |b: u64| b as f64 / 1_048_576.0;
            let mut line = format!("\r  {}", stage_label(p.stage));
            if let Some(pct) = p.percent {
                line.push_str(&format!(" {pct:5.1}%"));
            }
            if let Some(total) = p.total_bytes {
                line.push_str(&format!(" of {:.1} MB", mb(total)));
            }
            if let Some(speed) = p.speed {
                line.push_str(&format!(" at {:.1} MB/s", speed / 1_048_576.0));
            }
            if let Some(eta) = p.eta {
                line.push_str(&format!(", {eta}s left"));
            }
            write!(err, "{line}    ")
        }
        _ => Ok(()),
    };
    let _ = err.flush();
}

fn stage_label(stage: Stage) -> &'static str {
    match stage {
        Stage::Queued => "waiting for a free slot…",
        Stage::CheckingUpdates => "checking engine updates…",
        Stage::FetchingInfo => "fetching video info…",
        Stage::DownloadingVideo => "downloading video",
        Stage::DownloadingAudio => "downloading audio",
        Stage::Downloading => "downloading",
        Stage::Merging => "merging…",
        Stage::Converting => "converting…",
        Stage::Processing => "processing…",
    }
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
