//! Puts parts into the own library, one file each, so that KiCad can use the same folder (A244).

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write as _},
    path::Path,
};

use allsmith_electronics_model::LibraryRef;
use allsmith_kicad_format::{SavedPart, write_footprint, write_symbol};

use crate::{LibraryError, OwnPart};

/// An existing file is replaced only when asked (A148).
pub fn write(folder: &Path, part: OwnPart<'_>, replace: bool) -> Result<LibraryRef, LibraryError> {
    let (library, ending, SavedPart { name: file, text, left_out }, name) = match part {
        OwnPart::Symbol(symbol) => ("Own.kicad_symdir", "kicad_sym", write_symbol(symbol, ""), Some(&symbol.name)),
        OwnPart::Footprint(footprint) => ("Own.pretty", "kicad_mod", write_footprint(footprint, ""), None),
    };
    // KiCad knows a footprint by the name of its file.
    let name = LibraryRef::own(name.unwrap_or(&file));
    if !left_out.is_empty() {
        tracing::warn!(%name, count = left_out.len(), "KiCad has no place for some of what a part has");
    }
    let folder = folder.join(library);
    let path = folder.join(format!("{file}.{ending}"));
    let put = || {
        fs::create_dir_all(&folder)?;
        if replace { put_in_place(&path, text.as_bytes()) } else { put_new(&path, text.as_bytes()) }
    };
    match put() {
        Ok(()) => Ok(name),
        // It can also be a file in the place of the folder that exists already.
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists && path.exists() => {
            Err(LibraryError::Exists { name })
        }
        Err(error) => Err(LibraryError::NotWritten { name, reason: error.to_string() }),
    }
}

fn put_new(path: &Path, text: &[u8]) -> io::Result<()> {
    let file = OpenOptions::new().write(true).create_new(true).open(path)?;
    fill(file, text).inspect_err(|_| forget(path))
}

/// Whoever reads the library meanwhile finds the old file or the new one, never half of it.
fn put_in_place(path: &Path, text: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension("new");
    let written = File::create(&temporary).and_then(|file| fill(file, text));
    written.and_then(|()| fs::rename(&temporary, path)).inspect_err(|_| forget(&temporary))
}

fn fill(mut file: File, text: &[u8]) -> io::Result<()> {
    file.write_all(text)?;
    file.sync_all()
}

fn forget(path: &Path) {
    if let Err(cause) = fs::remove_file(path) {
        tracing::warn!(%cause, "a file of the own library that is not finished could not be removed");
    }
}
