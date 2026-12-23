//! Reads and writes project folders safely.
//!
//! This crate knows files, not documents: it receives finished JSON text and never parses it.

mod baseline;
mod digest;
mod disk;
mod documents;
mod drive;
mod error;
mod exchange;
#[cfg(test)]
mod faulty_disk;
mod folder;
mod folder_repository;
mod imports;
mod journal;
mod layout;
mod lock;
mod read;
mod repository;
mod save;

pub use error::StoreError;
pub use folder_repository::FolderRepository;
pub use read::MAX_FILE_BYTES;
pub use repository::{ExportScope, ProjectFiles, ProjectRepository, StoredImport};
