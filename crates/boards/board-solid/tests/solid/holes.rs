//! Which holes a plate gets, and what they are called.

use std::collections::{BTreeMap, BTreeSet};

use allsmith_board_solid::BoardSolid;
use allsmith_doc_model::Point2;
use allsmith_electronics_model::{Angle, ComponentId, LooseId, Pad, Side};
use allsmith_electronics_state::{FootprintOwner, PlacedFootprint};
use allsmith_sketch_outline::Region;

use crate::{
    samples::{Hole, footprint},
    support::{Bench, circle, placed, rectangle},
};

const SLOT: Hole = ([5.0, -3.0], [2.5, 0.8], 30);
/// In millimetres. The ends of holes lie on whole nanometres.
const ROUNDED: f64 = 2e-6;

fn owner() -> FootprintOwner {
    FootprintOwner::Component(ComponentId("00000000-0000-0000-0000-000000000001".parse().unwrap()))
}

/// The curves of the holes and where the middle of each lies, or the centre of an arc.
fn curves(board: &BoardSolid) -> BTreeMap<String, Point2> {
    let faces = &board.plate.topology.bodies[0].faces;
    let sides = faces.iter().skip(2 + 4);
    sides
        .map(|face| {
            let name = face.reference.name.rsplit_once("/side/").unwrap().1;
            (name.to_owned(), [face.origin[0], face.origin[1]])
        })
        .collect()
}

