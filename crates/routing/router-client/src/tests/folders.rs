use std::fs;

use allsmith_helper_process::{Folder, remove_abandoned};

use crate::program::HELPER;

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
    let used = Folder::new(place.path(), HELPER).unwrap();
    remove_abandoned(place.path(), HELPER);
    let is_there = |name: &str| place.path().join(name).exists();
    assert!(!is_there(names[0]));
    assert!(names[1..].iter().all(|name| is_there(name)) && is_there("allsmith-router-file"));
    let path = used.path().to_owned();
    assert!(path.exists());
    drop(used);
    assert!(!path.exists());
}
