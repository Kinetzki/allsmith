use std::{fs::File, path::Path};

use allsmith_project_store::{ExportScope, FolderRepository, MAX_FILE_BYTES, ProjectRepository};

use crate::support::{PART, Workspace, describe, sample_project};

/// Takes no time or space, because nothing is written.
fn grow(path: &Path, length: u64) {
    File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .and_then(|file| file.set_len(length))
        .expect("grows");
}

#[test]
fn t_store_09_the_limit_is_200_megabytes() {
    assert_eq!(MAX_FILE_BYTES, 209_715_200);
}

#[test]
fn t_store_09_an_oversized_project_file_is_refused_by_name() {
    for path in ["project.json", PART] {
        let workspace = Workspace::new();
        let repository = workspace.open_with_project();
        grow(&workspace.file(path), MAX_FILE_BYTES + 1);
        let error = repository.load().expect_err("too large");
        assert_eq!(describe(&error), ("TooLarge", path.to_owned()));
    }
}

#[test]
fn t_store_09_an_oversized_project_file_is_not_saved() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    let mut files = sample_project();
    files.insert(PART.to_owned(), " ".repeat(usize::try_from(MAX_FILE_BYTES).expect("fits") + 1));
    let error = repository.save(&files).expect_err("too large");
    assert_eq!(describe(&error), ("TooLarge", PART.to_owned()));
    assert_eq!(repository.load().expect("loads"), Some(sample_project()));
}

#[test]
fn t_store_09_documents_that_are_too_large_together_are_refused() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    for number in 0..6 {
        let path = format!("drawings/{number:08}-0000-4000-8000-000000000000.json");
        workspace.write(&path, "");
        grow(&workspace.file(&path), MAX_FILE_BYTES);
    }
    for result in [repository.load().map(drop), repository.peek().map(drop)] {
        assert_eq!(describe(&result.expect_err("too large")), ("TooLarge", "the project".to_owned()));
    }
}

#[test]
fn t_store_09_an_oversized_journal_is_refused_until_it_is_discarded() {
    let workspace = Workspace::new();
    let repository = workspace.open();
    workspace.write(".allsmith/journal", "");
    grow(&workspace.file(".allsmith/journal"), 1024 * 1024 * 1024 + 1);
    let refused = ("TooLarge", ".allsmith/journal".to_owned());
    assert_eq!(describe(&repository.read_journal().expect_err("too large")), refused);
    assert_eq!(describe(&repository.append_journal("more").expect_err("too large")), refused);
    repository.clear_journal().expect("discards");
    repository.append_journal("more").expect("journals");
    assert_eq!(repository.read_journal().expect("reads"), ["more"]);
}

#[test]
fn t_store_09_an_oversized_save_marker_is_refused() {
    let workspace = Workspace::new();
    drop(workspace.open_with_project());
    workspace.write(".allsmith/save/committed", "");
    grow(&workspace.file(".allsmith/save/committed"), MAX_FILE_BYTES + 1);
    let error = FolderRepository::open(&workspace.project).err().expect("too large");
    assert_eq!(describe(&error), ("TooLarge", ".allsmith/save/committed".to_owned()));
}

#[test]
fn t_store_09_an_oversized_import_is_refused() {
    let workspace = Workspace::new();
    let repository = workspace.open();
    let bytes = vec![b' '; usize::try_from(MAX_FILE_BYTES).expect("fits") + 1];
    assert_eq!(describe(&repository.store_import(&bytes).expect_err("too large")).0, "TooLarge");
    assert!(!workspace.file("imports").exists());

    let name = repository.store_import(b"ISO-10303-21;").expect("stores").name;
    grow(&workspace.file("imports").join(&name), MAX_FILE_BYTES + 1);
    let error = repository.read_import(&name).expect_err("too large");
    assert_eq!(describe(&error), ("TooLarge", format!("imports/{name}")));
}

#[test]
fn t_store_09_the_limit_applies_to_files_to_import_from_anywhere() {
    let workspace = Workspace::new();
    let repository = workspace.open();
    for scope in [ExportScope::ProjectOnly, ExportScope::Anywhere] {
        grow(&workspace.file("big.step"), MAX_FILE_BYTES + 1);
        let error = repository.read_external(Path::new("big.step"), scope).expect_err("too large");
        assert_eq!(describe(&error), ("TooLarge", "big.step".to_owned()));
    }
    grow(&workspace.file("big.step"), MAX_FILE_BYTES);
    let bytes = repository.read_external(Path::new("big.step"), ExportScope::ProjectOnly).expect("just fits");
    assert_eq!(bytes.len() as u64, MAX_FILE_BYTES);
}
