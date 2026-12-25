use std::fs;

use allsmith_project_store::{ProjectRepository, StoredImport};

use crate::support::{Workspace, describe, sample_project};

/// SHA-256 of "abc", from FIPS 180-2.
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad.step";

fn stored(name: &str, is_new: bool) -> StoredImport {
    StoredImport { name: name.to_owned(), is_new }
}

#[test]
fn imports_are_stored_once_under_their_content() {
    let workspace = Workspace::new();
    let repository = workspace.open();
    assert_eq!(repository.store_import(b"abc").expect("stores"), stored(ABC, true));
    let written = fs::metadata(workspace.file("imports").join(ABC)).and_then(|data| data.modified()).expect("time");
    assert_eq!(repository.store_import(b"abc").expect("stores again"), stored(ABC, false));
    let kept = fs::metadata(workspace.file("imports").join(ABC)).and_then(|data| data.modified()).expect("time");
    assert_eq!(written, kept);
    assert_ne!(repository.store_import(b"abd").expect("stores").name, ABC);
    assert_eq!(repository.read_import(ABC).expect("reads"), b"abc");
    assert_eq!(fs::read_dir(workspace.file("imports")).expect("lists").count(), 2);
}

#[test]
fn imports_outlive_saves() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    repository.store_import(b"abc").expect("stores");
    repository.save(&sample_project()).expect("imports are no outside change");
    drop(repository);
    assert_eq!(workspace.open().read_import(ABC).expect("reads"), b"abc");
}

#[test]
fn a_changed_import_is_reported_and_repaired_by_importing_again() {
    let workspace = Workspace::new();
    let repository = workspace.open();
    repository.store_import(b"abc").expect("stores");
    workspace.write(&format!("imports/{ABC}"), "tampered");
    let error = repository.read_import(ABC).expect_err("changed");
    assert_eq!(describe(&error), ("Corrupt", format!("imports/{ABC}")));
    assert_eq!(repository.store_import(b"abc").expect("stores"), stored(ABC, false));
    assert_eq!(repository.read_import(ABC).expect("reads"), b"abc");
}

#[test]
fn an_import_can_be_taken_back() {
    let workspace = Workspace::new();
    let repository = workspace.open();
    repository.store_import(b"abc").expect("stores");
    repository.remove_import(ABC).expect("removes");
    assert_eq!(fs::read_dir(workspace.file("imports")).expect("lists").count(), 0);
    assert_eq!(describe(&repository.remove_import(ABC).expect_err("gone")), ("Io", format!("imports/{ABC}")));
    workspace.write("imports/part.step", "mine");
    for name in ["part.step", "../project.json", ""] {
        assert_eq!(describe(&repository.remove_import(name).expect_err(name)), ("Io", name.to_owned()));
    }
    assert_eq!(fs::read_dir(workspace.file("imports")).expect("lists").count(), 1);
}

#[test]
fn only_names_of_stored_imports_are_read() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    workspace.write("imports/part.step", "mine");
    let long = format!("../imports/{ABC}");
    let stream = format!("{ABC}:x");
    for name in ["part.step", "../project.json", "", long.as_str(), stream.as_str()] {
        let error = repository.read_import(name).expect_err(name);
        assert_eq!(describe(&error), ("Io", name.to_owned()));
    }
    let error = repository.read_import(ABC).expect_err("never stored");
    assert_eq!(error.to_string(), format!("could not access imports/{ABC}"));
}

#[test]
#[ignore = "slow"]
fn the_same_file_can_be_imported_several_times_at_once() {
    for _ in 0..20 {
        let workspace = Workspace::new();
        let repository = workspace.open();
        std::thread::scope(|threads| {
            let imports: Vec<_> = (0..8).map(|_| threads.spawn(|| repository.store_import(b"abc"))).collect();
            for import in imports {
                assert_eq!(import.join().expect("no panic").expect("stores").name, ABC);
            }
        });
        assert_eq!(repository.read_import(ABC).expect("reads"), b"abc");
    }
}
