//! While the router works.

use std::{
    collections::BTreeSet,
    sync::{Arc, Barrier},
    thread,
    time::{Duration, Instant},
};

use allsmith_doc_model::{Command, PartId};
use allsmith_electronics_model::{
    BoardEdit, BoardOutline, CopperLayer, Point,
    testing::{Sample, track},
};
use allsmith_ids::JobId;
use allsmith_session::{Actor, ErrorCode};

use super::bench::{Bench, FIRST_HALF, OTHER_NET, SECOND_HALF, SOON, round, until_stopped};
use crate::{JobState, RouteRequest};

#[test]
fn t_route_01_the_board_waits_while_everything_else_goes_on() {
    let bench = Bench::new(|call, stop| match call.last {
        None => Ok(round(&[FIRST_HALF], &[], 3)),
        Some(_) => until_stopped(stop),
    });
    let report = bench.start();
    assert_eq!((report.state, report.rounds, report.open_connections), (JobState::Running, 0, 4));

    let edits = vec![BoardEdit::Lay {
        tracks: track("A", CopperLayer::BACK, &[Point::um(5_000, 5_000), Point::um(9_000, 5_000)])
            .into_iter()
            .map(Arc::unwrap_or_clone)
            .collect(),
        vias: Vec::new(),
    }];
    let track = bench.user(vec![Command::EditBoard { board: bench.board, edits }]);
    assert_eq!(track.unwrap_err().code, ErrorCode::BoardBusy);
    let second = bench.jobs.start(bench.request()).unwrap_err();
    assert_eq!((second.code, second.details), (ErrorCode::RouterBusy, serde_json::json!({ "job": report.job })));
    bench.user(vec![Command::AddPart { id: PartId::new(), name: "Lid".into() }]).unwrap();

    bench.jobs.stop(report.job).unwrap();
    bench.jobs.wait(report.job, SOON).unwrap();
    let heard = bench.heard();
    let told: Vec<_> = heard.iter().map(|report| (report.rounds, report.open_connections)).collect();
    assert_eq!(told, [(1, 3), (1, 3), (1, 3)], "a round, the result on its way, and the end: {heard:?}");
    assert_eq!(heard[0].state, JobState::Running);
    assert_eq!(heard[1].state, JobState::Applying);
    bench.jobs.start(bench.request()).expect("the board is free again");
}

#[test]
fn t_route_01_each_round_goes_on_from_the_last_one() {
    let bench = Bench::new(|call, _| {
        Ok(match call.last.as_deref() {
            None => round(&[FIRST_HALF], &[], 3),
            Some(last) if !last.windows(OTHER_NET.len()).any(|part| part == OTHER_NET.as_bytes()) => {
                round(&[FIRST_HALF], &[OTHER_NET], 1)
            }
            Some(_) => round(&[FIRST_HALF, SECOND_HALF], &[OTHER_NET], 0),
        })
    });
    let end = bench.route();
    assert_eq!((end.rounds, end.open_connections), (3, 0));
    let calls = bench.router.calls();
    assert!(calls.iter().all(|call| call.time == Duration::from_secs(20) && call.board == calls[0].board));
    assert_eq!(calls[0].limits.copper_to_hole, 250_000);
    assert!(calls[0].last.is_none() && calls[1].last.is_some());
}

#[test]
fn t_route_06_a_board_that_cannot_be_routed_is_refused_at_once() {
    let single = Sample::new().with("R", &["R1", "R2"]).connect("A", &[("R1", "1")]);
    let done = Bench::with(single, |_| {}, |_, _| panic!("there is nothing to do"));
    assert_eq!(done.jobs.start(done.request()).unwrap_err().code, ErrorCode::NothingToRoute);

    let pair = || Sample::new().with("R", &["R1", "R2"]).connect("A", &[("R1", "1"), ("R2", "1")]);
    let bare = Bench::with(pair(), |board| board.outline = BoardOutline::None, |_, _| panic!("there is no board"));
    assert_eq!(bare.jobs.start(bare.request()).unwrap_err().code, ErrorCode::NoOutline);

    let beside = Bench::with(pair(), |board| drop(board.placements.pop()), |_, _| panic!("only one has a place"));
    let error = beside.jobs.start(beside.request()).unwrap_err();
    assert_eq!((error.code, error.details), (ErrorCode::NothingToRoute, serde_json::json!({ "unplaced": ["R2"] })));

    for bench in [done, bare, beside] {
        assert_eq!(bench.jobs.report(), None);
        bench.session.reserve(Actor::User, None, bench.board).expect("the board is free");
    }
}

#[test]
fn t_route_01_only_the_chosen_nets_are_routed() {
    let bench = Bench::new(|_, _| Ok(round(&[OTHER_NET], &[], 0)));
    let nets = Some(BTreeSet::from(["B".into()]));
    let report = bench.jobs.start(RouteRequest { nets, ..bench.request() }).unwrap();
    assert_eq!(report.open_connections, 2);
    let end = bench.jobs.wait(report.job, SOON).unwrap();
    assert_eq!(end.open_connections, 0, "`B` is done, and `A` was not asked for: {end:?}");

    let nets = Some(BTreeSet::from(["B".into(), "SDA".into()]));
    let error = bench.jobs.start(RouteRequest { nets, ..bench.request() }).unwrap_err();
    assert_eq!(error.code, ErrorCode::NotFound);
}

#[test]
fn t_route_07_the_start_carries_a_revision_and_the_result_does_not() {
    let started = Arc::new(Barrier::new(2));
    let own = Arc::clone(&started);
    let bench = Bench::new(move |_, _| {
        own.wait();
        own.wait();
        Ok(round(&[FIRST_HALF, SECOND_HALF], &[OTHER_NET], 0))
    });
    let old = bench.request();
    bench.user(vec![Command::AddPart { id: PartId::new(), name: "Lid".into() }]).unwrap();
    assert_eq!(bench.jobs.start(old).unwrap_err().code, ErrorCode::StaleRevision);
    let missing = RouteRequest { base_revision: None, ..bench.request() };
    assert_eq!(bench.jobs.start(missing).unwrap_err().code, ErrorCode::InvalidArgs);

    let job = bench.start().job;
    started.wait();
    bench.user(vec![Command::AddPart { id: PartId::new(), name: "Base".into() }]).unwrap();
    started.wait();
    let end = bench.jobs.wait(job, SOON).unwrap();
    let revision = bench.session.snapshot().revision;
    assert!(matches!(end.state, JobState::Done { revision: done, .. } if done == revision), "{end:?}");

    thread::sleep(Duration::from_millis(10));
    assert_eq!(bench.jobs.wait(job, SOON).unwrap(), end, "it can still be read after the job has ended");
    assert_eq!(bench.jobs.report(), Some(end));
    let unknown = bench.jobs.wait(JobId::new(), SOON).unwrap_err();
    assert_eq!(unknown.code, ErrorCode::NotFound);
}

#[test]
fn t_tools_11_waiting_ends_after_the_given_time() {
    let bench = Bench::new(|_, stop| until_stopped(stop));
    let job = bench.start().job;
    let start = Instant::now();
    let report = bench.jobs.wait(job, Duration::from_millis(50)).unwrap();
    assert_eq!(report.state, JobState::Running);
    assert!(start.elapsed() < Duration::from_secs(5));
}
