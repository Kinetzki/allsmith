//! 3D shapes in the form that loads fastest. They can be made again at any time, so they are no part of the project:
//! nothing outside of `.allsmith` says that they are there.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use crate::{
    StoreError, digest,
    disk::{Disk, RealDisk},
    exchange::{Existing, write_whole},
    folder::ProjectFolder,
    layout::{SCRATCH_FOLDER, SHAPES_FOLDER, is_shape_name, shape_name},
    read::{check_size, read_limited},
};

/// What all of them may take up together.
const MAX_TOTAL_BYTES: u64 = 500 * 1024 * 1024;

struct Stored {
    written: SystemTime,
    length: u64,
    path: PathBuf,
}

/// `None` when there is none under this name. A name can be any text.
pub fn read(folder: &ProjectFolder, name: &str) -> Result<Option<Vec<u8>>, StoreError> {
    let label = label(name);
    if !folder.has_folder(SHAPES_FOLDER)? || !folder.has_file(&label)? {
        return Ok(None);
    }
    read_limited(&folder.path(&label), &label).map(Some)
}

/// Makes room for it first, by removing those that were written longest ago.
pub fn keep(folder: &ProjectFolder, name: &str, form: &[u8]) -> Result<(), StoreError> {
    check_size(form.len() as u64, "a prepared 3D shape")?;
    let label = label(name);
    let shapes = folder.ensure_folder(SHAPES_FOLDER)?;
    let scratch = folder.ensure_folder(SCRATCH_FOLDER)?;
    folder.has_file(&label)?;
    let path = folder.path(&label);
    let others = stored(&shapes).map_err(|source| folder.io_error(&shapes, source))?;
    let others = others.into_iter().filter(|other| other.path != path).collect();
    for old in in_the_way(others, form.len() as u64) {
        RealDisk.remove_file(&old.path).map_err(|source| folder.io_error(&old.path, source))?;
    }
    write_whole(&path, &scratch, form, Existing::Replace).map_err(|source| folder.io_error(&path, source))
}

fn label(name: &str) -> String {
    format!("{SHAPES_FOLDER}/{}", shape_name(&digest::of_bytes(name.as_bytes())))
}

fn stored(shapes: &Path) -> io::Result<Vec<Stored>> {
    let mut stored = Vec::new();
    for entry in fs::read_dir(shapes)? {
        let entry = entry?;
        let metadata = entry.metadata()?;
        if metadata.is_file() && entry.file_name().to_str().is_some_and(is_shape_name) {
            stored.push(Stored { written: metadata.modified()?, length: metadata.len(), path: entry.path() });
        }
    }
    Ok(stored)
}

/// The oldest of them, as many as have to go for another one of this length.
fn in_the_way(mut stored: Vec<Stored>, length: u64) -> Vec<Stored> {
    stored.sort_by(|a, b| (a.written, &a.path).cmp(&(b.written, &b.path)));
    let mut room = MAX_TOTAL_BYTES.saturating_sub(length);
    while let Some(newest) = stored.pop_if(|newest| newest.length <= room) {
        room -= newest.length;
    }
    stored
}
