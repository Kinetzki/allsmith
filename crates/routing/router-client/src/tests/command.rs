//! What the router is started with.

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use crate::{
    Round, Router, RouterError, RouterProgram, Stop,
    installation::Installation,
    tests::support::{Bench, REPORTS, TASK},
};

/// What a program writes that gives this back as its result.
fn written_by(line: &str, last: Option<&[u8]>, time: Duration) -> String {
    let bench = Bench::new(&[line, REPORTS]);
    let round = bench.router().round(&TASK, last, time, &Stop::default()).unwrap();
    String::from_utf8(round.result).unwrap()
}

#[test]
fn t_router_01_a_round_gives_back_the_result_and_what_is_open() {
    let bench = Bench::new(&["@echo laid>result.ses", REPORTS]);
    let round = bench.router().round(&TASK, None, Duration::from_secs(5), &Stop::default());
    assert_eq!(round, Ok(Round { result: b"laid\r\n".into(), open: 3, passes: 2 }));
    assert_eq!(bench.folders(), Vec::<PathBuf>::new());
}

#[test]
fn t_router_01_only_the_first_round_prepares_the_pins() {
    let line = "@echo %*>result.ses";
    let first = written_by(line, None, Duration::from_secs(20));
    let later = written_by(line, Some(b"last"), Duration::from_millis(61_001));
    for arguments in [&first, &later] {
        for expected in [
            "--gui.enabled=false",
            "--api_server.enabled=false",
            "--mcp_server.enabled=false",
            "--mcp_server.stdio=false",
            "--usage_and_diagnostic_data.disable_analytics=true",
            "-Dhttp.proxyHost=127.0.0.1",
            "-Dhttps.proxyHost=127.0.0.1",
            "-Dhttps.proxyPort=9",
            "--router.hole_clearance_um=250",
            "--router.hole_to_hole_um=250.5",
            "--router.copper_to_edge_clearance_um=250",
        ] {
            assert!(arguments.replace('"', "").split_ascii_whitespace().any(|word| word == expected), "{expected}");
        }
    }
    assert!(first.contains("board.dsn+rules.kicad_pro") && !first.contains("last.ses"), "{first}");
    assert!(first.contains("job_timeout=00:00:20") && !first.contains("fanout"), "{first}");
    assert!(later.contains("board.dsn+rules.kicad_pro+last.ses"), "{later}");
    assert!(later.contains("job_timeout=00:01:02") && later.contains("--router.fanout.enabled=false"), "{later}");
}

/// Java only heeds its own options before the name of a program, and the program's only after it.
#[test]
fn t_router_01_java_gets_its_options_before_those_of_the_router() {
    let bench = Bench::new(&["@echo %*>result.ses", REPORTS]);
    let folder = bench.place.path().join("router");
    let archive = folder.join("freerouting.jar");
    // As the path of a program that was started like that.
    let mut installed = Installation::beside(Path::new(&format!(r"\\?\{}", bench.program.display())));
    assert_eq!(installed.program, folder.join("runtime/bin/java.exe"));
    installed.program = bench.program.clone();
    let router = RouterProgram::working_in(installed, bench.place.path().to_owned());
    let round = || router.round(&TASK, None, Duration::from_secs(5), &Stop::default());
    let reason = "its files are missing; reinstall allsmith".to_owned();
    assert_eq!(round(), Err(RouterError::Unavailable { reason }));

    fs::create_dir(&folder).unwrap();
    fs::write(&archive, "").unwrap();
    let line = String::from_utf8(round().unwrap().result).unwrap().replace('"', "");
    let position = |word: &str| line.find(word).unwrap_or_else(|| panic!("{word} in {line}"));
    let program = format!(" -cp {} app.freerouting.cli.FreeroutingCli --", archive.display());
    let words = ["-Dhttps.proxyPort=9", "-Djava.awt.headless=true", &program, "--gui.enabled=false"];
    assert!(words.map(position).is_sorted(), "{line}");
}

#[test]
fn t_router_01_the_router_finds_the_board_its_rules_and_the_last_result() {
    let line = "@copy /b board.dsn+last.ses+rules.kicad_pro result.ses >nul";
    let files = written_by(line, Some(b"(session last)"), Duration::from_secs(5));
    let rules = r#"{"board":{"design_settings":{"rules":{"min_track_width":0.12}}}}"#;
    assert_eq!(files, format!("(pcb board)(session last){rules}"));
}

/// The router takes settings from the environment, too, and it has no business with anything else there.
#[test]
fn t_router_04_the_environment_has_only_what_the_router_needs() {
    let own = ["SYSTEMROOT", "TEMP", "TMP"];
    // These come from the command processor that stands in for the router here.
    let of_stand_in = ["COMSPEC", "PATHEXT", "PROMPT", "PATH"];
    let variables = written_by("@set>result.ses", None, Duration::from_secs(5));
    let names: Vec<String> = variables.lines().map(|line| line.split('=').next().unwrap().to_uppercase()).collect();
    assert!(own.iter().all(|name| names.iter().any(|known| known == name)), "{names:?}");
    for name in names {
        assert!(own.contains(&&*name) || of_stand_in.contains(&&*name), "{name}");
    }
}
