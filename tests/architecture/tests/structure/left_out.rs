//! What `cargo test` leaves out unless it is asked for everything.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// How a reason has to begin. "Flaky" or "broken" is none: such a test is repaired or deleted.
const REASONS: [&str; 4] = ["slow", "needs ", "not a test: ", "pending: T-"];

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("the folder can be read") {
        let path = entry.expect("the folder can be read").path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|kind| kind == "rs") {
            found.push(path);
        }
    }
}

/// What is wrong with a line of source text, if it leaves out a test.
fn complaint(line: &str) -> Option<&'static str> {
    let mark = line.trim_start().strip_prefix("#[ignore")?;
    let Some(reason) = mark.strip_prefix(" = \"") else { return Some("says no reason") };
    let is_known = REASONS.iter().any(|known| reason.starts_with(known));
    (!is_known).then_some("has a reason that is none of the agreed ones")
}

#[test]
fn t_arch_03_a_test_that_is_left_out_says_why() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = Vec::new();
    for folder in ["crates", "tests", "apps/desktop/src-tauri/src", "apps/desktop/src-tauri/tests"] {
        sources(&root.join(folder), &mut files);
    }
    assert!(files.len() > 1_000, "only {} source files were found", files.len());
    let mut wrong = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).expect("sources are text");
        // Going through the lines of every file takes seconds.
        if !text.contains("#[ignore") {
            continue;
        }
        let lines = text.lines().enumerate();
        let found = lines.filter_map(|(index, line)| Some((index + 1, complaint(line)?)));
        wrong.extend(found.map(|(line, complaint)| format!("{}:{line} {complaint}", file.display())));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn only_agreed_reasons_count() {
    for line in
        ["#[ignore = \"slow\"]", "    #[ignore = \"needs KiCad 10\"]", "#[ignore = \"pending: T-DOC-01\"]", "#[test]"]
    {
        assert_eq!(complaint(line), None, "{line}");
    }
    for line in ["#[ignore]", "#[ignore = \"flaky\"]", "#[ignore = \"pending\"]"] {
        assert!(complaint(line).is_some(), "{line}");
    }
}
