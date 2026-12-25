use std::{f64::consts::PI, time::Instant};

use allsmith_electronics_model::{Presence, testing::header};
use allsmith_electronics_state::PlacedFootprint;
use allsmith_sketch_outline::{Loop, Region};

use crate::{
    samples::{footprint, grid, half_disc},
    support::{Bench, circle, placed, polygon, rectangle},
};

struct Case {
    name: &'static str,
    edge: Loop,
    cutouts: Vec<Loop>,
    footprint: PlacedFootprint,
    /// In square millimetres.
    area: f64,
}

#[test]
fn t_solid_01_a_plate_has_the_expected_volume() {
    let nothing = || placed(footprint(&[]), 0.0, 0.0);
    let cases = [
        Case {
            name: "pins and cut-outs",
            edge: polygon(&[[0.0, 0.0], [50.0, 0.0], [50.0, 20.0], [30.0, 30.0], [0.0, 30.0]]),
            cutouts: vec![rectangle([5.0, 5.0], [9.0, 7.0]), circle([20.0, 20.0], 3.0)],
            footprint: placed(header("Pins_1x02"), 40.0, 10.0),
            area: 50.0 * 30.0 - 20.0 * 10.0 / 2.0 - 4.0 * 2.0 - 9.0 * PI - 2.0 * 0.25 * PI,
        },
        Case {
            name: "a slot",
            edge: rectangle([0.0, 0.0], [20.0, 10.0]),
            cutouts: Vec::new(),
            footprint: placed(footprint(&[([0.0, 0.0], [3.0, 1.0], 25)]), 10.0, 5.0),
            area: 200.0 - 2.0 - 0.25 * PI,
        },
        Case {
            name: "a curved outline",
            edge: half_disc([0.0, 0.0], 20.0),
            cutouts: vec![half_disc([0.0, 5.0], 6.0)],
            footprint: nothing(),
            area: (400.0 - 36.0) * PI / 2.0,
        },
        Case {
            name: "500 holes",
            edge: rectangle([0.0, 0.0], [104.0, 84.0]),
            cutouts: Vec::new(),
            footprint: grid(),
            area: 104.0 * 84.0 - 500.0 * 0.25 * PI,
        },
    ];
    for Case { name, edge, cutouts, footprint, area } in cases {
        let bench = Bench::new(Region::new(&edge, &cutouts), [footprint]);
        let board = bench.solid();
        assert_eq!(board.plate.left_out, 0, "{name}");
        for volume in [board.plate.topology.bodies[0].volume, bench.built(&board).volume] {
            assert!((volume / (area * 1.6) - 1.0).abs() < 1e-9, "{name} has {volume} mm³ and not {}", area * 1.6);
        }
    }
}

/// Also those of footprints that belong to nobody, and of components that are not fitted. The board is the same then.
#[test]
fn t_solid_01_every_footprint_on_the_board_has_its_holes() {
    let screw = PlacedFootprint {
        presence: Presence { in_bill: false, in_placement: false, ..Presence::default() },
        ..placed(footprint(&[([0.0, 0.0], [3.2, 3.2], 0)]), 5.0, 5.0)
    };
    let empty = PlacedFootprint { is_fitted: false, ..placed(header("Pins_1x02"), 20.0, 20.0) };
    let beside = PlacedFootprint { is_placed: false, ..placed(header("Pins_1x02"), 30.0, 30.0) };
    let board = Bench::with([screw, empty, beside]).solid();
    // Underside, top and four sides.
    assert_eq!((board.plate.topology.bodies[0].faces.len(), board.plate.left_out), (6 + 1 + 2, 0));
    assert_eq!(board.components.len(), 0);
}

#[test]
fn a_plate_with_500_holes_is_there_at_once() {
    let bench = Bench::new(Region::new(&rectangle([0.0, 0.0], [104.0, 84.0]), &[]), [grid()]);
    let started = Instant::now();
    let board = bench.solid();
    let elapsed = started.elapsed();
    assert_eq!(board.plate.topology.bodies[0].faces.len(), 506);
    eprintln!("a plate with 500 holes: {elapsed:?}");
    // Optimised it takes a few milliseconds. The limit leaves room for a busy computer.
    assert!(elapsed.as_secs() < 5, "{elapsed:?}");
}
