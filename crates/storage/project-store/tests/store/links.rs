//! A project can come from anyone, so links in place of its own folders are not followed.

use std::fs;

use allsmith_project_store::{FolderRepository, ProjectRepository, StoreError};

use crate::support::{PART, Workspace, create_junction, describe, files_below, project, sample_project};

#[test]
fn a_linked_document_folder_is_refused() {
    let workspace = Workspace::new();
    let elsewhere = workspace.outer().join("elsewhere");
    fs::create_dir(&elsewhere).expect("creates");
    fs::write(elsewhere.join("11111111-1111-4111-8111-111111111111.json"), "not yours").expect("writes");
    workspace.write("project.json", "{}");
    create_junction(&workspace.file("parts"), &elsewhere);

    let repository = workspace.open();
    let refused = ("Corrupt", "parts".to_owned());
    assert_eq!(describe(&repository.load().expect_err("linked")), refused);
    assert_eq!(describe(&repository.save(&sample_project()).expect_err("linked")), refused);
    assert_eq!(files_below(&elsewhere).len(), 1);
    assert_eq!(fs::read(elsewhere.join(PART.trim_start_matches("parts/"))).expect("reads"), b"not yours");
}

#[test]
fn a_linked_private_folder_is_refused() {
    let workspace = Workspace::new();
    let elsewhere = workspace.outer().join("elsewhere");
    fs::create_dir(&elsewhere).expect("creates");
    create_junction(&workspace.file(".allsmith"), &elsewhere);
    let error = FolderRepository::open(&workspace.project).err().expect("linked");
    assert_eq!(describe(&error), ("Corrupt", ".allsmith".to_owned()));
    assert_eq!(fs::read_dir(&elsewhere).expect("lists").count(), 0);
}

#[test]
fn a_linked_save_or_scratch_folder_is_refused() {
    for name in [".allsmith/save", ".allsmith/tmp"] {
        let workspace = Workspace::new();
        drop(workspace.open());
        let elsewhere = workspace.outer().join("elsewhere");
        fs::create_dir(&elsewhere).expect("creates");
        fs::write(elsewhere.join("keep.txt"), "keep").expect("writes");
        create_junction(&workspace.file(name), &elsewhere);
        let error = FolderRepository::open(&workspace.project).err().expect("linked");
        assert_eq!(describe(&error), ("Corrupt", name.to_owned()));
        assert!(elsewhere.join("keep.txt").exists(), "{name}");
    }
}

#[test]
fn a_linked_import_folder_is_refused() {
    let workspace = Workspace::new();
    let elsewhere = workspace.outer().join("elsewhere");
    fs::create_dir(&elsewhere).expect("creates");
    create_junction(&workspace.file("imports"), &elsewhere);
    let repository = workspace.open();
    let refused = ("Corrupt", "imports".to_owned());
    assert_eq!(describe(&repository.store_import(b"abc").expect_err("linked")), refused);
    let name = format!("{}.step", "0".repeat(64));
    assert_eq!(describe(&repository.read_import(&name).expect_err("linked")), refused);
    fs::write(elsewhere.join(&name), "not yours").expect("writes");
    assert_eq!(describe(&repository.remove_import(&name).expect_err("linked")), refused);
    assert_eq!(files_below(&elsewhere).into_keys().collect::<Vec<_>>(), [name]);
}

#[test]
fn a_folder_in_place_of_a_document_is_refused() {
    let workspace = Workspace::new();
    workspace.write("project.json", "{}");
    fs::create_dir_all(workspace.file(PART)).expect("creates");
    let error = workspace.open().load().expect_err("a folder");
    assert_eq!(describe(&error), ("Corrupt", PART.to_owned()));
}

#[test]
fn a_project_opened_through_a_link_is_the_same_project() {
    let workspace = Workspace::new();
    let link = workspace.outer().join("shortcut");
    create_junction(&link, &workspace.project);
    let through_link = FolderRepository::open(&link).expect("opens");
    assert_eq!(through_link.folder_name(), "bracket");
    through_link.save(&project(&[("project.json", "{}")])).expect("saves");
    assert_eq!(workspace.read("project.json"), "{}");
    assert!(matches!(FolderRepository::open(&workspace.project), Err(StoreError::Locked)));
}
