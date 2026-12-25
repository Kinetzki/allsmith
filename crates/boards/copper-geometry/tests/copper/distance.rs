use allsmith_copper_geometry::distance;
use allsmith_electronics_model::{Angle, Frame, PadShape, Patch, Point, Shape};

use allsmith_copper_geometry::testing::{long, mm, polygon, round, size};

const MICROMETRE: f64 = 1_000.0;

/// Seen from the middle, which stands at `at` and is turned.
fn at(shape: PadShape, at: Point, degrees: i32) -> Patch {
    let frame = Frame::new(at, Angle::from_degrees(degrees));
    let patches = shape.patches();
    assert_eq!(patches.len(), 1, "{shape:?} is one patch");
    patches[0].placed(&frame)
}

fn disc(diameter: f64, x: f64, y: f64) -> Patch {
    at(round(diameter), mm(x, y), 0)
}

fn filled(shape: Shape) -> Patch {
    shape.patches(long(0.0), true).remove(0)
}

fn in_direction(degrees: f64, length: f64) -> [f64; 2] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [length * cos, length * sin]
}

fn check(cases: &[(&str, Patch, Patch, f64)]) {
    for (name, a, b, millimetres) in cases {
        for (order, found) in [("a, b", distance(a, b)), ("b, a", distance(b, a))] {
            let expected = millimetres * 1e6;
            assert!((found - expected).abs() < MICROMETRE, "{name} ({order}): {found} nm instead of {expected}");
            assert_eq!(found == 0.0, expected == 0.0, "{name} ({order}): {found} nm");
        }
    }
}

#[test]
fn t_copper_01_distance_between_two_shapes() {
    let oval = || at(PadShape::Oval { size: size(2.0, 1.0) }, Point::ORIGIN, 0);
    let upright_oval = || at(PadShape::Oval { size: size(1.0, 2.0) }, Point::ORIGIN, 0);
    let rounded = || at(PadShape::Rounded { size: size(2.0, 1.0), radius: long(0.2) }, Point::ORIGIN, 0);
    let rectangle = |degrees| at(PadShape::Rectangle { size: size(2.0, 1.0) }, Point::ORIGIN, degrees);
    let square = || filled(polygon(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]));
    let angle_iron = || filled(polygon(&[[0.0, 0.0], [3.0, 0.0], [3.0, 1.0], [1.0, 1.0], [1.0, 3.0], [0.0, 3.0]]));
    let along = in_direction(30.0, 3.0);
    let across = in_direction(120.0, 2.0);
    check(&[
        // The middles are 3 mm apart, as the sides of a triangle with 1.8, 2.4 and 3.
        ("circle", disc(1.0, 0.0, 0.0), disc(0.6, 1.8, 2.4), 2.2),
        ("above the straight side of an oval", oval(), disc(0.4, 0.2, 1.5), 0.8),
        // 1.2 and 1.6 from the middle of its right end, which is 2 mm.
        ("beyond the round end of an oval", oval(), disc(0.4, 1.7, 1.6), 1.3),
        ("beyond the round end of an upright oval", upright_oval(), disc(0.4, 1.6, 1.7), 1.3),
        // 0.3 and 0.4 from the middle of its corner's circle.
        ("beside the corner of a rounded rectangle", rounded(), disc(0.2, 1.1, 0.7), 0.2),
        ("above a rounded rectangle", rounded(), disc(0.2, 0.0, 1.0), 0.4),
        // 3 mm to the right of the corner and 4 mm above it.
        ("far beyond the corner of a polygon", square(), disc(0.4, 4.0, 5.0), 4.8),
        ("in the notch of a polygon", angle_iron(), disc(0.4, 2.0, 2.0), 0.8),
        ("right of a rectangle turned by 30 degrees", rectangle(30), disc(0.2, along[0], along[1]), 1.9),
        ("above a rectangle turned by 30 degrees", rectangle(30), disc(0.2, across[0], across[1]), 1.4),
        // Its upper right corner is at 1 cos 30 - 0.5 sin 30 and 1 sin 30 + 0.5 cos 30.
        ("over the corner of a rectangle turned by 30 degrees", rectangle(30), disc(0.2, 0.6160254, 1.9330127), 0.9),
    ]);
}

#[test]
fn t_copper_01_no_distance_when_they_touch_or_lie_inside() {
    let rectangle = |x, y, degrees| at(PadShape::Rectangle { size: size(2.0, 1.0) }, mm(x, y), degrees);
    let square = |side: f64| filled(polygon(&[[-side, -side], [side, -side], [side, side], [-side, side]]));
    let end = in_direction(30.0, 1.5);
    check(&[
        ("circles that touch", disc(1.0, 0.0, 0.0), disc(1.0, 0.6, 0.8), 0.0),
        ("rectangles that share an edge", rectangle(0.0, 0.0, 0), rectangle(2.0, 0.0, 0), 0.0),
        ("rectangles that share a corner", rectangle(0.0, 0.0, 0), rectangle(2.0, 1.0, 0), 0.0),
        ("a circle at the end of a turned rectangle", rectangle(0.0, 0.0, 30), disc(1.0, end[0], end[1]), 0.0),
        ("rectangles that cross without a corner inside", rectangle(0.0, 0.0, 0), rectangle(0.0, 0.0, 90), 0.0),
        ("a circle inside a rectangle", square(5.0), disc(0.2, 1.0, -2.0), 0.0),
        ("a polygon inside another", square(5.0), square(1.0), 0.0),
        ("the same shape twice", square(5.0), square(5.0), 0.0),
        ("a line through a polygon", square(5.0), Patch::line(mm(-9.0, 1.0), mm(9.0, 2.0), 1), 0.0),
    ]);
}

#[test]
fn t_copper_01_at_the_ends_of_the_largest_board() {
    let far = |x: f64, y: f64| Patch::disc(mm(x * 1_000.0, y * 1_000.0), 0);
    assert_eq!(distance(&far(-0.6, -0.8), &far(0.6, 0.8)), 2e9);
    let line = Patch::line(mm(-1_000.0, 1_000.0), mm(1_000.0, 1_000.0), 200_000);
    assert_eq!(distance(&line, &far(0.0, -1.0)), 1_999_900_000.0);
    let beside = Patch::disc(Point::nm(0, 1_000_101_000), 0);
    assert_eq!(distance(&line, &beside), 1_000.0);
}

#[test]
fn nothing_is_near_an_empty_shape() {
    let empty = Patch::polygon(Vec::new());
    assert_eq!(distance(&empty, &disc(1.0, 0.0, 0.0)), f64::INFINITY);
    assert_eq!(distance(&empty, &empty), f64::INFINITY);
}
