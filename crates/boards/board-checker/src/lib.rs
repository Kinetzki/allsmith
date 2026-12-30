//! Finds the rules that a board breaks. Nothing here performs I/O.

mod areas;
mod clash;
mod components;
mod courtyard;
mod currents;
mod dangling;
mod edge;
mod findings;
mod ground;
mod ground_cuts;
mod holes;
mod keepouts;
mod lines;
mod missing;
mod names;
mod nearest;
mod new_pieces;
mod off_limits;
mod overlap;
mod pairs;
mod sizes;
mod spokes;
mod too_fine;

use std::{collections::BTreeSet, sync::Arc};

use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{Board, CopperLayer, Length, Track, Via};
use allsmith_electronics_state::{BoardProblem, BoardState, FootprintOwner, PlacedFootprint};

use crate::{findings::Findings, ground::Ground};

pub use currents::{Currents, NotJudged};
pub use dangling::LeadingNowhere;
pub use too_fine::TooFine;

/// Every rule that the board breaks, without the links that lead nowhere. Errors come first. The same board always gives
/// the same list in the same order.
pub fn check(state: &BoardState, copper: &Copper) -> Vec<BoardProblem> {
    let ground = Ground::new(state, copper);
    let mut findings = Findings::default();
    let checks = [
        missing::check,
        pairs::check,
        holes::check,
        edge::check,
        sizes::check,
        keepouts::check,
        components::check,
        areas::check,
        spokes::check,
        dangling::check,
        currents::check,
        ground_cuts::check,
    ];
    for check in checks {
        check(&ground, &mut findings);
    }
    findings.into_problems()
}

/// What `check` leaves out, each in words without a full stop. An empty list of problems says nothing about it.
pub fn not_judged(board: &Board) -> Vec<String> {
    let mut left_out = currents::not_judged(board);
    left_out.extend(ground_cuts::not_judged(board));
    left_out
}

/// For each of these tracks and vias the first rule that it breaks, with the piece as the first of its items. They may
/// already lie on the board, or be about to. A warning is only given for a piece without any error.
pub fn check_new(state: &BoardState, copper: &Copper, tracks: &[Arc<Track>], vias: &[Arc<Via>]) -> Vec<BoardProblem> {
    new_pieces::check(&Ground::new(state, copper), tracks, vias)
}

/// Pairs of footprints whose courtyards overlap, each once and with the smaller owner first.
pub fn overlapping(footprints: &[Arc<PlacedFootprint>]) -> BTreeSet<[FootprintOwner; 2]> {
    components::overlapping(footprints)
}

/// What a manufacturer cannot make who needs at least this width for tracks and gaps on each layer.
pub fn finer_than(state: &BoardState, copper: &Copper, least: &dyn Fn(CopperLayer) -> Length) -> TooFine {
    too_fine::finer_than(&Ground::new(state, copper), least)
}
