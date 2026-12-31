//! The files with simulation models. Each belongs to the symbol of the same name (A328).

use std::{
    fs, io,
    path::{Component, Path, PathBuf},
};

use allsmith_kicad_format::MAX_BYTES;

/// Inside the folder of the library.
pub const FOLDER: &str = "Own.models";

/// Where the model of a symbol lies, by the name of the symbol's file without its ending.
pub fn path(folder: &Path, name: &str) -> PathBuf {
    folder.join(FOLDER).join(format!("{name}.lib"))
}

/// What parts call one of the folders in the library. KiCad would look for anything shorter in the folder of the project.
pub fn for_kicad(library: &Path, folder: &str) -> String {
    library.join(folder).display().to_string().replace('\\', "/")
}

/// The names of all files, without their ending, and what is in them.
pub fn all(folder: &Path) -> io::Result<Vec<(String, String)>> {
    let entries = match fs::read_dir(folder.join(FOLDER)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry?;
        let about = entry.metadata()?;
        if about.is_file() && about.len() <= MAX_BYTES as u64 {
            let name = entry.path().file_stem().unwrap_or_default().to_string_lossy().into_owned();
            files.push((name, String::from_utf8_lossy(&fs::read(entry.path())?).into_owned()));
        }
    }
    Ok(files)
}

/// `named` is what a symbol calls the file. The symbol can be anybody's, so only files of the library are opened.
pub fn read(folder: &Path, named: &str) -> Result<Vec<u8>, String> {
    let path = folder.join(inside(folder, Path::new(named), FOLDER).ok_or("it lies outside of your library")?);
    let about = fs::metadata(&path).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => "your library does not have it".to_owned(),
        _ => error.to_string(),
    })?;
    if !about.is_file() || about.len() > MAX_BYTES as u64 {
        return Err(format!("it is not a file of at most {} MB", MAX_BYTES / 1_000_000));
    }
    fs::read(&path).map_err(|error| error.to_string())
}

/// Where a file lies in the library that a part calls `named`. None for one outside of it, unless it is in a folder that
/// is called like `ours`.
pub fn inside(library: &Path, named: &Path, ours: &str) -> Option<PathBuf> {
    let within = named.strip_prefix(library).unwrap_or(named);
    if within.components().all(|part| matches!(part, Component::Normal(_))) {
        return Some(within.to_owned());
    }
    // The library was somewhere else when the part was written.
    let is_ours = named.parent()?.file_name()? == ours;
    is_ours.then_some(Path::new(ours).join(named.file_name()?))
}