fn distance(a: Point2, b: Point2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Joints are saved with these names, so a project of today must find them in every later version.
#[test]
fn the_curves_of_holes_are_named_after_the_hole() {
    let holes = PlacedFootprint {
        owner: owner(),
        ..placed(footprint(&[([0.0, 1.27], [1.0, 1.0], 0), ([-5.0, 0.0], [1.0, 1.0], 0), SLOT]), 20.0, 20.0)
    };
    // Worked out with Python's hashlib and uuid.
    let expected = [
        ("the first hole", "01872ee6-8650-01c4-6b66-895e59e3e32c", [20.0, 21.27]),
        ("the second hole", "e4c61b74-17e5-062b-cc33-67324d76e3b5", [15.0, 20.0]),
        ("the start of the slot", "ca8ed728-3b47-562a-d40e-9305c5241a41", [24.263878, 16.575]),
        ("the end of the slot", "d4957d74-428e-e16b-1cc4-2787529f3f7b", [25.736122, 17.425]),
        ("the right side of the slot", "23741a0c-ec7c-9947-0f0b-a5a27e1bfa33", [25.2, 16.65359]),
        ("the left side of the slot", "de12a6a5-312a-8489-5e7c-4fb657fcf2ff", [24.8, 17.34641]),
    ];
    let curves = curves(&Bench::with([holes]).solid());
    assert_eq!(curves.len(), expected.len());
    for (what, name, place) in expected {
        let at = curves.get(name).unwrap_or_else(|| panic!("{what} has another name"));
        assert!(distance(*at, place) < ROUNDED, "{what} lies at {at:?}");
    }
}

/// A joint on the wall of a hole stays there, whatever becomes of the footprint.
#[test]
fn names_stay_with_their_curves_when_a_footprint_moves() {
    let holes = [([-6.0, 1.0], [1.0, 1.0], 0), ([-3.0, 0.0], [0.6, 2.2], 0), SLOT];
    let at_origin = PlacedFootprint { owner: owner(), ..placed(footprint(&holes), 0.0, 0.0) };
    let around = Region::new(&rectangle([-50.0, -50.0], [50.0, 50.0]), &[]);
    let start = curves(&Bench::new(around.clone(), [at_origin.clone()]).solid());
    assert_eq!(start.len(), 1 + 4 + 4);
    for side in [Side::Front, Side::Back] {
        for degrees in [0, 37, 90, 180, 270] {
            let moved = placed(footprint(&[]), 11.0, -7.0);
            let moved =
                PlacedFootprint { at: moved.at, side, angle: Angle::from_degrees(degrees), ..at_origin.clone() };
            let frame = moved.frame();
            let now = curves(&Bench::new(around.clone(), [moved]).solid());
            assert_eq!(now.len(), start.len(), "{side:?}, {degrees}°");
            for (name, place) in &start {
                let [x, y] = frame.vector(*place);
                let (expected, at) = ([11.0 + x, y - 7.0], now[name]);
                let case = format!("{side:?}, {degrees}°: {name}");
                assert!(distance(at, expected) < ROUNDED, "{case} lies at {at:?} and not at {expected:?}");
            }
        }
    }
}

/// A joint on the wall of a hole breaks when another hole takes its place.
#[test]
fn another_hole_never_gets_the_name_of_the_first() {
    let hole = |hole: Hole| PlacedFootprint { owner: owner(), ..placed(footprint(&[hole]), 20.0, 20.0) };
    let slot = hole(SLOT);
    let round = hole(([5.0, -3.0], [2.5, 2.5], 0));
    let renumbered = |number: &str| {
        let mut other = footprint(&[SLOT]);
        other.pads[0] = Pad { number: number.into(), ..other.pads[0].clone() };
        PlacedFootprint { owner: owner(), ..placed(other, 20.0, 20.0) }
    };
    let loose = FootprintOwner::Loose(LooseId("00000000-0000-0000-0000-000000000001".parse().unwrap()));
    let others = [
        ("moved on the footprint", hole(([5.0, -2.9], [2.5, 0.8], 30))),
        ("longer", hole(([5.0, -3.0], [2.6, 0.8], 30))),
        ("wider", hole(([5.0, -3.0], [2.5, 0.9], 30))),
        ("turned", hole(([5.0, -3.0], [2.5, 0.8], 31))),
        ("round", round.clone()),
        ("smaller", hole(([5.0, -3.0], [2.4, 2.4], 0))),
        ("of another pad", renumbered("2")),
        ("of a pad without a number", renumbered("")),
        ("of another component", PlacedFootprint { owner: placed(footprint(&[]), 0.0, 0.0).owner, ..slot.clone() }),
        ("of a footprint without a component", PlacedFootprint { owner: loose, ..slot.clone() }),
    ];
    let mut known: BTreeSet<String> = curves(&Bench::with([slot]).solid()).into_keys().collect();
    for (what, other) in others {
        let names = curves(&Bench::with([other]).solid());
        assert!(!names.is_empty(), "{what}");
        for name in names.into_keys() {
            assert!(known.insert(name.clone()), "a hole that is {what} is called {name}, too");
        }
    }
    // Turning a round hole changes nothing about it.
    let turned = curves(&Bench::with([hole(([5.0, -3.0], [2.5, 2.5], 45))]).solid());
    assert_eq!(turned, curves(&Bench::with([round]).solid()));
}

#[test]
fn a_hole_that_does_not_fit_is_left_out_and_counted() {
    let round = |x: f64, y: f64| ([x, y], [1.0, 1.0], 0);
    // A plate of 20 by 20 mm with a round cut-out of 3 mm in its middle.
    let cases: [(&str, Vec<Hole>, usize, usize); 10] = [
        ("inside", vec![round(3.0, 3.0)], 1, 0),
        ("across the edge", vec![round(20.0, 5.0)], 0, 1),
        ("touching the edge", vec![round(19.5, 5.0)], 0, 1),
        ("off the plate", vec![round(30.0, 5.0)], 0, 1),
        ("within the cut-out", vec![round(10.0, 10.0)], 0, 1),
        ("across the cut-out", vec![round(11.5, 10.0)], 0, 1),
        ("around the cut-out", vec![([10.0, 10.0], [8.0, 8.0], 0)], 0, 1),
        ("across another hole", vec![round(3.0, 3.0), round(3.6, 3.0)], 1, 1),
        ("touching another hole", vec![round(3.0, 3.0), round(4.0, 3.0), round(6.0, 3.0)], 2, 1),
        ("twice the same", vec![round(3.0, 3.0), round(3.0, 3.0)], 1, 0),
    ];
    for (name, holes, expected, left_out) in cases {
        let outline = Region::new(&rectangle([0.0, 0.0], [20.0, 20.0]), &[circle([10.0, 10.0], 1.5)]);
        let bench = Bench::new(outline, [placed(footprint(&holes), 0.0, 0.0)]);
        let board = bench.solid();
        assert_eq!((curves(&board).len() - 1, board.plate.left_out), (expected, left_out), "{name}");
        // Whatever is left has to be a plate that the kernel can build.
        assert_eq!(bench.built(&board).faces.len(), 2 + 4 + 1 + expected, "{name}");
    }
}
