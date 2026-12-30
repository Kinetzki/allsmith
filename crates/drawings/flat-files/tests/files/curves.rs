//! Compares curves without minding how they are written down.

use allsmith_flat_files::{Curve, FlatFile, Point, Unit, read};

use crate::drawing::Drawing;

pub fn line(start: Point, end: Point) -> Curve {
    Curve::Line { start, end }
}

pub fn arc(center: Point, start: Point, end: Point) -> Curve {
    Curve::Arc { center, start, end }
}

pub fn circle(center: Point, radius: f64) -> Curve {
    Curve::Circle { center, radius }
}

pub fn read_as(drawing: &Drawing, unit: Option<Unit>) -> FlatFile {
    read(&drawing.bytes(), unit).unwrap()
}

/// The curves of a file that names no unit, so that all numbers stay as they are.
pub fn curves(drawing: &Drawing) -> Vec<Curve> {
    read_as(drawing, None).curves
}

fn numbers(curve: &Curve) -> Vec<f64> {
    match *curve {
        // A line is the same in both directions.
        Curve::Line { start, end } => if start < end { [start, end] } else { [end, start] }.concat(),
        Curve::Arc { center, start, end } => [center, start, end].concat(),
        Curve::Circle { center: [x, y], radius } => vec![x, y, radius],
    }
}

#[track_caller]
pub fn assert_same(found: &[Curve], expected: &[Curve]) {
    let is_same = |(a, b): (&Curve, &Curve)| {
        let (a_numbers, b_numbers) = (numbers(a), numbers(b));
        std::mem::discriminant(a) == std::mem::discriminant(b)
            && a_numbers.iter().zip(&b_numbers).all(|(a, b)| (a - b).abs() < 2e-6)
    };
    let are_same = found.len() == expected.len() && found.iter().zip(expected).all(is_same);
    assert!(are_same, "found    {found:?}\nexpected {expected:?}");
}

pub fn distance(a: Point, b: Point) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The ends of lines that follow one another, each once.
#[track_caller]
pub fn corners(curves: &[Curve]) -> Vec<Point> {
    let mut corners: Vec<Point> = Vec::new();
    for curve in curves {
        let Curve::Line { start, end } = *curve else { panic!("{curve:?} is no line") };
        assert!(corners.last().is_none_or(|last| *last == start), "{curve:?} does not follow {:?}", corners.last());
        if corners.is_empty() {
            corners.push(start);
        }
        corners.push(end);
    }
    corners
}

/// The farthest that the lines get away from a curve. `away` measures it for one point.
pub fn farthest(curves: &[Curve], away: impl Fn(Point) -> f64) -> f64 {
    const STEPS: u32 = 16;
    let corners = corners(curves);
    let along = |pair: &[Point], step: u32| {
        let share = f64::from(step) / f64::from(STEPS);
        [0, 1].map(|axis| pair[0][axis] + (pair[1][axis] - pair[0][axis]) * share)
    };
    let points = corners.windows(2).flat_map(|pair| (0..=STEPS).map(move |step| along(pair, step)));
    points.map(away).fold(0.0, f64::max)
}

/// How far a point is from an ellipse whose axes point to the right by `across` and up by `up`.
pub fn from_ellipse(at: Point, center: Point, [across, up]: [f64; 2]) -> f64 {
    let away = |t: f64| distance(at, [center[0] + across * t.cos(), center[1] + up * t.sin()]);
    let steps = (0..720).map(|step| f64::from(step).to_radians() / 2.0);
    let nearest = steps.min_by(|a, b| away(*a).total_cmp(&away(*b))).unwrap();
    let step = 0.5_f64.to_radians();
    let (mut from, mut to) = (nearest - step, nearest + step);
    for _ in 0..50 {
        let third = (to - from) / 3.0;
        if away(from + third) < away(to - third) { to -= third } else { from += third }
    }
    away(from)
}
