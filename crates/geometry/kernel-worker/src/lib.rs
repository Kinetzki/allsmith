//! The geometry process: executes kernel requests with OCCT.
//!
//! It is a library too, so tests can call `Worker` without a process around it.

mod cache;
mod datum;
mod error;
mod export;
mod features;
mod interference;
mod mesh;
mod named;
mod placed;
mod placement;
mod server;
mod sketch;
mod state;
mod stl;
mod topology;
mod view;
mod worker;

pub use server::{requests, serve};
pub use worker::Worker;
