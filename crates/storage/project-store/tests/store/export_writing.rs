use std::{fs, io, path::Path, sync::Barrier, thread};

use allsmith_project_store::{ExportScope, FolderRepository, ProjectRepository, StoreError};

use crate::support::{Workspace, describe, files_below, set_read_only};

const BOTH: [ExportScope; 2] = [ExportScope::ProjectOnly, ExportScope::Anywhere];

fn export(
    repository: &FolderRepository,
    path: &Path,
    content: &str,
    overwrite: bool,
    scope: ExportScope,
) -> Result<(), StoreError> {
    repository.write_export(path, content.as_bytes(), overwrite, scope).map(drop)
}

#[test]
fn t_store_07_an_existing_file_is_kept_unless_overwriting_is_asked_for() {
    for scope in BOTH {
        let workspace = Workspace::new();
        let repository = workspace.open();
        let path = Path::new("exports/a.step");
        workspace.write("exports/a.step", "old");

        let error = export(&repository, path, "new", false, scope).expect_err("exists");
        assert_eq!(describe(&error), ("AlreadyExists", "exports/a.step".to_owned()), "{scope:?}");
        assert_eq!(workspace.read("exports/a.step"), "old", "{scope:?}");

        export(&repository, path, "new", true, scope).expect("overwrites");
        assert_eq!(workspace.read("exports/a.step"), "new", "{scope:?}");
        assert_eq!(files_below(&workspace.project).len(), 1, "{scope:?}: no temporary files are left");
    }
}

#[test]
#[ignore = "slow"]
fn t_store_07_only_one_of_many_simultaneous_exports_creates_the_file() {
    const WRITERS: usize = 8;
    for scope in BOTH {
        for _ in 0..20 {
            let workspace = Workspace::new();
            let repository = workspace.open();
            let start = Barrier::new(WRITERS);
            let results: Vec<_> = thread::scope(|threads| {
                let writers: Vec<_> = (0..WRITERS)
                    .map(|number| {
                        let (repository, start) = (&repository, &start);
                        threads.spawn(move || {
                            start.wait();
                            export(repository, Path::new("a.step"), &number.to_string(), false, scope)
                        })
                    })
                    .collect();
                writers.into_iter().map(|writer| writer.join().expect("no panic")).collect()
            });
            let winners: Vec<usize> = (0..WRITERS).filter(|number| results[*number].is_ok()).collect();
            assert_eq!(winners.len(), 1, "{scope:?}: {results:?}");
            assert_eq!(workspace.read("a.step"), winners[0].to_string(), "{scope:?}");
            for error in results.into_iter().filter_map(Result::err) {
                assert_eq!(describe(&error), ("AlreadyExists", "a.step".to_owned()), "{scope:?}");
            }
        }
    }
}

#[test]
fn t_store_07_a_folder_is_never_replaced() {
    for scope in BOTH {
        let workspace = Workspace::new();
        let repository = workspace.open();
        workspace.write("a.step/inner.txt", "keep");
        let error = export(&repository, Path::new("a.step"), "new", false, scope).expect_err("exists");
        assert_eq!(describe(&error), ("AlreadyExists", "a.step".to_owned()));
        let error = export(&repository, Path::new("a.step"), "new", true, scope).expect_err("a folder");
        assert_eq!(describe(&error), ("Io", "a.step".to_owned()));
        assert_eq!(workspace.read("a.step/inner.txt"), "keep");
        assert_eq!(files_below(&workspace.project).len(), 1);
    }
}

#[test]
#[cfg(windows)]
fn a_failed_overwrite_keeps_the_old_file_and_leaves_nothing_behind() {
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_SHARE_READ: u32 = 1;
    for scope in BOTH {
        let workspace = Workspace::new();
        let repository = workspace.open();
        workspace.write("a.step", "old");
        let holder = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(workspace.file("a.step"))
            .expect("opens");
        let error = export(&repository, Path::new("a.step"), "new", true, scope).expect_err("in use");
        let StoreError::Io { path, source } = &error else { panic!("{error:?}") };
        assert_eq!(path, "a.step");
        assert!(source.raw_os_error().is_some(), "the system's reason is kept: {source:?}");
        drop(holder);
        assert_eq!(files_below(workspace.outer()).into_keys().collect::<Vec<_>>(), ["bracket/a.step"]);
        assert_eq!(workspace.read("a.step"), "old");
        assert!(fs::read_dir(workspace.file(".allsmith/tmp")).map_or(true, |mut left| left.next().is_none()));
    }
}

#[test]
fn unfinished_exports_are_removed_when_the_project_is_opened() {
    let workspace = Workspace::new();
    drop(workspace.open());
    workspace.write(".allsmith/tmp/.allsmith-x1y2z3.tmp", "half a file");
    let repository = workspace.open();
    assert!(!workspace.file(".allsmith/tmp").exists());
    export(&repository, Path::new("a.step"), "whole", false, ExportScope::ProjectOnly).expect("exports");
}

#[test]
fn the_users_own_paths_may_point_anywhere() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    let desktop = workspace.outer().join("desktop");
    fs::create_dir(&desktop).expect("creates");
    for path in [desktop.join("a.step"), "../desktop/b.step".into()] {
        let written = repository.write_export(&path, b"x", false, ExportScope::Anywhere).expect("exports");
        assert_eq!(fs::canonicalize(written.parent().expect("parent")).ok(), fs::canonicalize(&desktop).ok());
        assert_eq!(repository.read_external(&path, ExportScope::Anywhere).expect("reads"), b"x");
    }
    assert_eq!(files_below(&desktop).into_keys().collect::<Vec<_>>(), ["a.step", "b.step"]);
}

#[test]
fn the_users_own_paths_still_need_plain_names_and_an_existing_folder() {
    let workspace = Workspace::new();
    let repository = workspace.open();
    let expect_kind = |path: &str, kind: io::ErrorKind| {
        let error = export(&repository, Path::new(path), "x", true, ExportScope::Anywhere).expect_err(path);
        assert!(matches!(&error, StoreError::Io { source, .. } if source.kind() == kind), "{path}: {error:?}");
    };
    for path in ["NUL", "nul.step", "a.step:x", "a.step.", "a?.step", "", ".."] {
        expect_kind(path, io::ErrorKind::InvalidFilename);
    }
    expect_kind("missing/a.step", io::ErrorKind::NotFound);
    assert!(files_below(workspace.outer()).is_empty());
}

#[test]
fn a_file_that_another_program_is_reading_can_be_overwritten() {
    for scope in BOTH {
        let workspace = Workspace::new();
        let repository = workspace.open();
        workspace.write("a.step", "old");
        let mut reader = fs::File::open(workspace.file("a.step")).expect("opens");
        export(&repository, Path::new("a.step"), "new", true, scope).expect("overwrites");
        assert_eq!(workspace.read("a.step"), "new", "{scope:?}");
        let mut seen = String::new();
        io::Read::read_to_string(&mut reader, &mut seen).expect("reads");
        assert_eq!(seen, "old", "{scope:?}: the reader keeps the whole old file");
    }
}

#[test]
fn a_read_only_file_is_not_overwritten() {
    for scope in BOTH {
        let workspace = Workspace::new();
        let repository = workspace.open();
        workspace.write("a.step", "old");
        set_read_only(&workspace.file("a.step"), true);
        let error = export(&repository, Path::new("a.step"), "new", true, scope).expect_err("read-only");
        assert_eq!(describe(&error), ("Io", "a.step".to_owned()), "{scope:?}");
        assert_eq!(workspace.read("a.step"), "old", "{scope:?}");
        set_read_only(&workspace.file("a.step"), false);
    }
}
