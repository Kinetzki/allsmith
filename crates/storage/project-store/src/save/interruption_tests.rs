//! Stops saves and recoveries at every disk operation they make.

use std::{
    collections::BTreeMap,
    fs, io,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use tempfile::TempDir;

use crate::{FolderRepository, ProjectFiles, ProjectRepository, StoreError, faulty_disk::FaultyDisk};

const EDITED: &str = "parts/11111111-1111-4111-8111-111111111111.json";
const UNTOUCHED: &str = "parts/22222222-2222-4222-8222-222222222222.json";
const REMOVED: &str = "assemblies/33333333-3333-4333-8333-333333333333.json";
const ADDED: &str = "drawings/44444444-4444-4444-8444-444444444444.json";
const JOURNAL: [&str; 2] = ["first unsaved step", "second unsaved step"];

/// One file for each thing that a save does to them.
const PATHS: [&str; 5] = ["project.json", EDITED, UNTOUCHED, REMOVED, ADDED];
/// What another program writes into one of them.
const THEIRS: &str = "theirs";

fn project(entries: &[(&str, &str)]) -> ProjectFiles {
    entries.iter().map(|(path, content)| ((*path).to_owned(), (*content).to_owned())).collect()
}

fn old_project() -> ProjectFiles {
    project(&[("project.json", "old project"), (EDITED, "old part"), (UNTOUCHED, "same"), (REMOVED, "old assembly")])
}

fn new_project() -> ProjectFiles {
    project(&[("project.json", "new project"), (EDITED, "new part"), (UNTOUCHED, "same"), (ADDED, "new drawing")])
}

/// A folder with the old project and unsaved work in the journal.
fn folder_with_unsaved_work() -> TempDir {
    let folder = TempDir::new().expect("temp folder");
    let repository = FolderRepository::open(folder.path()).expect("opens");
    repository.save(&old_project()).expect("saves");
    for entry in JOURNAL {
        repository.append_journal(entry).expect("journals");
    }
    folder
}

fn save_new_project(folder: &Path, disk: FaultyDisk) -> Result<(), StoreError> {
    let repository = FolderRepository::open_with(folder, Box::new(disk)).expect("opens");
    repository.load().expect("loads");
    repository.save(&new_project())
}

/// Every file of the folder except the private ones, read without the code under test.
fn files_on_disk(folder: &Path) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    let mut folders = vec![String::new()];
    while let Some(prefix) = folders.pop() {
        for entry in fs::read_dir(folder.join(&prefix)).expect("lists") {
            let entry = entry.expect("entry");
            let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if name == ".allsmith" {
                continue;
            }
            if entry.path().is_dir() {
                folders.push(name + "/");
            } else {
                files.insert(name, fs::read_to_string(entry.path()).expect("reads"));
            }
        }
    }
    files
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    AllOld,
    AllNew,
}

/// Reopens the way the app would after a crash.
fn reopen_and_check(folder: &Path, context: &str) -> Outcome {
    let repository = FolderRepository::open(folder).unwrap_or_else(|error| panic!("{context}: {error:?}"));
    let files = files_on_disk(folder);
    assert_eq!(repository.load().expect("loads").as_ref(), Some(&files), "{context}");
    let journal = repository.read_journal().expect("reads the journal");
    assert!(!folder.join(".allsmith/save").exists(), "{context}: leftovers");
    if files == old_project() {
        assert_eq!(journal, JOURNAL, "{context}: the unsaved work goes with the old files");
        Outcome::AllOld
    } else {
        assert_eq!(files, new_project(), "{context}: neither all old nor all new");
        assert!(journal.is_empty(), "{context}: saved work is still in the journal");
        Outcome::AllNew
    }
}

/// `files` after another program wrote `path`.
fn with_theirs(mut files: ProjectFiles, path: &str) -> ProjectFiles {
    files.insert(path.to_owned(), THEIRS.to_owned());
    files
}

fn interrupt_and_write_theirs(call: usize, path: &str) -> TempDir {
    let folder = folder_with_unsaved_work();
    let _ = save_new_project(folder.path(), FaultyDisk::killed_at(call));
    let target = folder.path().join(path);
    fs::create_dir_all(target.parent().expect("has a parent")).expect("creates");
    fs::write(target, THEIRS).expect("writes");
    folder
}

