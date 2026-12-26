//! What agents learn about the program around the project.

use allsmith_agent_tools::{AgentTools, ToolDispatcher};
use allsmith_routing_jobs::testing::endless;
use allsmith_session::HostMode;
use allsmith_simulator_client::testing::FakeSimulator;
use serde_json::{Value, json};

use crate::{
    electronics::{TwoResistors, place, two_resistors},
    support::{Bench, PlayedHost, no_router},
};

fn entry(number: usize, level: &str, message: &str) -> String {
    let (minutes, seconds) = (number / 60, number % 60);
    format!("2026-12-27T10:{minutes:02}:{seconds:02}.000001Z {level:>5} allsmith_session: {message}\n")
}

fn with_logs(current: Option<String>, previous: Option<String>) -> Bench {
    let bench = Bench::new();
    *bench.host.logs.lock().unwrap() = [current, previous];
    bench
}

fn log(bench: &Bench, arguments: Value) -> Value {
    bench.call("get_log", arguments).unwrap()
}

/// The last word of each entry.
fn words(reply: &Value) -> Vec<&str> {
    let entries = reply["entries"].as_array().unwrap().iter();
    entries.map(|entry| entry.as_str().unwrap().split_whitespace().last().unwrap()).collect()
}

#[test]
fn t_tools_27_the_latest_entries_come_with_the_oldest_first() {
    let cut_off = "the end of an entry that began earlier\n".to_owned();
    let text = cut_off
        + &(0..700).map(|number| entry(number, "INFO", &format!("{} n{number}", "x".repeat(60)))).collect::<String>();
    let bench = with_logs(Some(text), None);
    let usual = log(&bench, json!({}));
    let numbers = |range: std::ops::Range<usize>| range.map(|number| format!("n{number}")).collect::<Vec<_>>();
    assert_eq!((words(&usual), &usual["total"]), (numbers(600..700).iter().map(String::as_str).collect(), &json!(700)));
    assert_eq!(usual["next_skip"], 100);
    let earlier = log(&bench, json!({ "entries": 5, "skip": 100 }));
    assert_eq!(words(&earlier), ["n595", "n596", "n597", "n598", "n599"]);
    let first = log(&bench, json!({ "entries": 5, "skip": 698 }));
    assert_eq!((words(&first), first.get("next_skip")), (vec!["n0", "n1"], None));
    assert_eq!(log(&bench, json!({ "skip": 5_000 }))["entries"], json!([]));

    let most = log(&bench, json!({ "entries": 500 }));
    let shown = words(&most).len();
    assert!(most.to_string().len() < 45_000 && (200..500).contains(&shown), "{shown} entries");
    assert_eq!((most["next_skip"].as_u64(), words(&most)[shown - 1]), (Some(shown as u64), "n699"));
}

#[test]
fn t_tools_27_warnings_and_the_run_before_are_found_apart_and_lines_stay_together() {
    let several = entry(2, "ERROR", "the build failed:\n  first cause\n  second");
    let current = entry(1, "INFO", "fine") + &several + &entry(3, "WARN", "slow") + &entry(4, "INFO", "says WARN");
    let bench = with_logs(Some(current), Some(entry(9, "ERROR", "crashed")));
    let trouble = log(&bench, json!({ "only_warnings": true }));
    assert_eq!((words(&trouble), &trouble["total"]), (vec!["second", "slow"], &json!(2)));
    assert!(trouble["entries"][0].as_str().unwrap().contains("failed:\n  first cause\n"), "{trouble}");
    assert_eq!(log(&bench, json!({}))["total"], 4);
    assert_eq!(words(&log(&bench, json!({ "previous_run": true }))), ["crashed"]);
}

#[test]
fn t_tools_27_no_path_outside_the_project_is_shown() {
    let inside = format!(r"file={}\parts\a.json", PlayedHost::FOLDER);
    let text = entry(1, "WARN", r"cause=C:\Users\Jo Doe\keys\a.txt") + &entry(2, "WARN", &inside);
    let shown = log(&with_logs(Some(text), None), json!({}));
    assert_eq!(words(&shown), ["cause=<path>", r"file=<project>\parts\a.json"]);
}

