//! `cad-mcp`: offers one allsmith project to an AI agent over MCP on stdin and stdout.

mod command_line;
mod headless;
mod host;
mod input;
mod logging;
mod project;
mod server;

use std::process::ExitCode;

fn main() -> ExitCode {
    match command_line::parse(std::env::args_os().skip(1)) {
        Ok(folder) => {
            let log = logging::start();
            server::run(folder, log)
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}