/// Reopens after `interrupt_and_write_theirs`. The unsaved work is saved, or can be restored once the
/// file is as it was.
fn reopen_and_check_theirs(folder: &Path, path: &str, context: &str) {
    let repository = FolderRepository::open(folder).unwrap_or_else(|error| panic!("{context}: {error:?}"));
    let files = files_on_disk(folder);
    assert_eq!(repository.load().expect("loads").as_ref(), Some(&files), "{context}");
    assert!(!folder.join(".allsmith/save").exists(), "{context}: leftovers");
    if files == with_theirs(new_project(), path) {
        assert!(repository.read_journal().expect("reads").is_empty(), "{context}: saved work is still in the journal");
        return;
    }
    assert_eq!(files, with_theirs(old_project(), path), "{context}: neither all old nor all new");
    match repository.read_journal() {
        Err(StoreError::ExternalChange { paths }) => assert_eq!(paths, [path], "{context}"),
        other => panic!("{context}: {other:?}"),
    }
    match old_project().get(path) {
        Some(content) => fs::write(folder.join(path), content),
        None => fs::remove_file(folder.join(path)),
    }
    .expect("puts the file back");
    repository.load().expect("loads");
    assert_eq!(repository.read_journal().expect("reads"), JOURNAL, "{context}");
}

fn calls_of_a_full_save() -> usize {
    let folder = folder_with_unsaved_work();
    let disk = FaultyDisk::new(|_| false);
    save_new_project(folder.path(), disk.clone()).expect("saves");
    disk.calls()
}

#[test]
#[ignore = "slow"]
fn t_store_02_a_save_killed_at_any_step_leaves_all_old_or_all_new() {
    let mut outcomes = Vec::new();
    for call in 0..calls_of_a_full_save() {
        let folder = folder_with_unsaved_work();
        let saved = save_new_project(folder.path(), FaultyDisk::killed_at(call));
        let committed = folder.path().join(".allsmith/save/committed").exists();
        let expected = if saved.is_ok() || committed { Outcome::AllNew } else { Outcome::AllOld };
        assert_eq!(reopen_and_check(folder.path(), &format!("killed at {call}")), expected, "killed at {call}");
        outcomes.push(expected);
    }
    let first_new = outcomes.iter().position(|outcome| *outcome == Outcome::AllNew).expect("some saves are finished");
    assert!(first_new > 0, "some saves are discarded");
    assert!(outcomes[first_new..].iter().all(|outcome| *outcome == Outcome::AllNew), "one step decides: {outcomes:?}");
}

#[test]
#[ignore = "slow"]
fn t_store_02_a_recovery_killed_at_any_step_can_be_repeated() {
    for save_call in 0..calls_of_a_full_save() {
        for recovery_call in 0.. {
            let folder = folder_with_unsaved_work();
            let _ = save_new_project(folder.path(), FaultyDisk::killed_at(save_call));
            let recovered = FolderRepository::open_with(folder.path(), Box::new(FaultyDisk::killed_at(recovery_call)));
            let finished = recovered.is_ok();
            drop(recovered);
            reopen_and_check(folder.path(), &format!("killed at {save_call}, then at {recovery_call}"));
            if finished {
                break;
            }
        }
    }
}

#[test]
#[ignore = "slow"]
fn t_store_03_a_disk_error_at_any_step_keeps_the_old_files() {
    for call in 0..calls_of_a_full_save() {
        let folder = folder_with_unsaved_work();
        let disk = FaultyDisk::new(move |current| current == call);
        let repository = FolderRepository::open_with(folder.path(), Box::new(disk)).expect("opens");
        repository.load().expect("loads");
        match repository.save(&new_project()) {
            Err(StoreError::Io { source, .. }) => {
                assert_eq!(source.kind(), io::ErrorKind::StorageFull, "failed at {call}");
                assert_eq!(files_on_disk(folder.path()), old_project(), "failed at {call}");
                assert_eq!(repository.read_journal().expect("reads"), JOURNAL, "failed at {call}");
                repository.save(&new_project()).unwrap_or_else(|error| panic!("retry after {call}: {error:?}"));
            }
            Err(error) => panic!("failed at {call}: {error:?}"),
            // Only tidying up failed.
            Ok(()) => assert_eq!(call + 1, calls_of_a_full_save()),
        }
        assert_eq!(files_on_disk(folder.path()), new_project(), "failed at {call}");
        assert!(repository.read_journal().expect("reads").is_empty(), "failed at {call}");
    }
}

#[test]
#[ignore = "slow"]
fn t_store_03_a_failed_save_killed_while_it_is_undone_leaves_all_old_or_all_new() {
    let calls = calls_of_a_full_save();
    for call in 0..calls {
        for undo_steps in 1.. {
            let folder = folder_with_unsaved_work();
            let disk = FaultyDisk::new(move |current| current == call || current >= call + undo_steps);
            let saved = save_new_project(folder.path(), disk.clone());
            reopen_and_check(folder.path(), &format!("failed at {call}, killed {undo_steps} later"));
            if saved.is_ok() || disk.calls() <= call + undo_steps {
                break;
            }
        }
    }
}

