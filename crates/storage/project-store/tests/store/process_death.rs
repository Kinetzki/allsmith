//! Kills real processes, unlike the unit tests that stop the disk operations.

use std::{
    env,
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    thread,
    time::Duration,
};

use allsmith_project_store::{FolderRepository, ProjectFiles, ProjectRepository, StoreError};

use crate::support::{ASSEMBLY, DRAWING, OTHER_PART, PART, Workspace};

const FOLDER_VARIABLE: &str = "ALLSMITH_STORE_TEST_FOLDER";

/// Every file names its generation, and each second generation has other files.
fn generation(number: u32) -> ProjectFiles {
    let documents = if number.is_multiple_of(2) { [PART, OTHER_PART] } else { [PART, DRAWING] };
    ["project.json", ASSEMBLY].iter().chain(&documents).map(|path| ((*path).to_owned(), number.to_string())).collect()
}

#[test]
#[ignore = "not a test: the process that the other tests in this file start and kill"]
fn victim() {
    let Some(folder) = env::var_os(FOLDER_VARIABLE) else { return };
    let repository = FolderRepository::open(Path::new(&folder)).expect("opens");
    let first: u32 = match repository.load().expect("loads") {
        Some(files) => files["project.json"].parse().expect("a number"),
        None => 0,
    };
    for number in first + 1..=u32::MAX {
        repository.append_journal(&number.to_string()).expect("journals");
        repository.save(&generation(number)).expect("saves");
        println!("saved");
    }
}

/// Returns once the process has saved the project.
fn start_victim(folder: &Path) -> Child {
    let mut child = Command::new(env::current_exe().expect("own path"))
        .args(["--exact", "process_death::victim", "--ignored", "--nocapture"])
        .env(FOLDER_VARIABLE, folder)
        .stdout(Stdio::piped())
        .spawn()
        .expect("starts");
    let output = BufReader::new(child.stdout.take().expect("piped"));
    let mut lines = output.lines();
    assert!(lines.any(|line| line.expect("text").contains("saved")), "the process ended early");
    // Keeps reading, or the pipe fills up and stops the process.
    thread::spawn(move || lines.for_each(drop));
    child
}

#[test]
#[ignore = "slow"]
fn t_store_02_a_process_killed_while_saving_leaves_one_whole_generation() {
    let workspace = Workspace::new();
    for round in 0..25_u64 {
        let mut child = start_victim(&workspace.project);
        thread::sleep(Duration::from_millis(round * 7 % 40));
        child.kill().expect("kills");
        child.wait().expect("ends");

        let repository = workspace.open();
        let files = repository.load().expect("loads").expect("a project");
        let number = files["project.json"].parse().expect("a number");
        assert_eq!(files, generation(number), "round {round}");
        let journal = repository.read_journal().expect("reads");
        assert!(journal.is_empty() || journal == [(number + 1).to_string()], "round {round}: {journal:?}");
    }
}

#[test]
fn t_store_05_the_lock_of_a_killed_process_is_taken_over() {
    let workspace = Workspace::new();
    let mut child = start_victim(&workspace.project);
    assert!(matches!(FolderRepository::open(&workspace.project), Err(StoreError::Locked)));
    child.kill().expect("kills");
    child.wait().expect("ends");
    workspace.open();
}