#[test]
fn t_tools_27_a_long_entry_is_cut_and_a_missing_log_is_no_empty_one() {
    let bench = with_logs(Some(entry(1, "INFO", &"ü".repeat(9_000)) + &entry(2, "INFO", "next")), None);
    let shown = log(&bench, json!({}));
    let first = shown["entries"][0].as_str().unwrap();
    assert!(first.ends_with(" …") && first.chars().count() < 2_100 && words(&shown).len() == 2);
    for (arguments, code) in [
        (json!({ "previous_run": true }), "NOT_FOUND"),
        (json!({ "entries": 0 }), "INVALID_ARGS"),
        (json!({ "entries": 501 }), "INVALID_ARGS"),
        (json!({ "skip": -1 }), "INVALID_ARGS"),
    ] {
        assert_eq!(bench.call("get_log", arguments.clone()).unwrap_err().code, code, "{arguments}");
    }
    *bench.host.is_log_locked.lock().unwrap() = true;
    let refused = bench.call("get_log", json!({})).unwrap_err();
    assert_eq!(refused.code, "LOG_UNAVAILABLE");
    assert!(!refused.message.contains("Jo Doe"), "{refused}");
}

#[test]
fn t_tools_28_the_app_and_a_server_say_what_they_are_and_what_is_unsaved() {
    for (mode, name, is_unsaved) in [(HostMode::App, "app", true), (HostMode::Headless, "server", false)] {
        let bench = Bench::hosted_by(mode);
        let info = || bench.call("app_info", json!({})).unwrap();
        let fresh = info();
        assert_eq!((&fresh["runs_in"], &fresh["folder"]), (&json!(name), &json!(PlayedHost::FOLDER)));
        assert_eq!((&fresh["unsaved_changes"], &fresh["recovery"]), (&json!(false), &json!("none")));
        assert_eq!((&fresh["router"], &fresh["protected_from_crash"]), (&Value::Null, &json!(true)));
        bench.change("add_part", json!({ "name": "Plate" }));
        let changed = info();
        assert_eq!((&changed["unsaved_changes"], &changed["revision"]), (&json!(is_unsaved), &json!(bench.revision())));
    }
}

#[test]
fn t_tools_28_work_that_a_crash_would_lose_or_has_left_is_told() {
    let bench = Bench::new();
    bench.repository.fail_journal(true);
    bench.change("add_part", json!({ "name": "Plate" }));
    assert_eq!(bench.call("app_info", json!({})).unwrap()["protected_from_crash"], false);
    bench.repository.fail_journal(false);
    bench.change("add_part", json!({ "name": "Lid" }));
    let restarted =
        |bench: &Bench| Bench::on(bench.repository.clone(), HostMode::App, no_router(), FakeSimulator::at_rest(&[]));
    let after = restarted(&bench);
    assert_eq!(after.call("app_info", json!({})).unwrap()["recovery"], "available");
    bench.repository.damage_journal();
    assert_eq!(restarted(&bench).call("app_info", json!({})).unwrap()["recovery"], "damaged");
}

#[test]
fn t_tools_28_the_job_of_the_router_is_shown_whoever_started_it() {
    let bench = Bench::routed_by(endless("(wire (path L1 2000 -141750 0 -58250 0))"));
    let TwoResistors { board, .. } = two_resistors(&bench);
    bench.change(
        "edit_board",
        json!({ "board": board, "edits": [place("R1", [10.0, 15.0]), place("R2", [20.0, 15.0])] }),
    );
    let job = bench.change("route_board", json!({ "board": board, "wait_seconds": 0 }))["job"].clone();
    let router = || bench.call("app_info", json!({})).unwrap()["router"].take();
    let running = router();
    assert_eq!((&running["job"], &running["board"], &running["state"]), (&job, &board, &json!("running")));
    assert_eq!((&running["actor"], &running["unplaced"]), (&json!("agent"), &json!([])));
    bench.call("route_board", json!({ "job": job, "stop": true })).unwrap();
    assert_ne!(router()["state"], "running");
}

#[test]
fn a_program_that_offers_nothing_around_the_project_says_so() {
    let bench = Bench::new();
    let (session, jobs, renderer) = (bench.session.clone(), bench.jobs.clone(), bench.renderer.clone());
    let bare = AgentTools::new(session, jobs, bench.simulations.clone(), renderer);
    for tool in ["app_info", "get_log", "render_app"] {
        assert_eq!(bare.dispatch(tool, json!({})).unwrap_err().code, "NOT_IN_APP", "{tool}");
    }
}
