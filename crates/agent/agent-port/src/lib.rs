//! Lets programs that know the key talk MCP over a port of this computer.
//!
//! It answers on 127.0.0.1 only. Who may come in is decided from the head of a request, so the server behind the port
//! never hears of anyone else.

mod access;
mod door;
mod error;
mod key;
mod port;

pub use error::PortError;
pub use key::Key;
pub use port::{AgentPort, Limits};
