//! Carries agent tool calls to the running app over a local named pipe.
//!
//! The pipe name is derived from the project folder, so finding the pipe means that the app has
//! that project open and agent access is switched on.

mod client;
mod connection;
mod error;
mod frame;
mod pipe;
mod pipe_name;
mod protocol;
mod server;

pub use client::AttachClient;
pub use error::AttachError;
pub use server::AttachServer;
