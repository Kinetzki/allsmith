//! Plates of all kinds, for what holds for every one of them.

use std::f64::consts::{FRAC_PI_8, TAU};

use allsmith_doc_model::Point2;
use allsmith_electronics_model::{Angle, Footprint, Pad, Side, Size, testing::header};
use allsmith_electronics_state::PlacedFootprint;
use allsmith_sketch_outline::{Loop, Region, Segment, SegmentKind};

use crate::support::{Bench, circle, length, line, placed, point, polygon, rectangle};

/// The middle, the size and the angle of a hole.
pub type Hole = (Point2, [f64; 2], i32);

pub fn plates() -> Vec<(&'static str, Bench)> {
    let plate = |edge: Loop, cutouts: &[Loop]| Bench::new(Region::new(&edge, cutouts), []);
    let on_circle = |index: u32| {
        let angle = FRAC_PI_8 + TAU * f64::from(index) / 8.0;
        [20.0 * angle.cos(), 20.0 * angle.sin()]
    };
    let cutouts = [
        rectangle([5.0, 5.0], [9.0, 7.0]),
        circle([20.0, 10.0], 2.5),
        half_disc([30.0, 5.0], 3.0),
        lens([40.0, 20.0]),
        slot([20.0, 20.0], [26.0, 23.0], 1.25),
    ];
    let footprints = [
        placed(footprint(&HOLES), 20.0, 15.0),
        PlacedFootprint { angle: Angle::from_degrees(37), ..placed(footprint(&HOLES), 50.0, 15.0) },
        PlacedFootprint { side: Side::Back, ..placed(footprint(&HOLES), 20.0, 40.0) },
        PlacedFootprint { side: Side::Back, angle: Angle::from_degrees(90), ..placed(footprint(&HOLES), 50.0, 40.0) },
    ];
    vec![
        ("rectangle", plate(rectangle([0.0, 0.0], [50.0, 30.0]), &[])),
        ("a side in two pieces", plate(polygon(&[[0.0, 0.0], [20.0, 0.0], [50.0, 0.0], [50.0, 30.0]]), &[])),
        ("drawn clockwise", plate(polygon(&[[0.0, 0.0], [0.0, 30.0], [50.0, 30.0], [50.0, 0.0]]), &[])),
        ("sides in all directions", plate(polygon(&[0, 1, 2, 3, 4, 5, 6, 7].map(on_circle)), &[])),
        ("round", plate(circle([10.0, -5.0], 20.0), &[])),
        ("round corners and a notch", plate(notched(), &[])),
        ("a line and an arc", plate(half_disc([3.0, 4.0], 20.0), &[])),
        ("two arcs", plate(lens([0.0, 0.0]), &[])),
        ("two halves of a circle", plate(line(halves([5.0, 5.0], 12.0)), &[])),
        ("cut-outs", plate(rectangle([0.0, 0.0], [50.0, 30.0]), &cutouts)),
        ("holes", Bench::new(Region::new(&rectangle([0.0, 0.0], [70.0, 55.0]), &[]), footprints)),
        ("500 holes", Bench::new(Region::new(&rectangle([0.0, 0.0], [104.0, 84.0]), &[]), [grid()])),
    ]
}

/// Round ones, and slots of which one stands at an angle.
const HOLES: [Hole; 4] = [
    ([-6.0, 1.0], [1.0, 1.0], 0),
    ([-3.0, 0.0], [0.6, 2.2], 0),
    ([1.0, 2.0], [3.0, 1.0], 0),
    ([5.0, -3.0], [2.5, 0.8], 30),
];

/// 500 holes of 1 mm, 4 mm apart.
pub fn grid() -> PlacedFootprint {
    let place = |index: u32| [f64::from(index % 25) * 4.0 + 4.0, f64::from(index / 25) * 4.0 + 4.0];
    let holes: Vec<Hole> = (0..500).map(|index| (place(index), [1.0, 1.0], 0)).collect();
    placed(footprint(&holes), 0.0, 0.0)
}

/// Numbered from 1.
pub fn footprint(holes: &[Hole]) -> Footprint {
    let header = header("Holes");
    let pads = holes.iter().zip(1..).map(|(([x, y], [width, height], degrees), number)| Pad {
        number: number.to_string(),
        at: point(*x, *y),
        angle: Angle::from_degrees(*degrees),
        hole: Some(Size::new(length(*width), length(*height))),
        ..header.pads[0].clone()
    });
    Footprint { pads: pads.collect(), ..header.clone() }
}

/// Counter-clockwise from the lower right corner, with a round notch in the upper side.
fn notched() -> Loop {
    line([
        arc([47.0, 3.0], [47.0, 0.0], [50.0, 3.0]),
        Segment::line([50.0, 3.0], [50.0, 27.0]),
        arc([47.0, 27.0], [50.0, 27.0], [47.0, 30.0]),
        Segment::line([47.0, 30.0], [30.0, 30.0]),
        Segment::through([30.0, 30.0], [25.0, 25.0], [20.0, 30.0]),
        Segment::line([20.0, 30.0], [3.0, 30.0]),
        arc([3.0, 27.0], [3.0, 30.0], [0.0, 27.0]),
        Segment::line([0.0, 27.0], [0.0, 3.0]),
        arc([3.0, 3.0], [0.0, 3.0], [3.0, 0.0]),
        Segment::line([3.0, 0.0], [47.0, 0.0]),
    ])
}

/// Above its middle.
pub fn half_disc([x, y]: Point2, radius: f64) -> Loop {
    let (left, right) = ([x - radius, y], [x + radius, y]);
    line([Segment::line(left, right), Segment::through(right, [x, y + radius], left)])
}

fn lens([x, y]: Point2) -> Loop {
    let (left, right) = ([x - 4.0, y], [x + 4.0, y]);
    line([Segment::through(left, [x, y - 1.5], right), Segment::through(right, [x, y + 2.0], left)])
}

fn halves([x, y]: Point2, radius: f64) -> [Segment; 2] {
    let (left, right) = ([x - radius, y], [x + radius, y]);
    [Segment::through(left, [x, y - radius], right), Segment::through(right, [x, y + radius], left)]
}

fn slot(from: Point2, to: Point2, radius: f64) -> Loop {
    let [x, y] = Segment::line(from, to).direction();
    let beside = |[at_x, at_y]: Point2, way: f64| [at_x + way * y * radius, at_y - way * x * radius];
    line([
        Segment::line(beside(from, 1.0), beside(to, 1.0)),
        arc(to, beside(to, 1.0), beside(to, -1.0)),
        Segment::line(beside(to, -1.0), beside(from, -1.0)),
        arc(from, beside(from, -1.0), beside(from, 1.0)),
    ])
}

/// Counter-clockwise.
fn arc(center: Point2, start: Point2, end: Point2) -> Segment {
    let radius = (start[0] - center[0]).hypot(start[1] - center[1]);
    Segment { kind: SegmentKind::Arc, start, end, center, radius, clockwise: false }
}
