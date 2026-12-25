use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use allsmith_project_store::{FolderRepository, ProjectFiles, ProjectRepository, StoreError};
use tempfile::TempDir;

pub const PART: &str = "parts/11111111-1111-4111-8111-111111111111.json";
pub const OTHER_PART: &str = "parts/22222222-2222-4222-8222-222222222222.json";
pub const ASSEMBLY: &str = "assemblies/33333333-3333-4333-8333-333333333333.json";
pub const DRAWING: &str = "drawings/44444444-4444-4444-8444-444444444444.json";

/// A project folder inside a temporary one, so that tests can also look at what is next to it.
pub struct Workspace {
    outer: TempDir,
    pub project: PathBuf,
}

impl Workspace {
    pub fn new() -> Self {
        let outer = TempDir::new().expect("temp folder");
        let project = outer.path().join("bracket");
        fs::create_dir(&project).expect("creates the project folder");
        Self { outer, project }
    }

    pub fn outer(&self) -> &Path {
        self.outer.path()
    }

    pub fn open(&self) -> FolderRepository {
        FolderRepository::open(&self.project).expect("opens")
    }

    /// Opens after saving `sample_project`.
    pub fn open_with_project(&self) -> FolderRepository {
        let repository = self.open();
        repository.save(&sample_project()).expect("saves");
        repository
    }

    pub fn file(&self, relative: &str) -> PathBuf {
        self.project.join(relative)
    }

    pub fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.file(relative)).expect("reads")
    }

    pub fn write(&self, relative: &str, content: impl AsRef<[u8]>) {
        let path = self.file(relative);
        fs::create_dir_all(path.parent().expect("has a parent")).expect("creates folders");
        fs::write(path, content).expect("writes");
    }
}

pub fn project(entries: &[(&str, &str)]) -> ProjectFiles {
    entries.iter().map(|(path, content)| ((*path).to_owned(), (*content).to_owned())).collect()
}

pub fn sample_project() -> ProjectFiles {
    project(&[
        ("project.json", "{\"name\":\"Gehäuse Ø 5\"}\n"),
        (PART, "{\"part\":1}"),
        (OTHER_PART, "{\"part\":2}"),
        (ASSEMBLY, "{\"assembly\":1}"),
    ])
}

/// Every file below `folder` with its content, except the private ones. Links are listed, not followed.
pub fn files_below(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![String::new()];
    while let Some(prefix) = folders.pop() {
        for entry in fs::read_dir(folder.join(&prefix)).expect("lists") {
            let entry = entry.expect("entry");
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if name.ends_with(".allsmith") {
                continue;
            }
            let kind = entry.file_type().expect("has a type");
            if kind.is_symlink() {
                files.insert(name, b"a link".to_vec());
            } else if kind.is_dir() {
                folders.push(name + "/");
            } else {
                files.insert(name, fs::read(entry.path()).expect("reads"));
            }
        }
    }
    files
}

pub fn as_bytes(files: &ProjectFiles) -> BTreeMap<String, Vec<u8>> {
    files.iter().map(|(path, content)| (path.clone(), content.clone().into_bytes())).collect()
}

/// The variant's name and the path it carries.
pub fn describe(error: &StoreError) -> (&'static str, String) {
    match error {
        StoreError::Locked => ("Locked", String::new()),
        StoreError::Corrupt { path, .. } => ("Corrupt", path.clone()),
        StoreError::TooLarge { path } => ("TooLarge", path.clone()),
        StoreError::ExternalChange { paths } => ("ExternalChange", paths.join(" ")),
        StoreError::OutsideProject { path } => ("OutsideProject", path.clone()),
        StoreError::AlreadyExists { path } => ("AlreadyExists", path.clone()),
        StoreError::ForeignFiles { files, .. } => ("ForeignFiles", files.join(" ")),
        StoreError::Io { path, .. } => ("Io", path.clone()),
    }
}

/// Needs no administrator rights, unlike a symbolic link.
#[cfg(windows)]
pub fn create_junction(link: &Path, target: &Path) {
    let output = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .args([link, target].map(|path| path.components().collect::<PathBuf>()))
        .output()
        .expect("cmd runs");
    assert!(output.status.success(), "mklink: {}", String::from_utf8_lossy(&output.stderr));
}

#[cfg(not(windows))]
pub fn create_junction(link: &Path, target: &Path) {
    std::os::unix::fs::symlink(target, link).expect("links");
}

pub fn set_read_only(path: &Path, read_only: bool) {
    let mut permissions = fs::metadata(path).expect("exists").permissions();
    permissions.set_readonly(read_only);
    fs::set_permissions(path, permissions).expect("changes");
}
