//! What ends a job, and what is left of its work.

use std::{
    sync::atomic::{AtomicUsize, Ordering},
    thread,
    time::Duration,
};

use allsmith_router_client::RouterError;
use allsmith_session::{Actor, ErrorCode};

use super::bench::{Bench, FIRST_HALF, OTHER_NET, SECOND_HALF, SOON, round, until_stopped};
use crate::{JobState, RouteRequest};

fn failed() -> RouterError {
    RouterError::Failed { reason: "it crashed".into() }
}

#[test]
fn t_route_02_a_stop_keeps_the_last_finished_round_as_one_step() {
    for actor in [Actor::User, Actor::Agent] {
        let bench = Bench::new(|call, stop| match call.last {
            None => Ok(round(&[FIRST_HALF], &[], 3)),
            Some(_) => until_stopped(stop),
        });
        let before = bench.session.snapshot().project.clone();
        let job = bench.jobs.start(RouteRequest { actor, ..bench.request() }).unwrap().job;
        while bench.heard().is_empty() {
            thread::sleep(Duration::from_millis(5));
        }
        bench.jobs.stop(job).unwrap();
        let end = bench.jobs.wait(job, SOON).unwrap();
        let revision = bench.session.snapshot().revision;
        assert_eq!(end.state, JobState::Done { revision, tracks: 3, vias: 0, left_out: 0, failure: None });
        assert_eq!((end.open_connections, bench.laid()), (3, (3, 0)));

        let step = bench.session.snapshot().undo.clone().unwrap();
        assert_eq!((step.label.as_str(), step.actor), ("Route board", actor));
        bench.session.undo(Actor::User, None).unwrap();
        assert_eq!(bench.session.snapshot().project, before);
    }
}

#[test]
fn t_route_02_a_stop_in_the_first_round_changes_nothing() {
    let bench = Bench::new(|_, stop| until_stopped(stop));
    let before = bench.session.snapshot().project.clone();
    let job = bench.start().job;
    bench.jobs.stop(job).unwrap();
    let end = bench.jobs.wait(job, SOON).unwrap();
    assert_eq!((end.state, end.rounds, end.open_connections), (JobState::Unchanged, 0, 4));
    assert_eq!(bench.session.snapshot().project, before);
    bench.session.reserve(Actor::User, None, bench.board).expect("the board is free again");
}

#[test]
fn t_route_03_a_job_ends_when_nothing_is_left_to_do() {
    let bench = Bench::new(|_, _| Ok(round(&[FIRST_HALF, SECOND_HALF], &[OTHER_NET], 0)));
    let end = bench.route();
    assert_eq!((end.rounds, end.open_connections), (1, 0));
}

#[test]
fn t_route_03_a_job_ends_after_three_rounds_in_vain() {
    let count = AtomicUsize::new(0);
    let bench = Bench::new(move |_, _| {
        Ok(match count.fetch_add(1, Ordering::SeqCst) {
            0 => round(&[FIRST_HALF], &[], 3),
            1 | 2 => round(&[], &[], 4),
            3 => round(&[FIRST_HALF, SECOND_HALF], &[], 2),
            _ => round(&[FIRST_HALF, SECOND_HALF], &[], 2),
        })
    });
    let end = bench.route();
    assert_eq!((end.rounds, end.open_connections), (7, 2), "two in vain, one that helps, and three in vain");
    assert_eq!(bench.laid().0, 5, "nothing of the rounds that made it worse");
    let last = bench.router.calls()[2].last.clone().unwrap();
    assert_eq!(last, round(&[FIRST_HALF], &[], 3).result, "they are not gone on from either");
}

#[test]
fn t_route_03_a_job_ends_when_its_time_is_over() {
    let open = AtomicUsize::new(1000);
    let mut bench = Bench::new(move |_, _| {
        thread::sleep(Duration::from_millis(20));
        Ok(round(&[FIRST_HALF], &[], open.fetch_sub(1, Ordering::SeqCst)))
    });
    bench.jobs = bench.quick_jobs(Duration::from_millis(100));
    let end = bench.route();
    assert!((1..=5).contains(&end.rounds) && matches!(end.state, JobState::Done { .. }), "{end:?}");
}

