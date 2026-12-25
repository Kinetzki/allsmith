//! The automatic router, as an agent uses it.

use std::time::{Duration, Instant};

use allsmith_agent_tools::{CancelFlag, ToolDispatcher, ToolOutput};
use allsmith_router_client::{RouterError, testing::FakeRouter};
use allsmith_routing_jobs::testing::{endless, round};
use allsmith_session::Actor;
use serde_json::{Value, json};

use crate::{
    electronics::{TwoResistors, two_resistors},
    support::Bench,
};

/// Straight from R1.2 to R2.1, counted from the middle of the board.
const TRACK: &str = "(wire (path L1 2000 -141750 0 -58250 0))";

/// The two resistors, 10 mm apart, and their board.
fn placed(router: FakeRouter) -> (Bench, Value) {
    let bench = Bench::routed_by(router);
    let TwoResistors { board, .. } = two_resistors(&bench);
    let place = |reference: &str, x: i32| json!({ "type": "place", "component": reference, "at": [x, 15] });
    bench.change("edit_board", json!({ "board": board, "edits": [place("R1", 10), place("R2", 20)] }));
    (bench, board)
}

#[test]
fn t_tools_11_t_seam_44_a_board_is_routed_in_one_call() {
    let (bench, board) = placed(FakeRouter::new(|_, _| Ok(round(&[("N1", &[TRACK])], 0))));
    let stale = json!({ "board": board, "base_revision": bench.revision() - 1 });
    assert_eq!(bench.call("route_board", stale).unwrap_err().code, "STALE_REVISION");
    assert_eq!(bench.call("route_board", json!({ "board": board })).unwrap_err().code, "INVALID_ARGS");

    let done = bench.change("route_board", json!({ "board": board, "nets": ["MID"] }));
    assert_eq!((&done["state"], &done["tracks"], &done["open_connections"]), (&json!("done"), &json!(1), &json!(0)));
    assert_eq!(
        (&done["revision"], &done["left_out"], &done["unplaced"]),
        (&json!(bench.revision()), &json!(0), &json!([]))
    );
    let step = bench.snapshot().undo.clone().unwrap();
    assert_eq!((step.label.as_str(), step.actor), ("Route board", Actor::Agent));

    let nothing = bench.refused("route_board", json!({ "board": board }));
    assert_eq!(nothing.code, "NOTHING_TO_ROUTE");
    let unknown = bench.refused("route_board", json!({ "board": board, "nets": ["SDA"] }));
    assert_eq!(unknown.code, "NOT_FOUND");
}

#[test]
#[ignore = "slow"]
fn t_tools_11_t_seam_44_a_long_job_is_followed_and_stopped_by_its_name() {
    let (bench, board) = placed(endless(TRACK));
    let begun = Instant::now();
    let started = bench.change("route_board", json!({ "board": board, "wait_seconds": 0 }));
    assert_eq!(started["state"], "running");
    let job = started["job"].clone();
    let going_on = bench.call("route_board", json!({ "job": job, "wait_seconds": 1 })).unwrap();
    assert_eq!((&going_on["state"], &going_on["rounds"]), (&json!("running"), &json!(1)));
    assert!(begun.elapsed() < Duration::from_secs(10));

    let track = json!({ "type": "add_track", "net": "MID", "layer": "B.Cu", "points": [[5, 5], [9, 5]] });
    let busy = bench.refused("edit_board", json!({ "board": board, "edits": [track] }));
    assert!(busy.code == "BOARD_BUSY" && busy.message.contains("route_board"), "{busy}");
    let second = bench.refused("route_board", json!({ "board": board }));
    assert_eq!((second.code.as_str(), &second.details["job"]), ("ROUTER_BUSY", &job));
    bench.change("add_part", json!({ "name": "Lid" }));

    let cancel = CancelFlag::default();
    cancel.cancel();
    let waited = bench.tools.dispatch_cancellable("route_board", json!({ "job": job }), &cancel).unwrap();
    let ToolOutput::Json { value } = waited else { panic!("no picture was asked for") };
    assert_eq!(value["state"], "running", "only the waiting has ended");

    let stopped = bench.call("route_board", json!({ "job": job, "stop": true })).unwrap();
    assert_eq!((&stopped["state"], &stopped["tracks"]), (&json!("done"), &json!(1)));
    let again = bench.call("route_board", json!({ "job": job })).unwrap();
    assert_eq!(again, stopped, "the result can be read until the next job starts");
}

#[test]
fn t_tools_11_a_failure_says_that_nothing_was_changed() {
    let failing = FakeRouter::new(|_, _| Err(RouterError::Failed { reason: "it did not end in time".into() }));
    let (bench, board) = placed(failing);
    let error = bench.refused("route_board", json!({ "board": board }));
    assert_eq!(error.code, "ROUTER_FAILED");
    assert!(error.message.contains("did not end in time") && error.message.contains("Nothing was changed"), "{error}");
}

#[test]
fn t_tools_11_arguments_that_do_not_fit_together_are_refused() {
    let (bench, board) = placed(endless(TRACK));
    let job = "3f0c7a2e-2b57-4a7e-9d5c-0c8a5f0d6b11";
    let revision = bench.revision();
    let cases = [
        json!({}),
        json!({ "board": board, "base_revision": revision, "job": job }),
        json!({ "board": board, "base_revision": revision, "stop": true }),
        json!({ "job": job, "nets": ["MID"] }),
        json!({ "job": job, "wait_seconds": 41 }),
    ];
    for arguments in cases {
        let error = bench.call("route_board", arguments.clone()).unwrap_err();
        assert_eq!(error.code, "INVALID_ARGS", "{arguments}");
    }
    assert_eq!(bench.call("route_board", json!({ "job": job })).unwrap_err().code, "NOT_FOUND");
}

#[test]
fn t_tools_11_a_script_cannot_start_the_router() {
    let (bench, board) = placed(endless(TRACK));
    let code = format!("design.route_board({{ board: {board} }});");
    let error = bench.refused("run_script", json!({ "code": code }));
    assert!(error.code == "SCRIPT_ERROR", "{error}");
}
