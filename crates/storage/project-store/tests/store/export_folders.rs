//! T-STORE-11 and T-STORE-14: folders that go out as a whole.

use std::{fs, io, path::Path};

use allsmith_project_store::{ExportScope, FolderFiles, FolderRepository, ProjectRepository, StoreError};

use crate::support::{Workspace, create_junction, describe, files_below};

const BOTH: [ExportScope; 2] = [ExportScope::ProjectOnly, ExportScope::Anywhere];
const RECORD: &str = "allsmith-export.json";

fn files(entries: &[(&str, &str)]) -> FolderFiles {
    entries.iter().map(|(path, content)| ((*path).to_owned(), content.as_bytes().to_vec())).collect()
}

fn mixer() -> FolderFiles {
    files(&[("mixer.kicad_pro", "project"), ("mixer.kicad_sch", "sheet"), ("Own.pretty/R.kicad_mod", "footprint")])
}

fn export(
    repository: &FolderRepository,
    files: &FolderFiles,
    overwrite: bool,
    scope: ExportScope,
) -> Result<(), StoreError> {
    repository.write_export_folder(Path::new("kicad/mixer"), files, overwrite, scope).map(drop)
}

/// A project in which the folder for exports exists, because a user's own path needs one that does.
fn workspace() -> Workspace {
    let workspace = Workspace::new();
    fs::create_dir(workspace.file("kicad")).expect("creates");
    workspace
}

fn exported(workspace: &Workspace) -> FolderFiles {
    let mut found = files_below(&workspace.file("kicad/mixer"));
    assert!(found.remove(RECORD).is_some(), "it says what was written");
    found
}

#[test]
fn t_store_11_an_existing_folder_is_kept_unless_overwriting_is_asked_for() {
    for scope in BOTH {
        let workspace = workspace();
        let repository = workspace.open();
        export(&repository, &mixer(), false, scope).expect("exports");
        assert_eq!(exported(&workspace), mixer(), "{scope:?}");

        let next = files(&[("mixer.kicad_pro", "project 2"), ("power.kicad_sch", "sheet 2")]);
        let error = export(&repository, &next, false, scope).expect_err("exists");
        assert_eq!(describe(&error), ("AlreadyExists", "kicad/mixer".to_owned()), "{scope:?}");
        assert_eq!(exported(&workspace), mixer(), "{scope:?}");

        export(&repository, &next, true, scope).expect("overwrites");
        assert_eq!(exported(&workspace), next, "{scope:?}");
        let left = files_below(workspace.outer()).into_keys().filter(|path| !path.contains("kicad/mixer/"));
        assert_eq!(left.collect::<Vec<_>>(), [""; 0], "{scope:?}: no temporary files are left");
    }
}

#[test]
fn t_store_11_a_folder_that_another_program_has_written_into_is_never_replaced() {
    type Change = fn(&Workspace);
    let cases: [(&str, Change); 7] = [
        ("mixer.kicad_prl", |workspace| workspace.write("kicad/mixer/mixer.kicad_prl", "opened by KiCad")),
        ("mixer.kicad_sch", |workspace| workspace.write("kicad/mixer/mixer.kicad_sch", "saved by KiCad")),
        ("Own.pretty/X.kicad_mod", |workspace| workspace.write("kicad/mixer/Own.pretty/X.kicad_mod", "added")),
        ("backups/", |workspace| fs::create_dir(workspace.file("kicad/mixer/backups")).expect("creates")),
        ("link", |workspace| create_junction(&workspace.file("kicad/mixer/link"), &workspace.file("kicad"))),
        ("Own.pretty/ mixer.kicad_pro mixer.kicad_sch", |workspace| {
            fs::remove_file(workspace.file("kicad/mixer").join(RECORD)).expect("removes");
        }),
        ("Own.pretty/ mixer.kicad_pro mixer.kicad_sch", |workspace| {
            workspace.write(&format!("kicad/mixer/{RECORD}"), "{ damaged");
        }),
    ];
    for (expected, change) in cases {
        for scope in BOTH {
            let workspace = workspace();
            let repository = workspace.open();
            export(&repository, &mixer(), false, scope).expect("exports");
            change(&workspace);
            let before = files_below(workspace.outer());
            let error = export(&repository, &mixer(), true, scope).expect_err("not ours alone");
            let StoreError::ForeignFiles { path, mut files } = error else { panic!("{error:?}") };
            files.sort();
            assert_eq!((path.as_str(), files.join(" ").as_str()), ("kicad/mixer", expected), "{scope:?}");
            assert_eq!(files_below(workspace.outer()), before, "{expected}, {scope:?}");
        }
    }
}

