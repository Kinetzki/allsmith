//! Finds and reads the project's JSON files. Names that no document can have are left alone.

use std::fs;

use crate::{
    ProjectFiles, StoreError,
    baseline::Baseline,
    digest,
    folder::ProjectFolder,
    layout::{self, DOCUMENT_FOLDERS, PROJECT_FILE},
    read::{check_sizes, read_limited},
};

pub fn read(folder: &ProjectFolder) -> Result<Option<ProjectFiles>, StoreError> {
    let paths = list(folder)?;
    if paths.is_empty() {
        return Ok(None);
    }
    // Treating this as an empty project would delete the documents at the next save.
    if !paths.iter().any(|path| path == PROJECT_FILE) {
        return Err(missing_project_file());
    }
    let lengths = paths.iter().map(|path| length(folder, path)).collect::<Result<Vec<u64>, StoreError>>()?;
    check_sizes(paths.iter().map(String::as_str).zip(lengths))?;
    let mut files = ProjectFiles::new();
    for path in paths {
        let bytes = read_limited(&folder.path(&path), &path)?;
        let content = String::from_utf8(bytes)
            .map_err(|_| StoreError::Corrupt { path: path.clone(), reason: "it is not UTF-8 text".to_owned() })?;
        files.insert(path, content);
    }
    Ok(Some(files))
}

pub fn read_baseline(folder: &ProjectFolder) -> Result<Baseline, StoreError> {
    list(folder)?
        .into_iter()
        .map(|path| {
            let file = folder.path(&path);
            let digest = digest::of_file(&file).map_err(|source| folder.io_error(&file, source))?;
            Ok((path, digest))
        })
        .collect()
}

/// Refuses files that `read` would not accept back.
pub fn validate(files: &ProjectFiles) -> Result<(), StoreError> {
    if let Some(path) = files.keys().find(|path| !layout::is_document_path(path)) {
        return Err(StoreError::Io {
            path: path.clone(),
            source: std::io::Error::new(std::io::ErrorKind::InvalidFilename, "not the name of a project file"),
        });
    }
    check_sizes(files.iter().map(|(path, content)| (path.as_str(), content.len() as u64)))?;
    if files.contains_key(PROJECT_FILE) { Ok(()) } else { Err(missing_project_file()) }
}

fn length(folder: &ProjectFolder, path: &str) -> Result<u64, StoreError> {
    let file = folder.path(path);
    fs::metadata(&file).map(|metadata| metadata.len()).map_err(|source| folder.io_error(&file, source))
}

fn list(folder: &ProjectFolder) -> Result<Vec<String>, StoreError> {
    let mut paths = Vec::new();
    if folder.has_file(PROJECT_FILE)? {
        paths.push(PROJECT_FILE.to_owned());
    }
    for name in DOCUMENT_FOLDERS {
        if !folder.has_folder(name)? {
            continue;
        }
        let path = folder.path(name);
        let io_error = |source| folder.io_error(&path, source);
        for entry in fs::read_dir(&path).map_err(io_error)? {
            let file_name = entry.map_err(io_error)?.file_name().to_string_lossy().to_ascii_lowercase();
            let document = format!("{name}/{file_name}");
            if layout::is_document_name(&file_name) && folder.has_file(&document)? {
                paths.push(document);
            }
        }
    }
    Ok(paths)
}

fn missing_project_file() -> StoreError {
    StoreError::Corrupt { path: PROJECT_FILE.to_owned(), reason: "the file is missing".to_owned() }
}
