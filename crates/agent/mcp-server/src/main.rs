//! `cad-mcp`: offers one allsmith project to an AI agent over MCP on stdin and stdout.

mod command_line;
mod headless;
mod input;
mod logging;
mod project;
mod replies;
mod server;

use std::process::ExitCode;

fn main() -> ExitCode {
    match command_line::parse(std::env::args_os().skip(1)) {
        Ok(folder) => {
            logging::start();
            server::run(folder)
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}
