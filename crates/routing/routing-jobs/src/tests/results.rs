//! What of a result gets onto the board.

use std::sync::Arc;

use allsmith_electronics_model::{Area, AreaFill, AreaId, AreaKind, Board, CopperLayer, Layer, Point, testing::Sample};

use super::bench::{Bench, FIRST_HALF, OTHER_NET, SECOND_HALF, round};
use crate::JobState;

/// How many tracks and vias were laid, how many pieces were left out, and what is open.
type Counts = (usize, usize, usize, usize);

fn result(bench: &Bench) -> Counts {
    let end = bench.route();
    let JobState::Done { tracks, vias, left_out, failure: None, .. } = end.state else { panic!("{end:?}") };
    assert_eq!(bench.laid(), (tracks, vias));
    (tracks, vias, left_out, end.open_connections)
}

#[test]
fn t_route_04_pieces_that_break_a_rule_are_left_out() {
    // Straight over the pads of `B`, which lie between those of `A`.
    let across = "(wire (path L1 2000 -158250 0 -58250 0))";
    let too_near = "(wire (path L1 2000 -100000 -20000 -100000 -148000))";
    let narrow = "(wire (path L1 900 -58250 -20000 41750 -20000))";
    let up = "(wire (path L1 2000 41750 -20000 41750 0))";
    let cases: [(&str, &[&str], Counts); 4] = [
        ("nothing is wrong", &[FIRST_HALF, SECOND_HALF], (10, 0, 0, 0)),
        ("one joins two nets", &[across, SECOND_HALF], (7, 0, 1, 2)),
        ("one is too near to the edge", &[FIRST_HALF, SECOND_HALF, too_near], (10, 0, 1, 0)),
        ("one is too narrow", &[FIRST_HALF, narrow, up], (9, 0, 1, 1)),
    ];
    for (name, pieces, expected) in cases {
        let answer = round(pieces, &[OTHER_NET], 0);
        let bench = Bench::new(move |_, _| Ok(answer.clone()));
        assert_eq!(result(&bench), expected, "{name}");
    }
}

#[test]
fn t_route_04_of_two_new_pieces_that_cross_one_stays() {
    // `B` runs across the lower track of `A`.
    let crossing = "(wire (path L1 2000 -100000 -60000 -100000 60000))";
    let answer = round(&[FIRST_HALF, SECOND_HALF], &[crossing], 0);
    let bench = Bench::new(move |_, _| Ok(answer.clone()));
    let (tracks, _, left_out, _) = result(&bench);
    assert_eq!((tracks, left_out), (5, 1));
}

#[test]
fn t_route_04_what_is_open_is_counted_after_the_areas_are_filled() {
    let names = ["R1", "R2", "R3"];
    let sample = Sample::new().with("R", &names);
    let sample = sample.connect("A", &names.map(|name| (name, "1"))).connect("B", &names.map(|name| (name, "2")));
    let area = |board: &mut Board| {
        let outline = [[5_000, 5_000], [45_000, 5_000], [45_000, 25_000], [5_000, 25_000]];
        board.areas.push(Arc::new(Area {
            id: AreaId::new(),
            name: "Ground".into(),
            layers: [Layer::Copper(CopperLayer::FRONT)].into_iter().collect(),
            outline: outline.map(|[x, y]| Point::um(x, y)).into(),
            cutouts: Vec::new(),
            kind: AreaKind::Copper { net: Some("B".into()), priority: 0, fill: AreaFill::default() },
        }));
    };
    // A ring around the second pad of R2 cuts it off from the area.
    let ring = "(wire (path L1 2000 -58250 0 -58250 -20000 -25000 -20000 -25000 20000 -58250 20000 -58250 0))";
    let answer = round(&[ring], &[], 0);
    let bench = Bench::with(sample, area, move |_, _| Ok(answer.clone()));
    let before = bench.session.view().settled_board(bench.board).unwrap();
    assert_eq!(before.open_connections.len(), 2, "the area joins all pads of `B`: {:?}", before.open_connections);
    let (tracks, _, left_out, open) = result(&bench);
    assert_eq!((tracks, left_out, open), (5, 0, 3), "`A` is as open as before, and a pad of `B` lost its area");
}
