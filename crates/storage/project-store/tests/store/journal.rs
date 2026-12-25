use std::{fs, fs::OpenOptions, io::Write};

use allsmith_project_store::ProjectRepository;

use crate::support::{PART, Workspace, describe, sample_project};

const JOURNAL: &str = ".allsmith/journal";

#[test]
fn t_store_08_unsaved_work_is_offered_after_a_crash() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    assert_eq!(repository.read_journal().expect("reads"), Vec::<String>::new());
    let entries = ["{\"step\":1}", "", "{\"name\":\"Ø\\n\"}\n"];
    for entry in entries {
        repository.append_journal(entry).expect("journals");
    }
    drop(repository);

    let repository = workspace.open();
    assert_eq!(repository.load().expect("loads"), Some(sample_project()), "unsaved work is kept apart");
    assert_eq!(repository.read_journal().expect("reads"), entries);
}

#[test]
fn t_store_08_a_torn_tail_is_dropped_at_any_length_and_overwritten_by_the_next_entry() {
    let workspace = Workspace::new();
    let repository = workspace.open();
    repository.append_journal("first").expect("journals");
    let whole = fs::read(workspace.file(JOURNAL)).expect("reads").len();
    repository.append_journal("second").expect("journals");
    let full = fs::read(workspace.file(JOURNAL)).expect("reads");
    drop(repository);

    for cut in whole..full.len() {
        workspace.write(JOURNAL, &full[..cut]);
        let repository = workspace.open();
        assert_eq!(repository.read_journal().expect("reads"), ["first"], "cut at {cut}");
        repository.append_journal("third").expect("journals");
        assert_eq!(repository.read_journal().expect("reads"), ["first", "third"], "cut at {cut}");
    }
}

#[test]
fn t_store_08_an_entry_torn_while_the_project_stays_open_does_not_damage_the_journal() {
    let workspace = Workspace::new();
    let repository = workspace.open();
    repository.append_journal("first").expect("journals");
    let half = fs::read(workspace.file(JOURNAL)).expect("reads");
    let mut file = OpenOptions::new().append(true).open(workspace.file(JOURNAL)).expect("opens");
    file.write_all(&half[..half.len() / 2]).expect("writes");
    drop(file);
    repository.append_journal("second").expect("journals");
    assert_eq!(repository.read_journal().expect("reads"), ["first", "second"]);
}

#[test]
fn t_store_08_damage_in_the_middle_is_reported_and_can_be_cleared() {
    let workspace = Workspace::new();
    let repository = workspace.open();
    for entry in ["first", "second", "third"] {
        repository.append_journal(entry).expect("journals");
    }
    drop(repository);
    let mut bytes = fs::read(workspace.file(JOURNAL)).expect("reads");
    let second = bytes.windows(6).position(|window| window == b"second").expect("stored as text");
    bytes[second] = b'S';
    workspace.write(JOURNAL, &bytes);

    let repository = workspace.open();
    let error = repository.read_journal().expect_err("damaged");
    let message = ".allsmith/journal is damaged: entry 2 cannot be read, but more entries follow";
    assert_eq!(error.to_string(), message);
    assert_eq!(describe(&repository.append_journal("fourth").expect_err("damaged")).0, "Corrupt");
    assert_eq!(fs::read(workspace.file(JOURNAL)).expect("reads"), bytes, "the evidence stays");

    repository.clear_journal().expect("clears");
    repository.append_journal("fresh").expect("journals");
    assert_eq!(repository.read_journal().expect("reads"), ["fresh"]);
}

#[test]
fn saving_and_clearing_empty_the_journal() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    repository.clear_journal().expect("nothing to clear");

    repository.append_journal("cleared").expect("journals");
    repository.clear_journal().expect("clears");
    assert!(repository.read_journal().expect("reads").is_empty());

    repository.append_journal("saved").expect("journals");
    repository.save(&sample_project()).expect("saves, though no file changed");
    assert!(repository.read_journal().expect("reads").is_empty());

    repository.append_journal("next").expect("journals");
    drop(repository);
    let repository = workspace.open();
    repository.load().expect("loads");
    assert_eq!(repository.read_journal().expect("reads"), ["next"]);
}

