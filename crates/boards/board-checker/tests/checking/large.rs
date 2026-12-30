//! T-DRC-24: a board with 4 layers and 150 components is checked hardly slower with currents and ground.

use std::time::{Duration, Instant};

use allsmith_board_checker::{check, not_judged};
use allsmith_copper_geometry::{
    Copper,
    testing::{Scene, footprint, layers, pad, placed, rectangle, size},
};
use allsmith_electronics_model::{Pad, PadKind, PadShape, Side};
use allsmith_electronics_state::{BoardRule, BoardState, PlacedFootprint};

use crate::support::{ampere, at, board, carrying, filled, region, state_with};

/// Tracks lie on the front from left to right and on the back from top to bottom, this far from each other.
const LANE: f64 = 1.6;
const LANES: usize = 60;
const PIECES: usize = 8;

fn lane(index: usize) -> f64 {
    2.8 + index as f64 * LANE
}

/// 960 tracks, 300 vias and 1,200 pads. All that differs without ground is the name of the net, so that both boards
/// have the same copper. With currents four nets and the ground carry 3 A, and all others 0.5 A.
fn large(ground: &str, has_currents: bool) -> (BoardState, Copper) {
    let mut scene = board();
    scene.board.copper_layers = 4;
    scene.class(0.2, &["N0", "N1", "N2", "N3", ground]);
    if has_currents {
        carrying(&mut scene, 0.5);
        scene.board.rules.classes[0].class.current = Some(ampere(3.0));
    }
    for index in 0..LANES {
        let net = format!("N{index}");
        for piece in 0..PIECES {
            let [from, to] = [piece, piece + 1].map(|end| 2.0 + end as f64 * 12.0);
            scene.track_of(&net, "F.Cu", at(from, lane(index)), at(to, lane(index)));
            scene.track_of(&net, "B.Cu", at(lane(index), from), at(lane(index), to));
        }
        scene.via_of(&net, [lane(index), lane(index)], "F.Cu", "B.Cu");
        for column in [3, 19, 31, 43] {
            let between = |index: usize| lane(index) + LANE / 2.0;
            scene.via_of(ground, [between(column), between(index)], "F.Cu", "B.Cu");
        }
    }
    for index in 0..150 {
        component(&mut scene, index);
    }
    let areas = ["In1.Cu", "In2.Cu"].map(|layer| {
        let whole = rectangle([1.0, 1.0], [99.0, 99.0]);
        let area = scene.area_of(ground, &[layer], &whole).clone();
        let vias = (0..LANES).map(|index| ring([lane(index), lane(index)]));
        let slots = [14.6, 44.9, 75.3].map(|x| rectangle([x, 20.0], [x + 0.6, 50.0]).to_vec());
        let holes: Vec<_> = vias.chain(slots).collect();
        filled(&area, layer, vec![region(&whole, &holes.iter().map(Vec::as_slice).collect::<Vec<_>>())])
    });
    state_with(&scene, areas.into())
}

/// With four pads on each side, each on one lane.
fn component(scene: &mut Scene, index: usize) {
    let (column, first) = (index % 10, index / 10 * 4);
    let pads = (0..8).map(|pad| surface(if pad < 4 { -2.4 } else { 2.4 }, (pad % 4) as f64 * LANE));
    let middle = at(7.0 + column as f64 * 9.5, lane(first));
    let nets = (0..8).map(|pad| Some(format!("N{}", first + pad % 4).as_str().into())).collect();
    scene.footprint(PlacedFootprint { nets, ..placed(footprint(pads.collect()), middle, 0, Side::Front) });
}

fn surface(x: f64, y: f64) -> Pad {
    let shape = PadShape::Rectangle { size: size(0.8, 0.6) };
    Pad { layers: layers(&["F.Cu", "F.Mask", "F.Paste"]), ..pad(PadKind::Surface, at(x, y), shape, &["F.Cu"]) }
}

/// What an area leaves free around a via.
fn ring([x, y]: [f64; 2]) -> Vec<[f64; 2]> {
    let corners = (0..32).map(|corner| f64::from(corner) * std::f64::consts::TAU / 32.0);
    corners.map(|angle| [x + 0.6 * angle.cos(), y + 0.6 * angle.sin()]).collect()
}

fn time((state, copper): &(BoardState, Copper)) -> Duration {
    let start = Instant::now();
    let problems = check(state, copper);
    let taken = start.elapsed();
    drop(problems);
    taken
}

#[test]
fn t_drc_24_a_usual_board_is_checked_as_fast_as_before() {
    let boards = [large("PWR", false), large("GND", true)];
    let is_fast = |[before, now]: [Duration; 2]| now < before.mul_f64(1.2) + Duration::from_millis(1);
    let mut fastest = [Duration::MAX; 2];
    // Other programs only make a run slower, so more runs come closer to what the check itself takes.
    for round in 1..=100 {
        fastest = [0, 1].map(|board| fastest[board].min(time(&boards[board])));
        if round >= 15 && is_fast(fastest) {
            break;
        }
    }
    let [before, now] = fastest;
    eprintln!("{before:?} without currents and ground, {now:?} with them");
    assert!(is_fast(fastest), "{now:?} instead of {before:?}");
}

#[test]
fn t_drc_24_no_text_calls_a_board_safe() {
    let (state, copper) = large("GND", true);
    let problems = check(&state, &copper);
    let of_rule = |rule| problems.iter().filter(|problem| problem.rule == rule).count();
    let found = [BoardRule::TrackCurrent, BoardRule::ViaCurrent, BoardRule::GroundCut].map(of_rule);
    // N13 to N27 cross the slots at least 2.5 mm from their ends.
    assert_eq!(found, [4, 4, 15]);
    let texts = problems.into_iter().map(|problem| problem.text).chain(not_judged(&state.board));
    let promises: Vec<_> = texts.filter(|text| ["safe", "fine", "OK"].iter().any(|word| text.contains(word))).collect();
    assert_eq!(promises, Vec::<String>::new());
}
