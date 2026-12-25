//! Imported STEP files, stored under a name made from their content.

use std::io;

use crate::{
    StoreError, StoredImport, digest,
    disk::{Disk, RealDisk},
    exchange::{Existing, write_whole},
    folder::ProjectFolder,
    layout::{IMPORTS_FOLDER, SCRATCH_FOLDER, import_name, is_import_name},
    read::{check_size, read_limited},
};

/// The name that a file with this content has among the imports of any project.
pub fn stored_name(bytes: &[u8]) -> String {
    import_name(&digest::of_bytes(bytes))
}

pub fn store(folder: &ProjectFolder, bytes: &[u8]) -> Result<StoredImport, StoreError> {
    check_size(bytes.len() as u64, "the imported file")?;
    let content = digest::of_bytes(bytes);
    let name = import_name(&content);
    let label = label(&name);
    let path = folder.ensure_folder(IMPORTS_FOLDER)?.join(&name);
    let io_error = |source| folder.io_error(&path, source);
    let exists = folder.has_file(&label)?;
    if exists && digest::of_file(&path).map_err(io_error)? == content {
        return Ok(StoredImport { name, is_new: false });
    }
    let scratch = folder.ensure_folder(SCRATCH_FOLDER)?;
    write_whole(&path, &scratch, bytes, Existing::Replace).map_err(io_error)?;
    Ok(StoredImport { name, is_new: !exists })
}

pub fn read(folder: &ProjectFolder, name: &str) -> Result<Vec<u8>, StoreError> {
    let label = checked_label(folder, name)?;
    let bytes = read_limited(&folder.path(&label), &label)?;
    if stored_name(&bytes) != name {
        return Err(StoreError::Corrupt { path: label, reason: "its content does not match its name".to_owned() });
    }
    Ok(bytes)
}

pub fn remove(folder: &ProjectFolder, name: &str) -> Result<(), StoreError> {
    let path = folder.path(&checked_label(folder, name)?);
    RealDisk.remove_file(&path).map_err(|source| folder.io_error(&path, source))
}

fn checked_label(folder: &ProjectFolder, name: &str) -> Result<String, StoreError> {
    if !is_import_name(name) {
        let source = io::Error::new(io::ErrorKind::InvalidFilename, "not the name of a stored import");
        return Err(StoreError::Io { path: name.to_owned(), source });
    }
    let label = label(name);
    folder.has_folder(IMPORTS_FOLDER)?;
    folder.has_file(&label)?;
    Ok(label)
}

fn label(name: &str) -> String {
    format!("{IMPORTS_FOLDER}/{name}")
}
