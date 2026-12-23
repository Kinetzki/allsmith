use std::fs;

use allsmith_project_store::ProjectRepository;

use crate::support::{
    ASSEMBLY, DRAWING, OTHER_PART, PART, Workspace, as_bytes, describe, files_below, project, sample_project,
};

type Tamper = fn(&Workspace);

/// What another program may do to the sample project, with the files it touches.
const OUTSIDE_CHANGES: [(&str, Tamper, &[&str]); 6] = [
    ("edit", |w| w.write(PART, "theirs"), &[PART]),
    ("edit project.json", |w| w.write("project.json", "theirs"), &["project.json"]),
    ("delete", |w| fs::remove_file(w.file(ASSEMBLY)).expect("deletes"), &[ASSEMBLY]),
    (
        "new part",
        |w| w.write("parts/55555555-5555-4555-8555-555555555555.json", "theirs"),
        &["parts/55555555-5555-4555-8555-555555555555.json"],
    ),
    ("new drawing in a new folder", |w| w.write(DRAWING, "theirs"), &[DRAWING]),
    (
        "several",
        |w| {
            w.write(OTHER_PART, "theirs");
            w.write(DRAWING, "theirs");
            fs::remove_file(w.file(ASSEMBLY)).expect("deletes");
        },
        &[ASSEMBLY, DRAWING, OTHER_PART],
    ),
];

#[test]
fn t_store_04_outside_changes_block_saving_until_the_project_is_reloaded() {
    for (name, tamper, expected) in OUTSIDE_CHANGES {
        let workspace = Workspace::new();
        let repository = workspace.open_with_project();
        repository.append_journal("unsaved").expect("journals");
        tamper(&workspace);
        let theirs = files_below(&workspace.project);

        let mine = project(&[("project.json", "mine"), (PART, "mine")]);
        for attempt in 0..2 {
            let error = repository.save(&mine).expect_err(name);
            assert_eq!(describe(&error), ("ExternalChange", expected.join(" ")), "{name}, attempt {attempt}");
        }
        assert_eq!(files_below(&workspace.project), theirs, "{name}: nothing is written");
        assert_eq!(repository.read_journal().expect("reads"), ["unsaved"], "{name}");

        let reloaded = repository.load().expect("loads").expect("a project");
        assert_eq!(as_bytes(&reloaded), theirs, "{name}");
        repository.save(&mine).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(files_below(&workspace.project), as_bytes(&mine), "{name}");
    }
}

#[test]
fn t_store_08_unsaved_work_waits_until_the_files_it_builds_on_are_back() {
    for (name, tamper, touched) in OUTSIDE_CHANGES {
        let workspace = Workspace::new();
        let repository = workspace.open_with_project();
        repository.append_journal("unsaved").expect("journals");
        drop(repository);
        tamper(&workspace);
        let theirs = files_below(&workspace.project);

        let repository = workspace.open();
        repository.load().expect("loads");
        let refused = ("ExternalChange", touched.join(" "));
        assert_eq!(describe(&repository.read_journal().expect_err(name)), refused, "{name}");
        assert_eq!(describe(&repository.append_journal("more").expect_err(name)), refused, "{name}");
        assert_eq!(files_below(&workspace.project), theirs, "{name}");

        for path in touched {
            match sample_project().get(*path) {
                Some(content) => workspace.write(path, content),
                None => fs::remove_file(workspace.file(path)).expect("deletes"),
            }
        }
        repository.load().expect("loads");
        assert_eq!(repository.read_journal().expect(name), ["unsaved"], "{name}");
        repository.append_journal("more").expect("journals");
        assert_eq!(repository.read_journal().expect(name), ["unsaved", "more"], "{name}");
    }
}

#[test]
fn t_store_08_unsaved_work_can_be_read_and_goes_on_over_files_that_changed() {
    for (name, tamper, touched) in OUTSIDE_CHANGES {
        let workspace = Workspace::new();
        let repository = workspace.open_with_project();
        repository.append_journal("unsaved").expect("journals");
        drop(repository);
        tamper(&workspace);
        let theirs = files_below(&workspace.project);

        let repository = workspace.open();
        repository.load().expect("loads");
        assert_eq!(repository.read_journal_over_changes().expect(name), ["unsaved"], "{name}");
        repository.append_journal("more").expect(name);
        assert_eq!(files_below(&workspace.project), theirs, "{name}: only the journal is written");
        drop(repository);

        let repository = workspace.open();
        repository.load().expect("loads");
        let refused = ("ExternalChange", touched.join(" "));
        assert_eq!(describe(&repository.read_journal().expect_err(name)), refused, "{name}: asked again");
        assert_eq!(repository.read_journal_over_changes().expect(name), ["unsaved", "more"], "{name}");
        let mine = project(&[("project.json", "mine"), (PART, "mine")]);
        repository.save(&mine).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(files_below(&workspace.project), as_bytes(&mine), "{name}");
        assert!(repository.read_journal().expect(name).is_empty(), "{name}");
    }
}

#[test]
fn t_store_08_unsaved_work_whose_files_changed_can_be_discarded() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    repository.append_journal("unsaved").expect("journals");
    workspace.write(PART, "theirs");
    repository.load().expect("loads");
    repository.read_journal().expect_err("made on other files");
    repository.clear_journal().expect("discards");
    repository.append_journal("new work").expect("journals");
    drop(repository);

    let repository = workspace.open();
    repository.load().expect("loads");
    assert_eq!(repository.read_journal().expect("reads"), ["new work"]);
}

#[test]
fn t_store_04_looking_at_outside_changes_does_not_accept_them() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    workspace.write(PART, "theirs");
    let seen = repository.peek().expect("reads").expect("a project");
    assert_eq!(seen[PART], "theirs");
    let error = repository.save(&sample_project()).expect_err("not reloaded");
    assert_eq!(describe(&error), ("ExternalChange", PART.to_owned()));
}

#[test]
fn t_store_04_a_project_that_was_never_loaded_is_not_overwritten() {
    let workspace = Workspace::new();
    drop(workspace.open_with_project());
    let error = workspace.open().save(&project(&[("project.json", "{}")])).expect_err("not loaded");
    let expected = [ASSEMBLY, PART, OTHER_PART, "project.json"].join(" ");
    assert_eq!(describe(&error), ("ExternalChange", expected));
    assert_eq!(files_below(&workspace.project), as_bytes(&sample_project()));
}

#[test]
fn touching_a_file_without_changing_it_is_no_change() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    workspace.write(PART, &sample_project()[PART]);
    repository.save(&project(&[("project.json", "{}")])).expect("saves");
}
