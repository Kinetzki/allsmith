//! Puts parts into the own library, one file each, so that KiCad can use the same folder (A244).

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write as _},
    path::{Path, PathBuf},
};

use allsmith_electronics_model::{LibraryRef, Symbol};
use allsmith_kicad_format::{
    PartModel, SavedPart, SavedSymbol, write_footprint, write_symbol, write_symbol_with_model,
};

use super::models;
use crate::{LibraryError, OwnPart};

/// An existing file is replaced only when asked (A148).
pub fn write(folder: &Path, part: OwnPart<'_>, replace: bool) -> Result<LibraryRef, LibraryError> {
    let (library, ending, SavedPart { name: file, text, left_out }, model, name) = match part {
        OwnPart::Symbol { symbol, model: None } => {
            ("Own.kicad_symdir", "kicad_sym", write_symbol(symbol, ""), None, Some(&symbol.name))
        }
        OwnPart::Symbol { symbol, model: Some(model) } => {
            let SavedSymbol { symbol: saved, model } = with_model(folder, symbol, model)?;
            ("Own.kicad_symdir", "kicad_sym", saved, Some(model), Some(&symbol.name))
        }
        OwnPart::Footprint(footprint) => ("Own.pretty", "kicad_mod", write_footprint(footprint, ""), None, None),
    };
    let model = model.map(|text| (models::path(folder, &file), text));
    // KiCad knows a footprint by the name of its file.
    let name = LibraryRef::own(name.unwrap_or(&file));
    if !left_out.is_empty() {
        tracing::warn!(%name, count = left_out.len(), "KiCad has no place for some of what a part has");
    }
    let folder = folder.join(library);
    let path = folder.join(format!("{file}.{ending}"));
    let put = || {
        // As long as somebody else could have the name, the model stays beside its place.
        let model = model.map(|(path, text)| Written::new(path, &text)).transpose()?;
        fs::create_dir_all(&folder)?;
        if replace {
            Written::new(path.clone(), &text)?.into_place()?
        } else {
            put_new(&path, &text)?
        }
        let Some(model) = model else { return Ok(()) };
        model.into_place().inspect_err(|_| {
            if !replace {
                forget(&path)
            }
        })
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

fn with_model(folder: &Path, symbol: &Symbol, model: &PartModel) -> Result<SavedSymbol, LibraryError> {
    let others = models::all(folder).map_err(|error| error.to_string());
    let saved =
        others.and_then(|others| write_symbol_with_model(symbol, "", model, &models::for_kicad(folder), &others));
    saved.map_err(|reason| LibraryError::NotWritten { name: LibraryRef::own(&symbol.name), reason })
}

fn put_new(path: &Path, text: &str) -> io::Result<()> {
    let file = OpenOptions::new().write(true).create_new(true).open(path)?;
    fill(file, text).inspect_err(|_| forget(path))
}

/// A file beside its place. Whoever reads the library meanwhile finds the old one or the new one there, never half of
/// it.
struct Written {
    temporary: PathBuf,
    path: PathBuf,
}

impl Written {
    fn new(path: PathBuf, text: &str) -> io::Result<Self> {
        fs::create_dir_all(path.parent().unwrap_or(&path))?;
        let written = Self { temporary: path.with_extension("new"), path };
        fill(File::create(&written.temporary)?, text)?;
        Ok(written)
    }

    fn into_place(self) -> io::Result<()> {
        fs::rename(&self.temporary, &self.path)
    }
}

impl Drop for Written {
    fn drop(&mut self) {
        if self.temporary.exists() {
            forget(&self.temporary);
        }
    }
}

fn fill(mut file: File, text: &str) -> io::Result<()> {
    file.write_all(text.as_bytes())?;
    file.sync_all()
}

fn forget(path: &Path) {
    if let Err(cause) = fs::remove_file(path) {
        tracing::warn!(%cause, "a file of the own library that is not finished could not be removed");
    }
}
