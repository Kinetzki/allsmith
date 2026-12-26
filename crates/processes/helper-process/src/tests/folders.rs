use std::{fs, time::Duration};

use crate::{
    Ending, Folder, Limits, Process, Stop, remove_abandoned,
    tests::played::{REPORT, played},
};

#[test]
fn t_helper_05_the_next_start_removes_what_a_crash_left_behind() {
    let place = tempfile::tempdir().unwrap();
    let abandoned = place.path().join("allsmith-helper-gone");
    fs::create_dir_all(abandoned.join("settings")).unwrap();
    for name in ["in-use", "result.txt"] {
        fs::write(abandoned.join(name), "").unwrap();
    }
    let used = Folder::new(place.path(), "helper").unwrap();
    remove_abandoned(place.path(), "helper");
    assert!(!abandoned.exists() && used.path().exists());
}

#[test]
fn t_helper_05_a_helper_sees_only_the_environment_it_was_given_and_has_no_window() {
    let place = tempfile::tempdir().unwrap();
    let mut process = Process::start(&mut played(place.path(), "reports"), Limits::default()).unwrap();
    let Ending::Exited(status) = process.wait(Duration::from_secs(30), &Stop::default()).unwrap() else {
        panic!("it did not end by itself")
    };
    assert!(status.success());
    let report = fs::read_to_string(place.path().join(REPORT)).unwrap();
    assert_eq!(report, r#"["ALLSMITH_TEST_PART", "SystemRoot"] false"#);
}
