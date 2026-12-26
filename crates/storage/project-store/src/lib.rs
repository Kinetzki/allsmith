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
mod prepared_shapes;
mod read;
mod repository;
mod save;
#[cfg(feature = "testing")]
pub mod testing;

pub use error::StoreError;
pub use exchange::{check_file_name, locate_inside};
pub use folder_repository::FolderRepository;
pub use imports::stored_name;
pub use layout::is_project;
pub use read::MAX_FILE_BYTES;
pub use repository::{ExportScope, FolderFiles, ProjectFiles, ProjectRepository, SourceFolder, StoredImport};
