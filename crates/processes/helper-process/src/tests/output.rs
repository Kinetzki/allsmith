use std::{fs, path::Path};

use crate::{last_lines, private_folders, without_folders};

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
