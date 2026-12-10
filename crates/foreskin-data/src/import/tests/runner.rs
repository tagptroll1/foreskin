//! `FactorioBenchmarkRunnerTests.cs`, the arguments, and the process handling with a shell
//! standing in for Factorio.

use std::ffi::{OsStr, OsString};
use std::path::Path;

use crate::import::RunResult;
use crate::import::runner::*;

#[test]
fn is_crash_output_detects_sig_segv_and_crash_handler() {
    assert!(is_crash_output("Error CrashHandler.cpp:641: Received SIGSEGV"));
    assert!(is_crash_output("Factorio crashed. Generating symbolized stacktrace"));
    assert!(is_crash_output("CrashDump success"));
}

#[test]
fn is_crash_output_normal_export_output_is_false() {
    assert!(!is_crash_output("<<<END-EXPORT-P1>>>\n<<<END-EXPORT-P2>>>"));
    assert!(!is_crash_output(""));
}

#[test]
fn unexpected_errors_are_crashes_only_with_a_failing_exit_code() {
    let output = "Unexpected error occurred".to_string();
    assert!(RunResult::finished(output.clone(), 1).crashed);
    assert!(!RunResult::finished(output, 0).crashed);
    assert!(is_another_instance_running("x Is another instance already running? y"));
}

fn strings(args: &[OsString]) -> Vec<&str> {
    args.iter().map(|a| a.to_str().unwrap()).collect()
}

#[test]
fn factorio_arguments_match_foreman() {
    let mods = Path::new("/home/u/my mods");
    assert_eq!(
        strings(&create_save_args(mods)),
        ["--mod-directory", "/home/u/my mods", "--create", "temp-save.zip"]
    );
    assert_eq!(
        strings(&export_args(mods)),
        [
            "--mod-directory",
            "/home/u/my mods",
            "--instrument-mod",
            "foremanexport",
            "--benchmark",
            "temp-save.zip",
            "--benchmark-ticks",
            "1",
            "--benchmark-runs",
            "1",
        ]
    );
    assert_eq!(
        strings(&save_read_args(OsStr::new("my save.zip"))),
        [
            "--instrument-mod",
            "foremansavereader",
            "--benchmark",
            "my save.zip",
            "--benchmark-ticks",
            "1",
            "--benchmark-runs",
            "1",
        ]
    );
}

#[test]
fn a_cancelled_token_starts_nothing() {
    let cancel = CancelToken::new();
    cancel.cancel();
    let result = ProcessRunner.run(Path::new("/does/not/exist"), &[], Path::new("."), &cancel);
    assert_eq!(result.unwrap(), RunResult::cancelled());
}

#[test]
fn nixos_runs_generic_linux_factorio_through_steam_run() {
    let steam = Path::new("/home/u/.steam/steam/steamapps/common/Factorio/bin/x64/factorio");
    assert_eq!(Launch::for_exe(steam, true), Launch::SteamRun);
    assert_eq!(Launch::for_exe(steam, false), Launch::Direct);
    // nixpkgs' factorio is patched for NixOS.
    let packaged = Path::new("/nix/store/abc-factorio-2.0/bin/factorio");
    assert_eq!(Launch::for_exe(packaged, true), Launch::Direct);

    let command = Launch::SteamRun.command(steam);
    assert_eq!(command.get_program(), STEAM_RUN);
    assert_eq!(command.get_args().collect::<Vec<_>>(), [steam.as_os_str()]);
    assert_eq!(Launch::Direct.command(steam).get_program(), steam.as_os_str());
}

#[test]
fn a_missing_steam_run_is_named_in_the_error() {
    let missing = || std::io::Error::from(std::io::ErrorKind::NotFound);
    assert!(Launch::SteamRun.explain(missing()).to_string().contains(STEAM_RUN));
    assert!(!Launch::Direct.explain(missing()).to_string().contains(STEAM_RUN));
}

#[cfg(unix)]
mod process {
    use std::time::{Duration, Instant};

    use super::super::TempDir;
    use super::*;

    fn shell(script: &str, dir: &TempDir, cancel: &CancelToken) -> RunResult {
        let args = [OsString::from("-c"), OsString::from(script)];
        let result = ProcessRunner.run(Path::new("/bin/sh"), &args, dir.path(), cancel);
        result.unwrap()
    }

    #[test]
    fn output_and_exit_code_are_collected_in_the_work_directory() {
        let dir = TempDir::new("run");
        let result = shell("echo hello; echo x > made.txt; exit 3", &dir, &CancelToken::new());
        assert_eq!(result, RunResult::finished("hello\n".into(), 3));
        assert!(dir.join("made.txt").is_file());
    }

    #[test]
    fn cancelling_kills_the_process() {
        let dir = TempDir::new("cancel");
        let cancel = CancelToken::new();
        let token = cancel.clone();
        let canceller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            token.cancel();
        });
        let started = Instant::now();
        let result = shell("echo started; exec sleep 60", &dir, &cancel);
        canceller.join().unwrap();
        assert_eq!(result, RunResult::cancelled());
        assert!(started.elapsed() < Duration::from_secs(30));
    }
}
