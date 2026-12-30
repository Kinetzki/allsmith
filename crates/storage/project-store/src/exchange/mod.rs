//! Files that go in and out of the project: exports, and files the user or an agent wants to import.

mod file_name;
mod foreign_folder;
mod locate;
mod requested_path;
mod write;
mod write_folder;

pub use file_name::check as check_file_name;
pub use foreign_folder::ForeignFolder;
pub use locate::{export_path, export_target, import_source, locate_inside};
pub use write::{Existing, write_whole};
pub use write_folder::{FolderError, is_replaced, write_folder};