#[test]
#[ignore = "slow"]
fn t_store_03_a_save_that_could_not_be_undone_is_undone_before_the_next_operation() {
    for call in 0..calls_of_a_full_save() - 1 {
        let folder = folder_with_unsaved_work();
        let broken = Arc::new(AtomicUsize::new(0));
        let disk = FaultyDisk::new({
            let broken = Arc::clone(&broken);
            move |current| current >= call && broken.load(Ordering::SeqCst) == 0
        });
        let repository = FolderRepository::open_with(folder.path(), Box::new(disk)).expect("opens");
        repository.load().expect("loads");
        repository.save(&new_project()).expect_err("the disk is gone");
        broken.store(1, Ordering::SeqCst);

        repository.append_journal("third unsaved step").expect("works again");
        assert_eq!(files_on_disk(folder.path()), old_project(), "broken from {call}");
        let expected = [JOURNAL[0], JOURNAL[1], "third unsaved step"];
        assert_eq!(repository.read_journal().expect("reads"), expected, "broken from {call}");
    }
}

#[test]
#[ignore = "slow"]
fn t_store_04_what_another_program_writes_at_any_moment_of_a_save_is_kept() {
    for path in PATHS {
        for call in 0.. {
            let context = format!("{path} written before call {call}");
            let folder = folder_with_unsaved_work();
            let target = folder.path().join(path);
            fs::create_dir_all(target.parent().expect("has a parent")).expect("creates");
            let disk = FaultyDisk::new(move |current| {
                if current == call {
                    fs::write(&target, THEIRS).expect("writes");
                }
                false
            });
            let repository = FolderRepository::open_with(folder.path(), Box::new(disk.clone())).expect("opens");
            repository.load().expect("loads");
            let saved = repository.save(&new_project());
            if disk.calls() <= call {
                break;
            }
            let files = files_on_disk(folder.path());
            match saved {
                Ok(()) => assert_eq!(files, with_theirs(new_project(), path), "{context}"),
                Err(StoreError::ExternalChange { paths }) => {
                    assert_eq!(paths, [path], "{context}");
                    assert_eq!(files, with_theirs(old_project(), path), "{context}");
                    assert_eq!(repository.read_journal().expect("reads"), JOURNAL, "{context}");
                }
                Err(error) => panic!("{context}: {error:?}"),
            }
            match repository.save(&new_project()) {
                Err(StoreError::ExternalChange { paths }) => assert_eq!(paths, [path], "{context}"),
                other => panic!("{context}: {other:?}"),
            }
        }
    }
}

#[test]
fn t_store_04_what_another_program_deletes_during_a_save_is_reported() {
    for path in ["project.json", EDITED, REMOVED] {
        let folder = folder_with_unsaved_work();
        let target = folder.path().join(path);
        let disk = FaultyDisk::new(move |current| {
            if current == 0 {
                fs::remove_file(&target).expect("deletes");
            }
            false
        });
        let repository = FolderRepository::open_with(folder.path(), Box::new(disk)).expect("opens");
        repository.load().expect("loads");
        match repository.save(&new_project()) {
            Err(StoreError::ExternalChange { paths }) => assert_eq!(paths, [path]),
            other => panic!("{path}: {other:?}"),
        }
        let mut expected = old_project();
        expected.remove(path);
        assert_eq!(files_on_disk(folder.path()), expected, "{path}");
        assert_eq!(repository.read_journal().expect("reads"), JOURNAL, "{path}");
    }
}

#[test]
#[ignore = "slow"]
fn t_store_04_what_another_program_writes_after_an_interrupted_save_is_kept() {
    for path in PATHS {
        for call in 0..calls_of_a_full_save() {
            let folder = interrupt_and_write_theirs(call, path);
            reopen_and_check_theirs(folder.path(), path, &format!("killed at {call}, then {path} written"));
        }
    }
}

#[test]
#[ignore = "slow"]
fn t_store_04_a_recovery_that_meets_a_changed_file_can_be_repeated_after_stopping_anywhere() {
    for save_call in 0..calls_of_a_full_save() {
        for recovery_call in 0.. {
            let folder = interrupt_and_write_theirs(save_call, EDITED);
            let recovered = FolderRepository::open_with(folder.path(), Box::new(FaultyDisk::killed_at(recovery_call)));
            let finished = recovered.is_ok();
            drop(recovered);
            let context = format!("killed at {save_call}, written, then killed at {recovery_call}");
            reopen_and_check_theirs(folder.path(), EDITED, &context);
            if finished {
                break;
            }
        }
    }
}