#[test]
fn t_store_08_a_journal_torn_in_its_first_entry_is_empty() {
    let workspace = Workspace::new();
    let repository = workspace.open();
    repository.append_journal("first").expect("journals");
    drop(repository);
    let full = fs::read(workspace.file(JOURNAL)).expect("reads");
    for cut in 0..full.len() {
        workspace.write(JOURNAL, &full[..cut]);
        let repository = workspace.open();
        assert!(repository.read_journal().expect("reads").is_empty(), "cut at {cut}");
        repository.append_journal("again").expect("journals");
        assert_eq!(repository.read_journal().expect("reads"), ["again"], "cut at {cut}");
    }
}

#[test]
fn t_store_08_a_journal_lost_while_the_project_is_open_is_reported_once_and_then_started_anew() {
    type Lose = fn(&Workspace);
    let cases: [(&str, Lose); 3] = [
        ("deleted", |w| fs::remove_file(w.file(JOURNAL)).expect("deletes")),
        ("emptied", |w| w.write(JOURNAL, "")),
        ("cut short", |w| {
            let whole = fs::read(w.file(JOURNAL)).expect("reads");
            w.write(JOURNAL, &whole[..whole.len() - 1]);
        }),
    ];
    for (name, lose) in cases {
        for reopen in [false, true] {
            let context = format!("{name}, reopened before: {reopen}");
            let workspace = Workspace::new();
            let mut repository = workspace.open_with_project();
            repository.append_journal("first").expect("journals");
            repository.append_journal("second").expect("journals");
            if reopen {
                drop(repository);
                repository = workspace.open();
                repository.load().expect("loads");
                assert_eq!(repository.read_journal().expect("reads"), ["first", "second"]);
            }
            lose(&workspace);

            let lost = ("Corrupt", JOURNAL.to_owned());
            assert_eq!(describe(&repository.read_journal().expect_err(&context)), lost, "{context}");
            assert_eq!(describe(&repository.append_journal("third").expect_err(&context)), lost, "{context}");
            repository.append_journal("all unsaved work").expect(&context);
            repository.append_journal("fourth").expect(&context);
            drop(repository);

            let repository = workspace.open();
            repository.load().expect("loads");
            assert_eq!(repository.read_journal().expect(&context), ["all unsaved work", "fourth"], "{context}");
        }
    }
}

#[test]
fn a_lost_journal_does_not_keep_the_project_from_being_saved_or_the_work_from_being_discarded() {
    for save in [false, true] {
        let workspace = Workspace::new();
        let repository = workspace.open_with_project();
        repository.append_journal("first").expect("journals");
        fs::remove_file(workspace.file(JOURNAL)).expect("deletes");
        if save {
            repository.save(&sample_project()).expect("saves");
        } else {
            repository.clear_journal().expect("discards");
        }
        repository.append_journal("next").expect("journals");
        assert_eq!(repository.read_journal().expect("reads"), ["next"]);
    }
}

#[test]
fn t_store_12_the_next_session_finds_what_the_journal_started_again_with() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    for entry in ["first", "second"] {
        repository.append_journal(entry).expect("journals");
    }
    assert!(!repository.is_journal_large());
    repository.restart_journal("all work").expect("starts again");
    repository.append_journal("third").expect("journals");
    drop(repository);

    let unfinished = ".allsmith/tmp/journal";
    workspace.write(unfinished, "cut off by a crash");
    let repository = workspace.open();
    assert!(!workspace.file(unfinished).exists());
    repository.load().expect("loads");
    assert_eq!(repository.read_journal().expect("reads"), ["all work", "third"]);

    workspace.write(PART, "theirs");
    repository.load().expect("loads");
    assert_eq!(describe(&repository.read_journal().expect_err("other files")), ("ExternalChange", PART.to_owned()));
}

#[cfg(windows)]
#[test]
fn t_store_12_a_journal_that_another_program_holds_open_goes_on_growing() {
    use std::os::windows::fs::OpenOptionsExt;

    const SHARE_READ_AND_WRITE: u32 = 3;

    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    repository.append_journal("first").expect("journals");
    let reader = OpenOptions::new().read(true).share_mode(SHARE_READ_AND_WRITE).open(workspace.file(JOURNAL));
    let error = repository.restart_journal("all work").expect_err("cannot be replaced");
    assert_eq!(describe(&error), ("Io", JOURNAL.to_owned()));
    repository.append_journal("second").expect("journals");
    drop(reader.expect("opens"));
    assert_eq!(repository.read_journal().expect("reads"), ["first", "second"]);
    repository.restart_journal("all work").expect("starts again");
    assert_eq!(repository.read_journal().expect("reads"), ["all work"]);
}
