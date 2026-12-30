//! T-BODY-05: outlines that make no sense.

use std::{
    f64::consts::TAU,
    time::{Duration, Instant},
};

use allsmith_electronics_model::{Footprint, Point, Shape};

use crate::support::{BODY, at, circle, drawn, extent, line, part, shown, surface};

/// A star with this many corners, 20 mm wide.
fn star(corners: usize) -> Shape {
    let corner = |index: usize| {
        let (y, x) = (TAU * index as f64 / corners as f64).sin_cos();
        let radius = if index.is_multiple_of(2) { 10_000.0 } else { 9_000.0 };
        at([x, y].map(|way| (way * radius).round() as i64))
    };
    Shape::Polygon { points: (0..corners).map(corner).collect() }
}

/// Long lines above each other, each joined to the next at one end.
fn comb(lines: usize) -> Vec<Point> {
    let end =
        |index: usize| at([if (index / 2).is_multiple_of(2) { 0 } else { 20_000 }, (index.div_ceil(2) * 20) as i64]);
    (0..lines).map(end).collect()
}

/// From left to right, each to the other end of the right side.
fn across(index: i64) -> Shape {
    line([0, index * 100], [200_000, 200_000 - index * 100])
}

#[test]
fn t_body_05_an_outline_that_makes_no_sense_becomes_a_rectangle() {
    let bow = Shape::Polygon { points: [[0, 0], [4_000, 4_000], [4_000, 0], [0, 4_000]].map(at).into() };
    let pads = [[-1_500, -500], [1_500, 500]];
    let cases = [
        ("crosses itself", vec![bow], [[0, 0], [4_000, 4_000]]),
        ("too many lines", vec![star(100_000)], [[-10_000, -10_000], [10_000, 10_000]]),
        ("as many lines as are allowed", vec![star(2_000)], [[-10_000, -10_000], [10_000, 10_000]]),
        ("lines that are hard to compare", vec![Shape::Polygon { points: comb(2_000) }], [[0, 0], [20_000, 20_000]]),
        ("as many that end nowhere", vec![Shape::Lines { points: comb(2_001) }], [[0, 0], [20_000, 20_000]]),
        ("as many that only cross", (0..2_000).map(across).collect(), [[0, 0], [200_000, 200_000]]),
        ("no lines", vec![Shape::Lines { points: Vec::new() }, Shape::Polygon { points: vec![at([0, 0])] }], pads),
        ("a line", vec![line([-3_000, 0], [3_000, 0])], pads),
        ("there and back", vec![Shape::Polygon { points: vec![at([0, 0]), at([3_000, 0])] }], pads),
        ("a circle without a radius", vec![circle([0, 0], 0)], pads),
        ("a point many times", vec![Shape::Lines { points: vec![at([0, 0]); 1_000] }], pads),
    ];
    for (name, shapes, expected) in cases {
        let pads = [-1_000, 1_000].map(|x| surface("1", [x, 0], [1_000, 1_000]));
        let footprint = Footprint { drawings: drawn(BODY, shapes), pads: pads.into(), ..part("Mine", "Part") };
        let started = Instant::now();
        let outline = shown(&footprint).block.outline;
        let took = started.elapsed();
        println!("{name}: {took:?}");
        assert_eq!(extent(&outline), expected, "{name}");
        assert!(took < Duration::from_millis(100), "{name}: {took:?}");
    }
}
