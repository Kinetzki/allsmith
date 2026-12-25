//! The client against fake workers.

mod fake;

use std::{
    sync::atomic::Ordering,
    thread,
    time::{Duration, Instant},
};

use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse, StateId};
use windows_sys::Win32::Foundation::STATUS_ACCESS_VIOLATION;

use crate::{connection::Failure, supervisor::advice};
use fake::{LONG, Mood, client};

const SHORT: Duration = Duration::from_millis(100);

fn numbered(number: u8) -> KernelRequest {
    KernelRequest::Topology { state: StateId([number; 32]) }
}

fn answer_to(number: u8) -> Result<KernelResponse, KernelError> {
    Ok(KernelResponse::File(vec![number; 32]))
}

/// The failing worker is stopped, its request is not sent again, and the next one works.
fn assert_recovers(mood: Mood, timeout: Duration, expected: &KernelError) {
    let (client, log) = client(&[Some(mood), Some(Mood::Good)], timeout);
    assert_eq!(client.call(numbered(1)).as_ref(), Err(expected));
    let counts = || (log.launched.load(Ordering::SeqCst), log.stopped.load(Ordering::SeqCst));
    assert_eq!(counts(), (1, 1));
    assert_eq!(client.call(numbered(2)), answer_to(2));
    assert_eq!(counts(), (2, 1));
}

#[test]
fn t_kclient_01_the_first_request_starts_the_worker() {
    let (client, log) = client(&[Some(Mood::Good)], LONG);
    assert_eq!(log.launched.load(Ordering::SeqCst), 0);
    assert_eq!(client.call(numbered(1)), answer_to(1));
    assert_eq!(client.call(numbered(2)), answer_to(2));
    assert_eq!(log.launched.load(Ordering::SeqCst), 1);
}

#[test]
#[ignore = "slow"]
fn t_kclient_02_a_dying_worker_is_a_crash_and_the_next_request_gets_a_new_one() {
    let moods = [Mood::Exits(1), Mood::Exits(STATUS_ACCESS_VIOLATION), Mood::DiesWhileAnswering, Mood::StopsReading];
    for mood in moods {
        assert_recovers(mood, LONG, &KernelError::Crash);
    }
}

#[test]
fn a_worker_that_died_between_requests_is_replaced_unnoticed() {
    let (client, log) = client(&[Some(Mood::ExitsAfterOneAnswer), Some(Mood::Good)], LONG);
    assert_eq!(client.call(numbered(1)), answer_to(1));
    while log.ended.load(Ordering::SeqCst) == 0 {
        thread::yield_now();
    }
    assert_eq!(client.call(numbered(2)), answer_to(2));
    assert_eq!(log.launched.load(Ordering::SeqCst), 2);
}

#[test]
fn t_kclient_03_a_worker_that_takes_too_long_is_stopped() {
    let start = Instant::now();
    assert_recovers(Mood::Hangs, SHORT, &KernelError::Timeout);
    assert!(start.elapsed() >= SHORT);
}

#[test]
fn t_kclient_04_three_failed_starts_make_the_kernel_unavailable() {
    for (broken, cause) in [(None, "its program file is missing"), (Some(Mood::BrokenAtStart), "exit code 1;")] {
        let (client, log) = client(&[broken, broken, broken, broken, Some(Mood::Good)], LONG);
        let assert_unavailable = |number| {
            let result = client.call(numbered(number));
            assert!(
                matches!(&result, Err(KernelError::Unavailable { reason }) if reason.contains(cause)),
                "{result:?} without {cause:?}"
            );
        };
        assert_unavailable(1);
        assert_eq!(log.launched.load(Ordering::SeqCst), 3);
        // Later requests try once more each, so a repaired installation works again.
        assert_unavailable(2);
        assert_eq!(log.launched.load(Ordering::SeqCst), 4);
        assert_eq!(client.call(numbered(3)), answer_to(3));
    }
}

#[test]
fn t_kclient_04_two_failed_starts_are_forgiven() {
    let (client, _) = client(&[None, Some(Mood::BrokenAtStart), Some(Mood::Good)], LONG);
    assert_eq!(client.call(numbered(1)), answer_to(1));
}

#[test]
fn t_kclient_05_a_bad_answer_stops_the_worker() {
    for mood in [Mood::DiesWhileAnswering, Mood::AnswersWithWrongId, Mood::AnswersTooMuch, Mood::AnswersNonsense] {
        assert_recovers(mood, LONG, &KernelError::Crash);
    }
}

#[test]
fn t_kclient_06_concurrent_requests_go_one_at_a_time() {
    let (client, log) = client(&[Some(Mood::Good)], LONG);
    thread::scope(|scope| {
        for caller in 0..8 {
            let client = &client;
            scope.spawn(move || {
                for round in 0..10 {
                    let number = caller * 10 + round;
                    assert_eq!(client.call(numbered(number)), answer_to(number));
                }
            });
        }
    });
    assert!(!log.has_overlapped.load(Ordering::SeqCst));
    assert_eq!(log.launched.load(Ordering::SeqCst), 1);
}

#[test]
fn t_kclient_04_a_worker_that_stays_silent_or_talks_nonsense_has_a_reason_too() {
    assert_eq!(advice(&Failure::TimedOut), "it does not answer in time; try again, or restart the computer");
    assert_eq!(advice(&Failure::WrongAnswer), "its answer makes no sense; reinstall allsmith");
}
