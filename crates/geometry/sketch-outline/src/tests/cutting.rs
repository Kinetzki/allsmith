//! Holes that are cut out of a plate of 100 x 60 mm with a round opening of 20 mm at (30, 30).

use std::f64::consts::PI;

use allsmith_doc_model::Point2;

use super::{area, of};
use crate::{Loop, Region, Segment, regions::nest};

fn plate() -> Region {
    let corners = [[0.0, 0.0], [100.0, 0.0], [100.0, 60.0], [0.0, 60.0]];
    let edge = of((0..4).map(|index| Segment::line(corners[index], corners[(index + 1) % 4])));
    Region::new(&edge, &[circle([30.0, 30.0], 10.0)])
}

fn circle(center: Point2, radius: f64) -> Loop {
    of([Segment::circle(center, radius)])
}

/// Level, with half a circle at each end.
fn slot([x, y]: Point2, length: f64, radius: f64) -> Loop {
    let end = x + length;
    of([
        Segment::line([x, y - radius], [end, y - radius]),
        Segment::through([end, y - radius], [end + radius, y], [end, y + radius]),
        Segment::line([end, y + radius], [x, y + radius]),
        Segment::through([x, y + radius], [x - radius, y], [x, y - radius]),
    ])
}

#[test]
fn a_hole_has_to_lie_wholly_inside() {
    let cases = [
        ("free", circle([60.0, 30.0], 5.0), true),
        ("free slot", slot([60.0, 30.0], 20.0, 2.0), true),
        ("less than 1e-5 mm from the edge", circle([94.999_995, 30.0], 5.0), false),
        ("more than that", circle([94.999_98, 30.0], 5.0), true),
        ("touches the edge", circle([95.0, 30.0], 5.0), false),
        ("reaches over the edge", circle([98.0, 30.0], 5.0), false),
        ("slot with an end outside", slot([90.0, 30.0], 20.0, 2.0), false),
        ("slot across the whole plate", slot([-10.0, 50.0], 120.0, 2.0), false),
        ("beside the plate", circle([120.0, 30.0], 5.0), false),
        ("around the plate", circle([50.0, 30.0], 90.0), false),
        ("in the opening", circle([30.0, 30.0], 5.0), false),
        ("touches the opening from within", circle([35.0, 30.0], 5.0), false),
        ("over the edge of the opening", circle([40.0, 30.0], 3.0), false),
        ("touches the opening", circle([45.0, 30.0], 5.0), false),
        ("slot over the opening", slot([10.0, 30.0], 40.0, 2.0), false),
        ("around the opening", circle([30.0, 30.0], 15.0), false),
        ("beside the opening, where only the boxes meet", circle([40.0, 40.0], 3.0), true),
    ];
    for (name, hole, fits) in cases {
        let (cut, left_out) = plate().cut(std::slice::from_ref(&hole));
        assert_eq!(left_out.is_empty(), fits, "{name}");
        assert_eq!(cut.cutouts.len(), 1 + usize::from(fits), "{name}");
        let removed = if fits { Region::new(&hole, &[]).area() } else { 0.0 };
        assert!((cut.area() - (6000.0 - 100.0 * PI - removed)).abs() < 1e-9, "{name}: {}", cut.area());
        assert_eq!(cut.crossing(), None, "{name}");
    }
}

#[test]
fn the_first_of_several_holes_that_meet_stays() {
    let first = || circle([60.0, 30.0], 5.0);
    let cases = [
        ("the same again", vec![first(), first()], vec![1]),
        ("overlap", vec![first(), circle([66.0, 30.0], 5.0)], vec![1]),
        ("touch", vec![first(), circle([70.0, 30.0], 5.0)], vec![1]),
        ("within", vec![first(), circle([60.0, 30.0], 2.0)], vec![1]),
        ("around", vec![first(), circle([60.0, 30.0], 8.0)], vec![1]),
        ("a chain", vec![first(), circle([66.0, 30.0], 5.0), circle([74.0, 30.0], 5.0)], vec![1]),
        ("apart", vec![first(), circle([80.0, 30.0], 5.0)], vec![]),
    ];
    for (name, holes, expected) in cases {
        let (cut, left_out) = plate().cut(&holes);
        assert_eq!(left_out, expected, "{name}");
        assert_eq!(cut.cutouts.len(), 1 + holes.len() - expected.len(), "{name}");
        assert!(cut.cutouts.iter().all(|cutout| area(cutout) < 0.0), "{name}: cut-outs run clockwise");
    }
}

/// The same choice as when all loops are sorted anew for each hole.
#[test]
fn many_holes_are_chosen_as_one_by_one() {
    let mut seed = 7_u32;
    let mut next = |below: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from((seed >> 8) % below)
    };
    let holes: Vec<Loop> = (0..200)
        .map(|index| {
            let (at, radius) = ([next(1100) / 10.0 - 5.0, next(700) / 10.0 - 5.0], 0.5 + next(30) / 10.0);
            if index % 3 == 0 { slot(at, 1.0 + next(80) / 10.0, radius) } else { circle(at, radius) }
        })
        .collect();

    let plate = plate();
    let mut expected = plate.clone();
    let mut left_out = Vec::new();
    for (index, hole) in holes.iter().enumerate() {
        let cutouts: Vec<Loop> = expected.cutouts.iter().chain([hole]).cloned().collect();
        let candidate = Region::new(&expected.edge, &cutouts);
        let loops: Vec<Loop> = candidate.loops().cloned().collect();
        let is_one_plate = candidate.crossing().is_none() && nest(&loops).len() == 1;
        if is_one_plate && nest(&loops)[0].cutouts.len() == cutouts.len() {
            expected = candidate;
        } else {
            left_out.push(index);
        }
    }
    let (cut, actual) = plate.cut(&holes);
    assert_eq!(actual, left_out);
    assert_eq!(cut, expected);
    assert!((40..160).contains(&left_out.len()), "{} say little", left_out.len());
}
