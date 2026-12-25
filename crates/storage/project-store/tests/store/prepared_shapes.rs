//! T-STORE-13: 3D shapes in their faster form can be gone or damaged at any time without any harm.

use std::{
    collections::BTreeSet,
    fs::{self, File},
    time::{Duration, SystemTime},
};

use allsmith_project_store::{MAX_FILE_BYTES, ProjectRepository};

use crate::support::{Workspace, create_junction, files_below, sample_project};

const FOLDER: &str = ".allsmith/shapes";

fn stored(workspace: &Workspace) -> BTreeSet<String> {
    let Ok(entries) = fs::read_dir(workspace.file(FOLDER)) else { return BTreeSet::new() };
    entries.map(|entry| entry.expect("entry").file_name().into_string().expect("plain name")).collect()
}

/// Of the only one that is kept.
fn only_file(workspace: &Workspace) -> String {
    let names = stored(workspace);
    assert_eq!(names.len(), 1);
    format!("{FOLDER}/{}", names.first().expect("one"))
}

#[test]
fn t_store_13_a_shape_is_found_again_whatever_it_is_called() {
    let workspace = Workspace::new();
    let long = "x".repeat(10_000);
    let names = ["a", "A", "", "..", "../../project.json", "C:\\Windows\\win.ini", "nul", "a:b", "ü 1.5, 1, 1", &long];
    let repository = workspace.open_with_project();
    for name in names {
        assert_eq!(repository.read_prepared_shape(name), None, "{name}");
        repository.keep_prepared_shape(name, name.as_bytes());
    }
    assert_eq!(files_below(workspace.outer()).len(), sample_project().len());
    drop(repository);
    let repository = workspace.open();
    for name in names {
        assert_eq!(repository.read_prepared_shape(name).as_deref(), Some(name.as_bytes()), "{name}");
    }
    assert_eq!(stored(&workspace).len(), names.len());
    repository.keep_prepared_shape("a", b"another form");
    assert_eq!(repository.read_prepared_shape("a").as_deref(), Some(&b"another form"[..]));
    assert_eq!(stored(&workspace).len(), names.len());
}

#[test]
fn t_store_13_whatever_becomes_of_the_shapes_the_project_is_the_same() {
    type Tamper = fn(&Workspace);
    /// What another program may do, and what is found under the name afterwards.
    const CHANGES: [(&str, Tamper, Option<&[u8]>); 6] = [
        ("deleted", |w| fs::remove_file(w.file(&only_file(w))).expect("deletes"), None),
        ("folder deleted", |w| fs::remove_dir_all(w.file(FOLDER)).expect("deletes"), None),
        // Whoever loads the shape finds the damage.
        ("damaged", |w| w.write(&only_file(w), "dama"), Some(b"dama")),
        ("emptied", |w| w.write(&only_file(w), ""), Some(b"")),
        (
            "too large",
            |w| {
                let file = File::options().write(true).open(w.file(&only_file(w))).expect("opens");
                file.set_len(MAX_FILE_BYTES + 1).expect("grows");
            },
            None,
        ),
        ("added to", |w| w.write(&format!("{FOLDER}/mine.txt"), "mine"), Some(b"form")),
    ];
    for (name, tamper, expected) in CHANGES {
        let workspace = Workspace::new();
        let repository = workspace.open_with_project();
        repository.append_journal("unsaved").expect("journals");
        repository.keep_prepared_shape("shape", b"form");
        tamper(&workspace);
        assert_eq!(repository.read_prepared_shape("shape").as_deref(), expected, "{name}");
        repository.keep_prepared_shape("shape", b"made again");
        assert_eq!(repository.read_prepared_shape("shape").as_deref(), Some(&b"made again"[..]), "{name}");

        assert_eq!(repository.peek().expect("reads"), Some(sample_project()), "{name}");
        assert_eq!(repository.read_journal().expect("reads"), ["unsaved"], "{name}");
        repository.save(&sample_project()).expect("nothing of the project changed");
    }
}

#[test]
fn t_store_13_links_are_not_followed() {
    let workspace = Workspace::new();
    let elsewhere = workspace.outer().join("elsewhere");
    fs::create_dir(&elsewhere).expect("creates");
    let repository = workspace.open_with_project();
    create_junction(&workspace.file(FOLDER), &elsewhere);
    repository.keep_prepared_shape("shape", b"form");
    assert_eq!(repository.read_prepared_shape("shape"), None);
    assert_eq!(files_below(&elsewhere).len(), 0);
}

/// All together may take up 500 MB.
#[test]
fn the_oldest_shapes_make_room_for_new_ones() {
    let workspace = Workspace::new();
    let repository = workspace.open();
    workspace.write(&format!("{FOLDER}/mine.txt"), "not a shape");
    let start = SystemTime::now() - Duration::from_secs(3_600);
    let mut files = Vec::new();
    // The names are not in the order of their age.
    for (name, minutes) in [("c", 3), ("a", 1), ("d", 4), ("b", 2)] {
        let before = stored(&workspace);
        repository.keep_prepared_shape(name, b"form");
        let new = stored(&workspace).difference(&before).next().expect("it is there").clone();
        let file = File::options().write(true).open(workspace.file(FOLDER).join(&new)).expect("opens");
        file.set_len(125 * 1024 * 1024).expect("grows");
        file.set_modified(start + Duration::from_secs(60 * minutes)).expect("changes");
        files.push((name, new));
    }
    let left = || -> Vec<&str> {
        let names = stored(&workspace);
        files.iter().filter(|(_, file)| names.contains(file)).map(|(name, _)| *name).collect()
    };
    // They fill it up exactly, and nothing makes it no fuller.
    repository.keep_prepared_shape("nothing", b"");
    assert_eq!(left(), ["c", "a", "d", "b"]);
    repository.keep_prepared_shape("small", b"form");
    assert_eq!(left(), ["c", "d", "b"]);
    repository.keep_prepared_shape("large", &vec![0; 126 * 1024 * 1024]);
    assert_eq!(left(), ["c", "d"]);
    for name in ["nothing", "small", "large"] {
        assert!(repository.read_prepared_shape(name).is_some(), "{name}");
    }
    assert!(stored(&workspace).contains("mine.txt"));
}