#[test]
fn t_store_11_an_opened_project_is_never_replaced() {
    let workspace = workspace();
    for name in ["a.kicad_pro", "a.kicad_sch", "a.kicad_pcb", "b.txt", "c.txt", "d.txt", "e.txt"] {
        workspace.write(&format!("kicad/mixer/{name}"), "by hand");
    }
    let repository = workspace.open();
    for scope in BOTH {
        let error = export(&repository, &mixer(), false, scope).expect_err("exists");
        assert_eq!(describe(&error).0, "AlreadyExists");
        let error = export(&repository, &mixer(), true, scope).expect_err("written by KiCad");
        let StoreError::ForeignFiles { files, .. } = &error else { panic!("{error:?}") };
        assert_eq!(files.len(), 5, "some names are enough: {error}");
    }
    assert_eq!(files_below(&workspace.file("kicad/mixer")).len(), 7);
}

#[test]
fn t_store_11_files_that_are_gone_or_an_empty_folder_are_no_obstacle() {
    let workspace = workspace();
    let repository = workspace.open();
    fs::create_dir(workspace.file("kicad/mixer")).expect("creates");
    export(&repository, &mixer(), false, ExportScope::ProjectOnly).expect("the folder is empty");
    fs::remove_file(workspace.file("kicad/mixer/mixer.kicad_sch")).expect("removes");
    export(&repository, &mixer(), true, ExportScope::ProjectOnly).expect("nothing foreign is in it");
    assert_eq!(exported(&workspace), mixer());
}

#[test]
fn t_store_11_an_agents_folder_stays_inside_the_project() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    let before = files_below(workspace.outer());
    let outside = workspace.outer().join("mixer");
    let outside = outside.to_str().expect("text");
    for path in ["../mixer", outside, ".", "", "parts", "parts/mixer", ".allsmith/mixer", "imports", "NUL", "a:b"] {
        let error = repository
            .write_export_folder(Path::new(path), &mixer(), true, ExportScope::ProjectOnly)
            .expect_err(&format!("{path:?} was written"));
        assert_eq!(describe(&error), ("OutsideProject", path.to_owned()));
    }
    assert_eq!(files_below(workspace.outer()), before);
}

#[test]
fn t_store_11_only_plain_names_are_written() {
    let workspace = workspace();
    let repository = workspace.open();
    for names in [
        &["../mixer.kicad_pro"][..],
        &["/mixer.kicad_pro"],
        &["Own.pretty//R.kicad_mod"],
        &[r"Own.pretty\R.kicad_mod"],
        &["NUL.kicad_mod"],
        &["r.kicad_mod", "R.kicad_mod"],
        &["Allsmith-Export.json"],
    ] {
        let files = files(&names.iter().map(|name| (*name, "x")).collect::<Vec<_>>());
        let error = export(&repository, &files, false, ExportScope::ProjectOnly).expect_err(names[0]);
        let StoreError::Io { source, .. } = &error else { panic!("{names:?}: {error:?}") };
        assert_eq!(source.kind(), io::ErrorKind::InvalidFilename, "{names:?}");
    }
    assert!(files_below(workspace.outer()).is_empty());
    assert!(!workspace.file("kicad/mixer").exists());
}

