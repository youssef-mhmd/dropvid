//! Spawning yt-dlp and killing it together with the FFmpeg processes it starts
//! (PRD DL-6, NF-3).
//!
//! - Unix: yt-dlp runs in its own process group; cancel sends SIGKILL to the group.
//! - Windows: `taskkill /T /F` kills the process tree.

use std::ffi::OsString;
use std::path::Path;
use std::process::Stdio;

/// A configured, not yet spawned yt-dlp command.
pub(crate) fn command(exe: &Path, args: &[OsString]) -> tokio::process::Command {
    let mut cmd = tokio::process::Command::new(exe);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // Consistent UTF-8 output (titles, paths) on every OS.
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Kills `pid` and everything it started. Best effort; safe to call on an exited
/// process only while its pid can't have been reused (i.e. before it was reaped).
pub(crate) fn kill_tree(pid: u32) {
    #[cfg(unix)]
    {
        use nix::sys::signal::{Signal, killpg};
        use nix::unistd::Pid;
        if let Ok(pid) = i32::try_from(pid) {
            // The group id equals yt-dlp's pid because of `process_group(0)`.
            let _ = killpg(Pid::from_raw(pid), Signal::SIGKILL);
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .status();
    }
}

/// Kills the process tree on drop unless disarmed — covers early returns, panics
/// and the job task being aborted.
pub(crate) struct KillOnDrop {
    pid: Option<u32>,
}

impl KillOnDrop {
    pub fn new(pid: Option<u32>) -> Self {
        Self { pid }
    }

    /// Call once the process has been waited on.
    pub fn disarm(&mut self) {
        self.pid = None;
    }
}

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        if let Some(pid) = self.pid.take() {
            kill_tree(pid);
        }
    }
}
