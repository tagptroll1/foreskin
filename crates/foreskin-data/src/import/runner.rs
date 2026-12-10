//! Running Factorio and collecting what it prints (`FactorioBenchmarkRunner.cs`).

use std::ffi::{OsStr, OsString};
use std::io::{self, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

pub const ANOTHER_INSTANCE_MESSAGE: &str = "Is another instance already running?";

/// Name of the save the export creates in the work directory.
pub const TEMP_SAVE: &str = "temp-save.zip";

const POLL: Duration = Duration::from_millis(100);

/// Shared flag that asks a running import to stop.
#[derive(Debug, Clone, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunResult {
    /// Standard output; empty when cancelled.
    pub output: String,
    /// -1 when cancelled or ended by a signal.
    pub exit_code: i32,
    pub crashed: bool,
    pub cancelled: bool,
}

impl RunResult {
    pub fn cancelled() -> Self {
        Self {
            output: String::new(),
            exit_code: -1,
            crashed: false,
            cancelled: true,
        }
    }

    /// A run that ended by itself.
    pub fn finished(output: String, exit_code: i32) -> Self {
        let crashed = is_crash_output(&output) || (exit_code != 0 && output.contains("Unexpected error occurred"));
        Self {
            output,
            exit_code,
            crashed,
            cancelled: false,
        }
    }
}

pub fn is_another_instance_running(output: &str) -> bool {
    output.contains(ANOTHER_INSTANCE_MESSAGE)
}

/// True when the output indicates a native crash (SIGSEGV, crash handler, etc.).
pub fn is_crash_output(output: &str) -> bool {
    [
        "Received SIGSEGV",
        "Factorio crashed",
        "Generating symbolized stacktrace",
        "Error CrashHandler.cpp",
        "CrashDump success",
    ]
    .iter()
    .any(|sign| output.contains(sign))
}

/// Runs the Factorio executable. Tests replace it.
pub trait FactorioRunner {
    /// Runs to the end, or kills the process once `cancel` is set. Relative paths in `args`
    /// are resolved from `work_dir`.
    fn run(&self, exe: &Path, args: &[OsString], work_dir: &Path, cancel: &CancelToken) -> io::Result<RunResult>;
}

/// Runs a real process.
#[derive(Debug, Clone, Copy, Default)]
pub struct ProcessRunner;

impl FactorioRunner for ProcessRunner {
    fn run(&self, exe: &Path, args: &[OsString], work_dir: &Path, cancel: &CancelToken) -> io::Result<RunResult> {
        if cancel.is_cancelled() {
            return Ok(RunResult::cancelled());
        }
        let launch = Launch::for_exe(exe, is_nixos());
        let mut command = launch.command(exe);
        command
            .args(args)
            .current_dir(work_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped());
        hide_window(&mut command);
        let mut child = command.spawn().map_err(|error| launch.explain(error))?;

        let mut stdout = child.stdout.take();
        // Drained on its own thread so that a full pipe cannot stall Factorio.
        let reader = thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(stdout) = &mut stdout {
                stdout.read_to_end(&mut bytes)?;
            }
            io::Result::Ok(bytes)
        });

        let status = loop {
            if cancel.is_cancelled() {
                // Fails only if the process already ended.
                if let Err(error) = child.kill() {
                    log::warn!("could not kill Factorio: {error}");
                }
                child.wait()?;
                // The reader is not joined: a helper process may still hold the pipe.
                return Ok(RunResult::cancelled());
            }
            if let Some(status) = child.try_wait()?
                && reader.is_finished()
            {
                break status;
            }
            thread::sleep(POLL);
        };
        let bytes = reader
            .join()
            .map_err(|_| io::Error::other("reading Factorio's output failed"))??;
        let output = String::from_utf8_lossy(&bytes).into_owned();
        Ok(RunResult::finished(output, status.code().unwrap_or(-1)))
    }
}

/// Runs generic-Linux programs on NixOS (from the `programs.steam` FHS env).
pub const STEAM_RUN: &str = "steam-run";

/// How Factorio is started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Launch {
    Direct,
    /// NixOS has no `/bin/bash` (Steam's `bin/x64/factorio` is a bash script) and no generic
    /// dynamic loader (the real binary), so both only run inside steam-run's FHS env.
    SteamRun,
}

impl Launch {
    /// Store paths are built for NixOS (e.g. nixpkgs' `factorio`) and run as they are.
    pub fn for_exe(exe: &Path, nixos: bool) -> Self {
        let resolved = exe.canonicalize().unwrap_or_else(|_| exe.to_path_buf());
        if nixos && !resolved.starts_with("/nix/store") {
            Self::SteamRun
        } else {
            Self::Direct
        }
    }

    pub fn command(self, exe: &Path) -> Command {
        match self {
            Self::Direct => Command::new(exe),
            Self::SteamRun => {
                let mut command = Command::new(STEAM_RUN);
                command.arg(exe);
                command
            }
        }
    }

    /// A missing steam-run would otherwise read as a missing Factorio.
    pub fn explain(self, error: io::Error) -> io::Error {
        match (self, error.kind()) {
            (Self::SteamRun, io::ErrorKind::NotFound) => io::Error::new(
                io::ErrorKind::NotFound,
                format!(
                    "NixOS runs Factorio through {STEAM_RUN}, which is not on PATH \
                     (enable programs.steam or install steam-run)"
                ),
            ),
            _ => error,
        }
    }
}

fn is_nixos() -> bool {
    cfg!(target_os = "linux") && Path::new("/etc/NIXOS").exists()
}

/// Keeps Windows from opening a console window for the child.
pub(super) fn hide_window(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

fn arguments<const N: usize>(values: [&str; N]) -> impl Iterator<Item = OsString> {
    values.into_iter().map(OsString::from)
}

fn mod_directory(mods: &Path) -> Vec<OsString> {
    vec!["--mod-directory".into(), mods.as_os_str().to_owned()]
}

/// First export step: create a new save with the user's mods.
pub fn create_save_args(mods: &Path) -> Vec<OsString> {
    let mut args = mod_directory(mods);
    args.extend(arguments(["--create", TEMP_SAVE]));
    args
}

/// Loading a save (a file name in `saves/`) for one tick with a mod instrumenting the game.
pub fn instrument_args(instrument_mod: &str, save: &OsStr) -> Vec<OsString> {
    let mut args: Vec<OsString> = arguments(["--instrument-mod", instrument_mod, "--benchmark"]).collect();
    args.push(save.to_owned());
    args.extend(arguments(["--benchmark-ticks", "1", "--benchmark-runs", "1"]));
    args
}

/// Second export step: load that save with the export mod instrumenting the game.
pub fn export_args(mods: &Path) -> Vec<OsString> {
    let mut args = mod_directory(mods);
    args.extend(instrument_args("foremanexport", TEMP_SAVE.as_ref()));
    args
}

/// Reading a save of the user, by file name.
pub fn save_read_args(save_file_name: &OsStr) -> Vec<OsString> {
    instrument_args("foremansavereader", save_file_name)
}
