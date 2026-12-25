//! What stands in for everything around a session, so that a test needs neither OCCT nor a disk. Each of them lives
//! beside the interface that it stands in for.

pub use allsmith_doc_model::testing as samples;
pub use allsmith_kernel_proto::testing::{FakeKernel, HeldCall};
pub use allsmith_part_library::testing::MemoryLibrary;
pub use allsmith_project_store::testing::MemoryRepository;
