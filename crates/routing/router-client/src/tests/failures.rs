//! T-ROUTER-03: programs that do not do what they should.

use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

use crate::{
    Router, RouterError, Stop,
    program::GRACE,
    tests::support::{Bench, HANGS, REPORTS, TASK},
};

fn reason(lines: &[&str]) -> String {
    let bench = Bench::new(lines);
    let round = bench.router().round(&TASK, None, Duration::from_secs(5), &Stop::default());
    assert_eq!(bench.folders(), Vec::<PathBuf>::new(), "nothing stays after a failure");
    match round {
        Err(RouterError::Failed { reason }) => reason,
        other => panic!("{other:?}"),
    }
}

#[test]
fn t_router_03_a_round_that_brings_nothing_usable_fails_with_a_reason() {
    let result = "@echo laid>result.ses";
    let cases = [
        ("exit code", vec![result, REPORTS, "@exit 3"], "it ended with exit code 3"),
        ("crash", vec![result, REPORTS, "@exit -1073741819"], "it crashed with exit code 0xC0000005"),
        ("no result", vec![REPORTS], "it ended without a result"),
        ("empty result", vec!["@type nul>result.ses", REPORTS], "its result is empty"),
        (
            "too large",
            vec!["@%SystemRoot%\\System32\\fsutil.exe file createnew result.ses 50000001 >nul", REPORTS],
            "its result is larger than 50 MB",
        ),
        ("no report", vec![result], "it ended without a report"),
        (
            "another version that calls the number something else",
            vec![result, "@echo {\"board_statistics\":{\"connections\":{\"open\":3}}}>report.json"],
            "its report does not say how many connections are open",
        ),
        ("a page", vec![result, "@echo hello>report.json"], "its report does not say how many connections are open"),
    ];
    for (name, lines, expected) in cases {
        assert_eq!(reason(&lines), expected, "{name}");
    }
}

#[test]
fn t_router_03_a_program_that_cannot_start_says_what_to_do() {
    let java = "Java does not find its files; move allsmith to a folder whose path has only letters of this computer's \
                language, or choose another folder when installing";
    for (line, expected) in [
        ("", "its files are missing; reinstall allsmith"),
        ("@exit -1073741515", "a library is missing; reinstall allsmith"),
        ("@exit 2", java),
    ] {
        let bench = Bench::new(&[line]);
        if line.is_empty() {
            fs::remove_file(&bench.program).unwrap();
        }
        let round = bench.router().round(&TASK, None, Duration::from_secs(5), &Stop::default());
        assert_eq!(round, Err(RouterError::Unavailable { reason: expected.into() }));
        assert_eq!(bench.folders(), Vec::<PathBuf>::new());
    }
}

#[test]
#[ignore = "slow"]
fn t_router_03_a_round_far_over_its_time_is_ended() {
    let bench = Bench::new(&[HANGS]);
    let (start, time) = (Instant::now(), Duration::from_millis(500));
    let round = bench.router().round(&TASK, None, time, &Stop::default());
    assert_eq!(round, Err(RouterError::Failed { reason: "it did not end in time".into() }));
    let taken = start.elapsed();
    assert!(taken >= time + GRACE && taken < time + GRACE + Duration::from_secs(2), "{taken:?}");
    assert_eq!(bench.folders(), Vec::<PathBuf>::new());
}
