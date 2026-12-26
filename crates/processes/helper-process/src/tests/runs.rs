//! T-HELPER-01: a run from its folder to its result.

use std::{env, fs, path::Path, process::Command, time::Duration};

use crate::{Ending, Folder, Limits, Process, Stop, read_limited};

const LONG: Duration = Duration::from_secs(30);

/// Runs these words in the command line of Windows, which works in this folder.
fn run(folder: &Path, words: &str) -> Ending {
    let shell = Path::new(&env::var_os("SystemRoot").unwrap()).join(r"System32\cmd.exe");
    let mut command = Command::new(shell);
    command.current_dir(folder).args(["/d", "/c", words]);
    Process::start(&mut command, Limits::default()).unwrap().wait(LONG, &Stop::default()).unwrap()
}

#[test]
fn t_helper_01_a_run_gives_its_exit_code_and_its_files_and_nothing_remains() {
    let place = tempfile::tempdir().unwrap();
    for code in [0, 1] {
        let folder = Folder::new(place.path(), "helper").unwrap();
        let ending = run(folder.path(), &format!("<nul set /p =12345>result.txt& exit {code}"));
        let Ending::Exited(status) = ending else { panic!("it did not end by itself") };
        assert_eq!(status.code(), Some(code));
        let result = folder.file("result.txt");
        assert_eq!(read_limited(&result, 5).unwrap().as_deref(), Some(b"12345".as_slice()));
        assert_eq!(read_limited(&result, 4).unwrap(), None, "too large");
        drop(folder);
        assert_eq!(fs::read_dir(place.path()).unwrap().count(), 0);
    }
}
