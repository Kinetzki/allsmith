use std::{error::Error, fs, io};

use allsmith_project_store::{ProjectRepository, StoreError};

use crate::support::{
    DRAWING, OTHER_PART, PART, Workspace, as_bytes, files_below, project, sample_project, set_read_only,
};

#[test]
fn t_store_03_a_read_only_file_fails_the_save_and_keeps_the_old_files() {
    for path in [PART, OTHER_PART] {
        let workspace = Workspace::new();
        let repository = workspace.open_with_project();
        repository.append_journal("unsaved").expect("journals");
        set_read_only(&workspace.file(path), true);

        // One of the files would be replaced, the other one removed.
        let next = project(&[("project.json", "{}"), (PART, "changed"), (DRAWING, "{}")]);
        let error = repository.save(&next).expect_err("read-only");
        let source = error.source().and_then(|source| source.downcast_ref::<io::Error>()).expect("keeps its source");
        assert_eq!(source.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(error.to_string(), format!("could not access {path}"));
        assert_eq!(files_below(&workspace.project), as_bytes(&sample_project()));
        assert_eq!(repository.read_journal().expect("reads"), ["unsaved"]);

        set_read_only(&workspace.file(path), false);
        repository.save(&next).expect("saves once it is writable");
        assert_eq!(files_below(&workspace.project), as_bytes(&next));
    }
}

#[test]
#[cfg(windows)]
fn t_store_03_a_file_held_by_another_program_fails_the_save_and_keeps_the_old_files() {
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_SHARE_READ: u32 = 1;
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    repository.append_journal("unsaved").expect("journals");
    // Comes after other files in the save, so some have to be put back.
    let holder = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(workspace.file("project.json"))
        .expect("opens");

    let next = project(&[("project.json", "{}"), (PART, "changed"), (DRAWING, "{}")]);
    let error = repository.save(&next).expect_err("in use");
    assert!(matches!(&error, StoreError::Io { path, .. } if path == "project.json"), "{error:?}");
    assert_eq!(files_below(&workspace.project), as_bytes(&sample_project()));
    assert_eq!(repository.read_journal().expect("reads"), ["unsaved"]);

    drop(holder);
    repository.save(&next).expect("saves once it is free");
    assert_eq!(files_below(&workspace.project), as_bytes(&next));
}

#[test]
fn t_store_20_simulation_models_are_saved_with_everything_else_or_not_at_all() {
    const MODEL: &str = "simulation-models/55555555-5555-4555-8555-555555555555.json";
    let with_model = |part: &str, model: &str| {
        let mut files = sample_project();
        files.extend([(PART.to_owned(), part.to_owned()), (MODEL.to_owned(), model.to_owned())]);
        files
    };
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    let (old, new) = (with_model("{}", "{\"name\":\"REG\"}"), with_model("{\"part\":2}", "{\"name\":\"LDO\"}"));
    repository.save(&old).expect("saves");
    assert_eq!(repository.load().expect("loads"), Some(old.clone()));

    set_read_only(&workspace.file(MODEL), true);
    let error = repository.save(&new).expect_err("read-only");
    assert_eq!(error.to_string(), format!("could not access {MODEL}"));
    assert_eq!(files_below(&workspace.project), as_bytes(&old));
    set_read_only(&workspace.file(MODEL), false);
    repository.save(&new).expect("saves once it is writable");
    assert_eq!(files_below(&workspace.project), as_bytes(&new));
    repository.save(&sample_project()).expect("saves");
    assert_eq!(files_below(&workspace.project), as_bytes(&sample_project()), "a deleted model is gone");
}

#[test]
fn a_damaged_save_marker_is_reported() {
    let workspace = Workspace::new();
    drop(workspace.open_with_project());
    workspace.write(".allsmith/save/committed", r#"[{"path":"../evil.json","action":"remove"}]"#);
    fs::write(workspace.outer().join("evil.json"), "keep").expect("writes");
    let error = allsmith_project_store::FolderRepository::open(&workspace.project).err().expect("damaged");
    assert!(matches!(&error, StoreError::Corrupt { path, .. } if path == ".allsmith/save/committed"), "{error:?}");
    assert!(workspace.outer().join("evil.json").exists());
}
