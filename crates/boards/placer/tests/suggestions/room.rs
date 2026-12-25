//! T-PLACE-03: when there is too little room, or no board at all.

use std::collections::BTreeSet;

use allsmith_copper_geometry::testing::{mm, polygon, rectangle};
use allsmith_electronics_model::{Bounds, Layer, LayerDrawing, Shape};

use crate::{
    bench::{Bench, applied, placed_component, problems, room, suggested},
    pieces::{drawn, small, socket, two_rows},
};

#[test]
fn t_place_03_what_has_no_room_is_named_and_stays_where_it_is() {
    let mut bench = Bench::new(16.0, 12.0);
    let chip = two_rows(8, 1.27, 5.4);
    let all: BTreeSet<_> = (0..8).map(|index| bench.component(&format!("U{index}"), &chip, &["A", "B"])).collect();
    let state = bench.state();
    let suggestion = suggested(&state, None);
    let placed: BTreeSet<_> = suggestion.placements.iter().map(|placement| placement.component).collect();
    let left: BTreeSet<_> = suggestion.without_room.iter().copied().collect();
    // Two of 7.5 x 6.1 mm fit beside each other, and four in all: 15.0 x 12.2 mm would take more than the board has.
    assert_eq!((placed.len(), left.len()), (2, 6), "{suggestion:?}");
    assert_eq!(&placed | &left, all);
    assert_eq!(problems(&applied(&state, &suggestion)), Vec::<String>::new());
}

#[test]
fn t_place_03_without_an_outline_there_is_one_compact_block() {
    let mut bench = Bench::without_edge();
    for index in 0..40 {
        let nets = [format!("N{}", index / 2), format!("N{}", index / 3)];
        bench.component(&format!("R{index}"), &small(), &nets.each_ref().map(String::as_str));
    }
    for index in 0..3 {
        bench.component(&format!("U{index}"), &two_rows(14, 1.27, 5.4), &["N1", "N2", "N3", "N4", "N5"]);
    }
    let state = bench.state();
    let suggestion = suggested(&state, None);
    assert_eq!((suggestion.placements.len(), suggestion.without_room.len()), (43, 0));
    let after = applied(&state, &suggestion);
    let found = problems(&after);
    assert!(matches!(&found[..], [only] if only.contains("no valid outline")), "{found:?}");

    let rooms: Vec<Bounds> = after.footprints.iter().map(|placed| room(placed)).collect();
    let block = rooms.iter().copied().reduce(Bounds::and).unwrap();
    let surface = |bounds: &Bounds| bounds.width() as f64 * bounds.height() as f64;
    let filled = rooms.iter().map(surface).sum::<f64>() / surface(&block);
    let shape = block.width() as f64 / block.height() as f64;
    assert!(filled > 0.4, "{filled}");
    assert!((0.7..1.4).contains(&shape), "{shape}");
    assert!(block.center().distance(mm(0.0, 0.0)) < 1e6, "{:?}", block.center());
}

#[test]
fn t_place_03_nothing_to_place_is_no_suggestion() {
    let mut bench = Bench::new(20.0, 20.0);
    let placed = bench.placed("R1", &small(), &["A", "B"], mm(10.0, 10.0), 0);
    bench.change(placed, |placed| placed.is_locked = true);
    let state = bench.state();
    for chosen in [None, Some(&[placed][..]), Some(&[][..])] {
        let suggestion = suggested(&state, chosen);
        assert_eq!((suggestion.placements.len(), suggestion.without_room.len()), (0, 0));
    }
}

/// Edge lines in footprints belong to the outline of the board (A177).
#[test]
fn t_place_03_a_component_that_would_break_the_outline_gets_no_place() {
    let mut bench = Bench::new(40.0, 30.0);
    let line = Shape::Lines { points: vec![mm(-3.0, -2.0), mm(3.0, -2.0)] };
    let open = LayerDrawing { shape: line, ..drawn(Layer::Edge, [0.0, 0.0], [1.0, 1.0]) };
    let closed = LayerDrawing { shape: polygon(&rectangle([-1.0, -3.0], [1.0, -2.0])), ..open.clone() };
    let mut with = |reference: &str, edge: LayerDrawing| {
        let mut footprint = socket(4);
        footprint.drawings.push(edge);
        bench.component(reference, &footprint, &["A", "B", "C", "D"])
    };
    let (broken, whole) = (with("J1", open), with("J2", closed));
    let state = bench.state();
    let suggestion = suggested(&state, None);
    assert_eq!(suggestion.without_room, [broken]);
    let [placement] = &suggestion.placements[..] else { panic!("{suggestion:?}") };
    assert_eq!(placement.component, whole);
    // Its cutout lies on the board as a whole, so it does not stand at the edge.
    let after = applied(&state, &suggestion);
    let inside = Bounds { min: mm(0.0, 0.0), max: mm(40.0, 30.0) };
    let room = room(placed_component(&after, whole));
    assert_eq!(inside.and(room), inside);
}
