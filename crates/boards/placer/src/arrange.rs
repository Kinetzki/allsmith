use std::{cmp::Reverse, sync::Arc};

use allsmith_electronics_model::{Board, Bounds, Circuit, Point};
use allsmith_electronics_state::PlacedFootprint;

use crate::{
    ground::Ground,
    layout::{Layout, Place},
    parts::{Part, parts},
    pulls::pulls,
    rough::rough,
    seats::{Rim, rims, seats},
    spacing::{STEPS, covered, first_step, scaled},
};

/// What moves and what stays, and the circuit that both belong to.
#[derive(Clone, Copy)]
pub struct Task<'a> {
    pub board: &'a Board,
    pub moving: &'a [Arc<PlacedFootprint>],
    pub staying: &'a [&'a PlacedFootprint],
    pub circuit: Option<&'a Circuit>,
}

/// The parts take their places anew this often as long as some of them find no room.
const ATTEMPTS: usize = 5;
/// All attempts together give so many parts a place, and later all improvements look at so many. This keeps the time in
/// bounds for boards with thousands of components (A136).
pub const MOST_LOOKS: usize = 5_000;

/// On a board with this edge. Parts without room are not settled.
pub fn arrange(task: Task, edge: Vec<Point>, cutouts: &[Vec<Point>]) -> Layout {
    let ground = Ground::new(task.board, edge, cutouts, task.staying);
    let parts = parts(task.moving);
    let first = first_step(&ground, &parts);
    arrange_with(task, ground, parts, first)
}

/// How many times the least air components keep, and how much of the square they fill, when there is no edge.
const SQUARE_STEP: usize = 3;
const SQUARE_FILLED: f64 = 0.65;
/// The square grows by this factor until everything has room.
const GROWTH: f64 = 1.15;
const MOST_GROWTHS: usize = 60;
const SQUARES: usize = 4;

/// Without an edge: in a square around what is there already, or around the origin.
pub fn arrange_in_a_square(task: Task) -> Layout {
    let parts_of = || parts(task.moving);
    let needed = covered(parts_of().iter(), STEPS[SQUARE_STEP]);
    let there = task.staying.iter().filter_map(|placed| {
        let pads = placed.pads().flat_map(|pad| pad.copper).collect::<Vec<_>>();
        Bounds::around(&pads)
    });
    let center = there.reduce(Bounds::and).map_or(Point::ORIGIN, |there| there.center());
    let mut half = (needed / SQUARE_FILLED).sqrt() / 2.0 * 1e6;
    let mut layout = None;
    let mut tried = 0;
    for _ in 0..MOST_GROWTHS {
        let square = Bounds { min: center, max: center }.grown(half as i64);
        half *= GROWTH;
        let ground = Ground::new(task.board, square.corners().to_vec(), &[], task.staying);
        if ground.free()[0] * SQUARE_FILLED < needed / GROWTH {
            continue;
        }
        let arranged = arrange_with(task, ground, parts_of(), SQUARE_STEP);
        tried += 1;
        let is_last = tried == SQUARES.min(MOST_LOOKS / task.moving.len()).max(1);
        let is_done = is_last || arranged.is_settled.iter().all(|is_settled| *is_settled);
        layout = Some(arranged);
        if is_done {
            break;
        }
    }
    layout.unwrap_or_else(|| arrange(task, Vec::new(), &[]))
}

fn arrange_with(task: Task, ground: Ground, parts: Vec<Part>, first: usize) -> Layout {
    let least: Vec<i64> = parts.iter().map(|part| part.air).collect();
    let rims = rims(&ground.edge);
    let pulls = pulls(&parts, task.staying, task.circuit);
    let mut layout = Layout::new(ground, parts, pulls);
    layout.give_air(&least, first, &rims);
    layout.settle_mounting_holes();
    rough(&mut layout);

    let swum = layout.snapshot();
    let mut order = layout.order();
    let mut best: Option<(usize, Snapshot, usize)> = None;
    let attempts = ATTEMPTS.min(MOST_LOOKS / least.len()).max(1);
    for step in first..first + attempts {
        let step = step.min(STEPS.len() - 1);
        layout.give_air(&least, step, &rims);
        layout.restore(&swum);
        let without_room = layout.settle(&order);
        if best.as_ref().is_none_or(|(fewest, ..)| without_room.len() < *fewest) {
            best = Some((without_room.len(), layout.snapshot(), step));
        }
        if without_room.is_empty() {
            break;
        }
        // They go first next time, and everybody keeps less air.
        order.sort_by_key(|part| Reverse(without_room.contains(part)));
    }
    if let Some((_, places, step)) = best {
        layout.give_air(&least, step, &rims);
        layout.restore(&places);
    }
    layout.improve();
    let left: Vec<usize> = (0..layout.parts.len()).filter(|part| !layout.is_settled[*part]).collect();
    if !left.is_empty() {
        // They may squeeze in between the others.
        layout.give_air(&least, STEPS.len() - 1, &rims);
        layout.settle(&left);
    }
    layout
}

type Snapshot = (Vec<Place>, Vec<bool>);

impl Layout {
    fn snapshot(&self) -> Snapshot {
        (self.places.clone(), self.is_settled.clone())
    }

    fn restore(&mut self, (places, is_settled): &Snapshot) {
        self.places.clone_from(places);
        self.is_settled.clone_from(is_settled);
    }

    /// `least` is what each part has at the step with the factor 1. Seats depend on it, so they are found anew.
    fn give_air(&mut self, least: &[i64], step: usize, rims: &[Rim]) {
        for (part, least) in self.parts.iter_mut().zip(least) {
            part.air = scaled(*least, STEPS[step]);
            part.seats = seats(part, rims, self.ground.edge_gap);
        }
    }

    /// Into the corners of the board, one after the other.
    fn settle_mounting_holes(&mut self) {
        let corners = self.ground.bounds.corners().into_iter().cycle();
        let holes: Vec<usize> = (0..self.parts.len()).filter(|part| self.parts[*part].is_mounting_hole()).collect();
        for (hole, corner) in holes.into_iter().zip(corners) {
            self.places[hole].at = corner;
            self.settle(&[hole]);
        }
    }

    /// Those at the edge first, then from large to small, because small ones find room everywhere.
    fn order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.parts.len()).filter(|part| !self.is_settled[*part]).collect();
        order.sort_by(|a, b| {
            let [a, b] = [a, b].map(|part| &self.parts[*part]);
            a.seats.is_empty().cmp(&b.seats.is_empty()).then(b.surface().total_cmp(&a.surface()))
        });
        order
    }
}
