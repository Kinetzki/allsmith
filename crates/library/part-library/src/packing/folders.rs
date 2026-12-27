//! Finds and reads the files of KiCad's libraries.

use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
};

use allsmith_kicad_format::Source;

use super::{Problems, all};

/// A file or folder with its name, which goes without the extension.
pub struct Found {
    pub name: String,
    pub path: PathBuf,
}

/// Everything in the folder that has the extension, sorted by name.
pub fn list(folder: &Path, extension: &str) -> Result<Vec<Found>, Problems> {
    let entries = fs::read_dir(folder).map_err(|error| failed(folder, &error))?;
    let paths = all(entries.map(|entry| entry.map(|entry| entry.path()).map_err(|error| failed(folder, &error))))?;
    let wanted = paths.into_iter().filter(|path| path.extension() == Some(OsStr::new(extension)));
    let mut found = all(wanted.map(|path| match path.file_stem().and_then(OsStr::to_str) {
        Some(name) => Ok(Found { name: name.to_owned(), path }),
        None => Err(Problems::one(format!("{}: this name is not in Unicode", path.display()))),
    }))?;
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

pub struct TextFile {
    pub name: String,
    /// What errors call it.
    path: String,
    pub text: String,
}

impl TextFile {
    pub fn read(found: Found) -> Result<Self, Problems> {
        let text = fs::read_to_string(&found.path).map_err(|error| failed(&found.path, &error))?;
        Ok(Self { name: found.name, path: found.path.display().to_string(), text })
    }

    pub fn source(&self) -> Source<'_> {
        Source { file: &self.path, text: &self.text }
    }
}

fn failed(path: &Path, error: &io::Error) -> Problems {
    Problems::one(format!("{}: {error}", path.display()))
}
