use std::fs;

use allsmith_project_store::{FolderRepository, ProjectRepository, StoreError};

use crate::support::Workspace;

#[test]
fn t_store_05_a_second_open_is_refused_until_the_first_ends() {
    let workspace = Workspace::new();
    let first = workspace.open_with_project();
    for folder in [workspace.project.clone(), workspace.project.join("..").join("bracket")] {
        assert!(matches!(FolderRepository::open(&folder), Err(StoreError::Locked)));
    }
    assert!(first.load().expect("still works").is_some());
    drop(first);
    workspace.open();
}

#[test]
fn t_store_05_a_refused_open_does_not_disturb_the_owner() {
    let workspace = Workspace::new();
    let owner = workspace.open_with_project();
    owner.append_journal("unsaved").expect("journals");
    workspace.write(".allsmith/save/0.new", "a save in progress");
    assert!(matches!(FolderRepository::open(&workspace.project), Err(StoreError::Locked)));
    assert_eq!(workspace.read(".allsmith/save/0.new"), "a save in progress");
    assert_eq!(owner.read_journal().expect("reads"), ["unsaved"]);
}

#[test]
#[cfg(windows)]
fn t_store_05_the_lock_file_cannot_be_deleted_while_it_is_held() {
    let workspace = Workspace::new();
    let owner = workspace.open();
    fs::remove_file(workspace.file(".allsmith/lock")).expect_err("in use");
    assert!(matches!(FolderRepository::open(&workspace.project), Err(StoreError::Locked)));
    drop(owner);
}

#[test]
fn t_store_05_a_lock_file_without_an_owner_is_no_obstacle() {
    let workspace = Workspace::new();
    workspace.write(".allsmith/lock", "left by a program that is gone");
    workspace.open();
}
