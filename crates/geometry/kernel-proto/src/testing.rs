//! Plays the geometry worker for tests that need answers like its own, but neither OCCT nor a process.

mod fake_block;
mod fake_kernel;
mod fake_measure;
mod fake_outline;
mod fake_part;
mod fake_sketch;

pub use fake_kernel::{FakeKernel, HeldCall};
