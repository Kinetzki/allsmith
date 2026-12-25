//! Stand-ins for the geometry worker and the project folder, for tests that need a session but
//! neither OCCT nor a disk.

mod fake_block;
mod fake_kernel;
mod fake_part;
mod fake_sketch;
mod memory_repository;
pub mod samples;

pub use allsmith_part_library::testing::MemoryLibrary;
pub use fake_kernel::{FakeKernel, HeldCall};
pub use memory_repository::MemoryRepository;
