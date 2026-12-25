//! Routers for tests, which know their result from the start.

use std::{thread, time::Duration};

use allsmith_router_client::{Round, RouterError, Stop, testing::FakeRouter};

/// What the router writes when it has laid these pieces. Nets have the names N1, N2 and so on, sorted by their own,
/// and places are counted from the middle of the board in steps of 100 nm.
pub fn round(nets: &[(&str, &[&str])], open: usize) -> Round {
    let nets = nets.iter().filter(|(_, pieces)| !pieces.is_empty());
    let nets: String = nets.map(|(net, pieces)| format!("(net {net} {})", pieces.join(" "))).collect();
    let result = format!("(session board.ses (routes (resolution um 10) (network_out {nets})))");
    Round { result: result.into_bytes(), open, passes: 1 }
}

/// Waits like a router that has too much to do.
pub fn until_stopped(stop: &Stop) -> Result<Round, RouterError> {
    while !stop.is_set() {
        thread::sleep(Duration::from_millis(5));
    }
    Err(RouterError::Stopped)
}

/// Lays `piece` of the net N1 in its first round, and does not get further.
pub fn endless(piece: &'static str) -> FakeRouter {
    FakeRouter::new(move |call, stop| match call.last {
        None => Ok(round(&[("N1", &[piece])], 1)),
        Some(_) => until_stopped(stop),
    })
}
