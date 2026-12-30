//! The geometry process: executes kernel requests with OCCT.
//!
//! It is a library too, so tests can call `Worker` without a process around it.

mod cache;
mod component;
mod datum;
mod error;
mod export;
mod features;
mod interference;
mod look;
mod measure;
mod mesh;
mod named;
mod outline;
mod placed;
mod placement;
mod prepared;
mod server;
mod sketch;
mod state;
mod stl;
mod topology;
mod view;
mod worker;

pub use server::{requests, serve};
pub use worker::Worker;
