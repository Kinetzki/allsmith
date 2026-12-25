//! Which files of a folder belong to a library.

use std::{
    ffi::OsStr,
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use super::SkippedFile;
use crate::PartKind;

/// A folder with more is not one that somebody has filled with parts of their own.
const MAX_FILES: usize = 5_000;

const SYMBOL: &str = "kicad_sym";
const FOOTPRINT: &str = "kicad_mod";

/// Two that are equal have the same contents, too.
#[derive(Clone, Default, PartialEq)]
pub struct Found {
    /// In the order of their names.
    pub libraries: Vec<FoundLibrary>,
    pub skipped: Vec<SkippedFile>,
}

#[derive(Clone, PartialEq)]
pub struct FoundLibrary {
    pub kind: PartKind,
    pub name: String,
    pub files: Vec<FoundFile>,
}

#[derive(Clone, PartialEq)]
pub struct FoundFile {
    pub path: PathBuf,
    pub length: u64,
    changed: Option<SystemTime>,
    is_folder: bool,
}

/// KiCad keeps symbols as a file for each library, or as a folder `.kicad_symdir` with a file for each symbol, and
/// footprints in folders `.pretty`. Everything else is none of our business.
pub fn walk(folder: &Path, is_shipped: &dyn Fn(PartKind, &str) -> bool) -> Found {
    let mut walk = Walk { folder, is_shipped, found: Found::default(), room: MAX_FILES };
    if !folder.exists() {
        return walk.found;
    }
    for entry in walk.entries(folder) {
        let ending = entry.path.extension().unwrap_or_default();
        let is = |known: &str| ending.eq_ignore_ascii_case(known);
        let (kind, inside) = match entry.is_folder {
            false if is(SYMBOL) => (PartKind::Symbol, None),
            true if is("kicad_symdir") => (PartKind::Symbol, Some(SYMBOL)),
            true if is("pretty") => (PartKind::Footprint, Some(FOOTPRINT)),
            _ => continue,
        };
        walk.library(kind, entry, inside);
    }
    walk.found
}

struct Walk<'a> {
    folder: &'a Path,
    is_shipped: &'a dyn Fn(PartKind, &str) -> bool,
    found: Found,
    /// For so many files more.
    room: usize,
}

impl Walk<'_> {
    /// `inside` is the ending of its files, if it is a folder.
    fn library(&mut self, kind: PartKind, entry: FoundFile, inside: Option<&str>) {
        let Some(name) = entry.path.file_stem().and_then(OsStr::to_str).map(str::to_owned) else {
            return self.skip(&entry.path, "its name is not in Unicode");
        };
        if (self.is_shipped)(kind, &name) {
            return self.skip(&entry.path, "the library that comes with allsmith has the same name");
        }
        if self.found.libraries.iter().any(|library| library.kind == kind && library.name == name) {
            return self.skip(&entry.path, "another library here has the same name");
        }
        let mut files = match inside {
            None => vec![entry],
            Some(ending) => self.entries(&entry.path).into_iter().filter(|file| file.has(ending)).collect(),
        };
        if let Some(first) = files.get(self.room) {
            let first = first.path.clone();
            self.skip(&first, format!("from here on nothing is read, because only {MAX_FILES} files are"));
            files.truncate(self.room);
        }
        self.room -= files.len();
        self.found.libraries.push(FoundLibrary { kind, name, files });
    }

    fn entries(&mut self, inside: &Path) -> Vec<FoundFile> {
        let file = |entry: io::Result<fs::DirEntry>| {
            let entry = entry?;
            let file = entry.metadata()?;
            let (length, changed) = (file.len(), file.modified().ok());
            Ok(FoundFile { path: entry.path(), length, changed, is_folder: file.is_dir() })
        };
        match fs::read_dir(inside).and_then(|entries| entries.map(file).collect::<io::Result<Vec<_>>>()) {
            Ok(mut files) => {
                files.sort_by(|a, b| a.path.cmp(&b.path));
                files
            }
            Err(error) => {
                self.skip(inside, error.to_string());
                Vec::new()
            }
        }
    }

    fn skip(&mut self, path: &Path, reason: impl Into<String>) {
        self.found.skipped.push(SkippedFile { file: name_in(self.folder, path), reason: reason.into() });
    }
}

impl FoundFile {
    fn has(&self, ending: &str) -> bool {
        !self.is_folder && self.path.extension().is_some_and(|own| own.eq_ignore_ascii_case(ending))
    }
}

/// What errors call a file.
pub fn name_in(folder: &Path, path: &Path) -> String {
    path.strip_prefix(folder).unwrap_or(path).display().to_string()
}
