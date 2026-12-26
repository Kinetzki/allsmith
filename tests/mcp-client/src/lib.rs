//! Small MCP clients for tests: one talks to the built server over its stdin and stdout, one to the port of the app.

mod port;
mod replies;
mod stdio;

pub use port::PortClient;
pub use replies::hello;
pub use stdio::Client;
