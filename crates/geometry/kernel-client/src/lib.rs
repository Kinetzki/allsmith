//! Supervises the geometry worker process.

mod client;
mod connection;
#[cfg(windows)]
mod error_windows;
mod process;
mod supervisor;
#[cfg(test)]
mod tests;

pub use client::KernelClient;
