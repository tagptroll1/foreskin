//! `foreskin-mcp`: the MCP server on stdin and stdout. stdout carries only protocol messages;
//! the log goes to `foreskin-mcp.log` beside the app's log, so the app's log is left alone.

use std::io::{self, BufRead, Write};

use foreskin_app::paths::{AppPaths, UserPaths};
use foreskin_app::settings::store::SettingsStore;
use foreskin_mcp::Server;
use foreskin_mcp::protocol::handle_line;

fn main() -> anyhow::Result<()> {
    let user = UserPaths::system()?;
    let log = user.log.with_file_name("foreskin-mcp.log");
    // The server still works without a log file.
    if let Err(error) = foreskin_app::logging::init(&log) {
        eprintln!("cannot write {}: {error}", log.display());
    }
    let paths = AppPaths::resolve(user)?;
    // Read only: the server never writes the app's settings.
    let settings = SettingsStore::load(paths.user.settings.clone()).get().clone();
    let mut server = Server::new(paths.presets(), settings);

    let mut stdout = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        if let Some(reply) = handle_line(&mut server, &line?) {
            writeln!(stdout, "{reply}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}
