use std::fs;

use allsmith_project_store::{FolderRepository, ProjectFiles, ProjectRepository, StoreError};

use crate::support::{
    ASSEMBLY, DRAWING, OTHER_PART, PART, Workspace, as_bytes, describe, files_below, project, sample_project,
};

#[test]
fn t_store_01_a_saved_project_loads_equal_with_one_file_per_document() {
    let workspace = Workspace::new();
    let repository = workspace.open();
    assert_eq!(repository.load().expect("loads"), None, "nothing saved yet");
    assert_eq!(repository.peek().expect("reads"), None);

    repository.save(&sample_project()).expect("saves");
    assert_eq!(files_below(&workspace.project), as_bytes(&sample_project()));
    assert_eq!(repository.load().expect("loads"), Some(sample_project()));
    assert_eq!(repository.peek().expect("reads"), Some(sample_project()));

    drop(repository);
    assert_eq!(workspace.open().load().expect("loads"), Some(sample_project()));
}

#[test]
fn t_store_01_a_later_save_adds_replaces_and_removes_files() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    let next = project(&[("project.json", "{}"), (PART, "{\"part\":1}"), (DRAWING, "{\"drawing\":1}")]);
    repository.save(&next).expect("saves");
    assert_eq!(files_below(&workspace.project), as_bytes(&next));
    assert_eq!(repository.load().expect("loads"), Some(next));
}

#[test]
fn unchanged_files_are_not_written_again() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    let modified = |path: &str| fs::metadata(workspace.file(path)).and_then(|data| data.modified()).expect("time");
    let before = modified(PART);
    std::thread::sleep(std::time::Duration::from_millis(30));
    let mut next = sample_project();
    next.insert(OTHER_PART.to_owned(), "{\"part\":3}".to_owned());
    repository.save(&next).expect("saves");
    assert_eq!(modified(PART), before);
    assert_ne!(modified(OTHER_PART), before);
}

#[test]
fn only_files_of_the_layout_can_be_saved() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    let paths = [
        "../project.json",
        "parts/../../evil.json",
        "parts/bracket.json",
        "parts\\11111111-1111-4111-8111-111111111111.json",
        "PARTS/11111111-1111-4111-8111-111111111111.json",
        "parts/11111111-1111-4111-8111-111111111111.json:x",
        "notes.txt",
        ".allsmith/journal",
        "C:/evil.json",
        "",
    ];
    for path in paths {
        let mut files = sample_project();
        files.insert(path.to_owned(), "{}".to_owned());
        let error = repository.save(&files).expect_err(path);
        assert_eq!(describe(&error), ("Io", path.to_owned()));
    }
    let error = repository.save(&ProjectFiles::new()).expect_err("no project file");
    assert_eq!(describe(&error), ("Corrupt", "project.json".to_owned()));
    assert_eq!(files_below(workspace.outer()).len(), sample_project().len());
    assert_eq!(files_below(&workspace.project), as_bytes(&sample_project()));
}

#[test]
fn files_that_are_not_documents_are_left_alone() {
    let workspace = Workspace::new();
    let strays = ["readme.md", "parts/desktop.ini", "parts/bracket.json", "parts/old/note.txt", "exports/a.step"];
    for path in strays {
        workspace.write(path, "mine");
    }
    let repository = workspace.open();
    assert_eq!(repository.load().expect("loads"), None);
    repository.save(&sample_project()).expect("saves");
    repository.save(&project(&[("project.json", "{}")])).expect("saves");
    assert_eq!(repository.load().expect("loads"), Some(project(&[("project.json", "{}")])));
    for path in strays {
        assert_eq!(workspace.read(path), "mine", "{path}");
    }
}

#[test]
fn documents_without_a_project_file_are_not_an_empty_project() {
    let workspace = Workspace::new();
    workspace.write(ASSEMBLY, "{}");
    let error = workspace.open().load().expect_err("damaged");
    assert_eq!(error.to_string(), "project.json is damaged: the file is missing");
}

#[test]
fn text_that_is_not_utf_8_is_damage() {
    let workspace = Workspace::new();
    drop(workspace.open_with_project());
    workspace.write(PART, b"{\"name\":\"\xFF\"}");
    let error = workspace.open().load().expect_err("damaged");
    assert_eq!(error.to_string(), format!("{PART} is damaged: it is not UTF-8 text"));
}

#[test]
fn the_folder_gives_its_real_name() {
    let workspace = Workspace::new();
    let detour = workspace.project.join("..").join("BRACKET");
    let folder = if cfg!(windows) { detour } else { workspace.project.clone() };
    assert_eq!(FolderRepository::open(&folder).expect("opens").folder_name(), "bracket");
}

#[test]
fn only_an_existing_folder_can_be_opened() {
    let workspace = Workspace::new();
    workspace.write("file", "");
    for name in ["missing", "file"] {
        assert!(matches!(FolderRepository::open(&workspace.file(name)), Err(StoreError::Io { .. })), "{name}");
    }
    assert!(!workspace.file("missing").exists());
}