#[test]
fn t_route_05_a_router_that_fails_costs_nothing() {
    let at_once = [
        (RouterError::Unavailable { reason: "it is missing".into() }, ErrorCode::RouterUnavailable),
        (failed(), ErrorCode::RouterFailed),
    ];
    for (error, code) in at_once {
        let bench = Bench::new(move |_, _| Err(error.clone()));
        let before = bench.session.snapshot().project.clone();
        let end = bench.route();
        assert!(matches!(&end.state, JobState::Failed { error } if error.code == code), "{end:?}");
        assert_eq!(bench.session.snapshot().project, before);
        bench.session.reserve(Actor::User, None, bench.board).expect("the board is free again");
    }

    let later =
        [("it crashes", ErrorCode::RouterFailed), ("nobody can read what it writes", ErrorCode::RouterBadResult)];
    for (how, code) in later {
        let bench = Bench::new(move |call, _| match call.last {
            None => Ok(round(&[FIRST_HALF], &[], 3)),
            Some(_) if code == ErrorCode::RouterFailed => Err(failed()),
            Some(_) => {
                let mut bad = round(&[], &[], 1);
                bad.result.truncate(40);
                Ok(bad)
            }
        });
        let end = bench.route();
        let JobState::Done { tracks: 3, failure: Some(failure), .. } = &end.state else { panic!("{how}: {end:?}") };
        assert_eq!((failure.code, bench.laid().0), (code, 3), "{how}");
    }
}

#[test]
fn t_route_05_a_panic_ends_the_job_and_frees_the_board() {
    let bench = Bench::new(|_, _| panic!("on purpose"));
    let end = bench.route();
    assert!(matches!(&end.state, JobState::Failed { error } if error.code == ErrorCode::Internal), "{end:?}");
    bench.session.reserve(Actor::User, None, bench.board).expect("the board is free again");
}

#[test]
fn t_route_08_locking_agents_out_stops_only_their_jobs() {
    for (actor, is_stopped) in [(Actor::Agent, true), (Actor::User, false)] {
        let bench = Bench::new(|call, stop| match call.last {
            None => Ok(round(&[FIRST_HALF], &[], 3)),
            Some(_) => until_stopped(stop),
        });
        let job = bench.jobs.start(RouteRequest { actor, ..bench.request() }).unwrap().job;
        while bench.heard().is_empty() {
            thread::sleep(Duration::from_millis(5));
        }
        bench.session.admit_agents(false);
        bench.jobs.stop_for_agents();
        if is_stopped {
            let end = bench.jobs.wait(job, SOON).unwrap();
            assert!(matches!(end.state, JobState::Done { tracks: 3, .. }), "{end:?}");
        } else {
            let still = bench.jobs.wait(job, Duration::from_millis(50)).unwrap();
            assert_eq!(still.state, JobState::Running);
        }
    }
}

#[test]
fn t_shell_07_leaving_keeps_the_last_round_or_gives_the_job_up() {
    let bench = || {
        Bench::new(|call, stop| match call.last {
            None => Ok(round(&[FIRST_HALF], &[], 3)),
            Some(_) => until_stopped(stop),
        })
    };
    let begun = |bench: &Bench| {
        bench.start();
        while bench.heard().is_empty() {
            thread::sleep(Duration::from_millis(5));
        }
    };
    let kept = bench();
    begun(&kept);
    kept.jobs.finish();
    assert_eq!(kept.laid().0, 3);
    kept.jobs.finish();

    let thrown_away = bench();
    begun(&thrown_away);
    thrown_away.jobs.give_up();
    assert_eq!(thrown_away.jobs.report().unwrap().state, JobState::Unchanged);
    assert_eq!(thrown_away.laid().0, 0);
}