#[test]
fn a_folder_never_takes_the_place_of_a_file() {
    for scope in BOTH {
        let workspace = workspace();
        let repository = workspace.open();
        workspace.write("kicad/mixer", "a file");
        let error = export(&repository, &mixer(), false, scope).expect_err("exists");
        assert_eq!(describe(&error), ("AlreadyExists", "kicad/mixer".to_owned()));
        let error = export(&repository, &mixer(), true, scope).expect_err("a file");
        assert_eq!(describe(&error), ("Io", "kicad/mixer".to_owned()));
        assert_eq!(workspace.read("kicad/mixer"), "a file");
    }
}

#[test]
fn t_store_14_a_check_beforehand_gives_the_answer_that_writing_would_give() {
    type Prepare = fn(&Workspace);
    let cases: [(&str, Prepare); 7] = [
        ("nothing", |_| {}),
        ("an empty folder", |workspace| fs::create_dir(workspace.file("kicad/mixer")).expect("creates")),
        ("a file", |workspace| workspace.write("kicad/mixer", "a file")),
        ("as we wrote it", |workspace| {
            export(&workspace.open(), &mixer(), false, ExportScope::Anywhere).expect("ours")
        }),
        ("a file is gone", |workspace| {
            export(&workspace.open(), &mixer(), false, ExportScope::Anywhere).expect("ours");
            fs::remove_file(workspace.file("kicad/mixer/mixer.kicad_sch")).expect("removes");
        }),
        ("a file is changed", |workspace| {
            export(&workspace.open(), &mixer(), false, ExportScope::Anywhere).expect("ours");
            workspace.write("kicad/mixer/mixer.kicad_sch", "saved by KiCad");
        }),
        ("somebody else's folder", |workspace| workspace.write("kicad/mixer/mixer.kicad_sch", "by hand")),
    ];
    let answer = |result: Result<(), StoreError>| result.map_err(|error| describe(&error));
    for (there, prepare) in cases {
        for (scope, overwrite) in BOTH.into_iter().flat_map(|scope| [(scope, false), (scope, true)]) {
            let workspace = workspace();
            prepare(&workspace);
            let repository = workspace.open();
            let before = files_below(workspace.outer());
            let checked = answer(repository.check_export_folder(Path::new("kicad/mixer"), overwrite, scope));
            assert_eq!(files_below(workspace.outer()), before, "{there}: nothing changes");
            let written = answer(export(&repository, &mixer(), overwrite, scope));
            assert_eq!(checked, written, "{there}, {scope:?}, overwrite {overwrite}");
        }
    }
}

#[test]
fn t_store_14_a_check_beforehand_creates_no_folder_and_stays_inside_the_project() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    let check = |path: &str| repository.check_export_folder(Path::new(path), true, ExportScope::ProjectOnly);
    check("new/mixer").expect("nothing is there");
    assert!(!workspace.file("new").exists());
    for path in ["../mixer", "parts/mixer", ".allsmith/mixer"] {
        let error = check(path).expect_err(path);
        assert_eq!(describe(&error), ("OutsideProject", path.to_owned()));
    }
}

#[test]
#[cfg(windows)]
fn a_folder_that_is_in_use_stays_as_it_is() {
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_SHARE_READ: u32 = 1;
    let workspace = workspace();
    let repository = workspace.open();
    export(&repository, &mixer(), false, ExportScope::Anywhere).expect("exports");
    let holder = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(workspace.file("kicad/mixer/mixer.kicad_sch"))
        .expect("opens");
    let changed = files(&[("mixer.kicad_pro", "project 2")]);
    let error = export(&repository, &changed, true, ExportScope::Anywhere).expect_err("in use");
    assert_eq!(describe(&error), ("Io", "kicad/mixer".to_owned()));
    assert_eq!(exported(&workspace), mixer());
    drop(holder);
    export(&repository, &changed, true, ExportScope::Anywhere).expect("free again");
    assert_eq!(exported(&workspace), changed);
}
