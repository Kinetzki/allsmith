use std::{fs, path::Path};

use crate::{
    folder::{JobFolder, remove_abandoned},
    output::{last_lines, private_folders, without_folders},
};

#[test]
fn t_router_02_only_abandoned_folders_of_the_router_are_removed() {
    let place = tempfile::tempdir().unwrap();
    let names = ["allsmith-router-gone", "allsmith-router-new", "allsmith-other", "router"];
    for name in names {
        fs::create_dir_all(place.path().join(name).join("settings")).unwrap();
        fs::write(place.path().join(name).join("board.dsn"), "board").unwrap();
    }
    // One without this file is just being made.
    fs::write(place.path().join("allsmith-router-gone/in-use"), "").unwrap();
    fs::write(place.path().join("allsmith-router-file"), "").unwrap();
    let used = JobFolder::new(place.path()).unwrap();
    remove_abandoned(place.path());
    let is_there = |name: &str| place.path().join(name).exists();
    assert!(!is_there(names[0]));
    assert!(names[1..].iter().all(|name| is_there(name)) && is_there("allsmith-router-file"));
    let path = used.path().to_owned();
    assert!(path.exists());
    drop(used);
    assert!(!path.exists());
}

#[test]
fn the_log_does_not_tell_who_the_user_is() {
    let used = [r"C:\Users\Jo Doe\Temp\allsmith-router-1", r"D:\Apps"];
    let folders = private_folders(used.into_iter().map(Path::new));
    let folders: Vec<_> = folders.into_iter().chain([r"C:\Users\Jo Doe".into()]).collect();
    for (line, expected) in [
        (r"Saving 'C:\Users\Jo Doe\Temp\allsmith-router-1\result.ses'", r"Saving '...\result.ses'"),
        (r"c:\users\JO DOE\temp\ALLSMITH-router-1", "..."),
        ("file:///C:/Users/Jo Doe/other.txt", "file:///.../other.txt"),
        (r#"{"path":"C:\\Users\\Jo Doe\\a"}"#, r#"{"path":"...\\a"}"#),
        (r"D:\Apps\router.exe: µ (C:\Users\Jo Doe)", r"...\router.exe: µ (...)"),
    ] {
        assert_eq!(without_folders(line, &folders), expected);
    }
}

#[test]
fn only_whole_lines_of_a_long_log_are_kept() {
    let place = tempfile::tempdir().unwrap();
    let log = place.path().join("log.txt");
    fs::write(&log, "one\ntwo\nthree\n").unwrap();
    for (limit, expected) in
        [(100, "one\ntwo\nthree\n"), (14, "one\ntwo\nthree\n"), (12, "two\nthree\n"), (7, "three\n"), (3, "")]
    {
        assert_eq!(last_lines(&log, limit).unwrap(), expected, "{limit}");
    }
}
