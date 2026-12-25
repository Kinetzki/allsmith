use std::f64::consts::TAU;

use allsmith_doc_model::{EntityId, Point2};

use super::{Draw, Drawing, round};
use crate::{Curve, Loop, Segment, SegmentKind, profile};

/// All loops of a drawing, in the order of their first curves. They must not lie inside each other.
fn separate(draw: Drawing) -> Vec<Loop> {
    profile(&draw.done()).unwrap().into_iter().map(|region| region.edge).collect()
}

fn only(draw: Drawing) -> Loop {
    let mut loops = separate(draw);
    assert_eq!(loops.len(), 1);
    loops.remove(0)
}

fn drawn(draw_loop: impl Fn(&mut Drawing)) -> Loop {
    let mut draw = Drawing::default();
    draw_loop(&mut draw);
    only(draw)
}

fn circle(center: Point2, radius: f64) -> Loop {
    drawn(|draw| {
        draw.circle(center, radius);
    })
}

fn polygon(corners: &[Point2]) -> Loop {
    drawn(|draw| {
        draw.polygon(corners);
    })
}

/// 10 x 6 mm with corners rounded by 2 mm.
fn rounded() -> Loop {
    drawn(|draw| {
        draw.line([2.0, 0.0], [8.0, 0.0]);
        draw.arc([8.0, 2.0], [8.0, 0.0], [10.0, 2.0]);
        draw.line([10.0, 2.0], [10.0, 4.0]);
        draw.arc([8.0, 4.0], [10.0, 4.0], [8.0, 6.0]);
        draw.line([8.0, 6.0], [2.0, 6.0]);
        draw.arc([2.0, 4.0], [2.0, 6.0], [0.0, 4.0]);
        draw.line([0.0, 4.0], [0.0, 2.0]);
        draw.arc([2.0, 2.0], [0.0, 2.0], [2.0, 0.0]);
    })
}

#[test]
fn loops_that_cross_or_touch_are_found_with_the_place() {
    let square = || polygon(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]]);
    let near = 0.5e-5;
    let apart = 2e-5;
    let cases = [
        ("circles inside each other", circle([0.0, 0.0], 5.0), circle([0.0, 0.0], 2.0), None),
        ("circles beside each other", circle([0.0, 0.0], 5.0), circle([9.0, 0.0], 2.0), None),
        ("circles touching from inside", circle([0.0, 0.0], 5.0), circle([3.0, 0.0], 2.0), Some([5.0, 0.0])),
        ("circles touching from outside", circle([0.0, 0.0], 5.0), circle([-4.2, 5.6], 2.0), Some([-3.0, 4.0])),
        ("circles as good as touching", circle([0.0, 0.0], 5.0), circle([0.0, 3.0 - near], 2.0), Some([0.0, 5.0])),
        ("circles hardly apart", circle([0.0, 0.0], 5.0), circle([0.0, 3.0 - apart], 2.0), None),
        ("the same circle twice", circle([0.0, 0.0], 5.0), circle([0.0, 0.0], 5.0), Some([5.0, 0.0])),
        ("a circle over a corner", square(), circle([10.0, 13.0], 5.0), Some([6.0, 10.0])),
        ("a circle touching a side", square(), circle([5.0, 2.0], 2.0), Some([5.0, 0.0])),
        ("a circle as good as touching a side", square(), circle([5.0, 2.0 + near], 2.0), Some([5.0, 0.0])),
        ("a circle hardly off a side", square(), circle([5.0, 2.0 + apart], 2.0), None),
        ("a tip on a side", square(), polygon(&[[10.0, 5.0], [15.0, 0.0], [15.0, 10.0]]), Some([10.0, 5.0])),
        ("a tip hardly off a side", square(), polygon(&[[10.0 + apart, 5.0], [15.0, 0.0], [15.0, 10.0]]), None),
        (
            "a shared piece of a side",
            square(),
            polygon(&[[10.0, 2.0], [15.0, 2.0], [15.0, 3.0], [10.0, 3.0]]),
            Some([10.0, 2.0]),
        ),
        ("beside a corner that is rounded off", rounded(), circle([9.8, 5.8], 0.1), None),
        ("in the box around a rounded corner", rounded(), circle([8.0, 4.0], 1.9), None),
        ("touching a rounded corner", rounded(), circle([8.0 + 1.2, 4.0 + 1.6], 0.0001), Some([9.2, 5.6])),
    ];
    for (name, one, other, expected) in cases {
        for (first, second) in [(&one, &other), (&other, &one)] {
            let found = first.crossing(second);
            let is_near = |[a, b]: [Point2; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 2e-4;
            let is_expected = match (found, expected) {
                (Some(found), Some(expected)) => is_near([found, expected]),
                (found, expected) => found == expected,
            };
            assert!(is_expected, "{name}: {found:?} instead of {expected:?}");
        }
    }
}

#[test]
fn a_loop_that_crosses_or_touches_itself_is_found_with_the_place() {
    let cases: [(&str, Draw, Option<Point2>); 17] = [
        (
            "one circle",
            |draw| {
                draw.circle([0.0, 0.0], 5.0);
            },
            None,
        ),
        (
            "half a disc",
            |draw| {
                draw.arc([0.0, 0.0], [5.0, 0.0], [-5.0, 0.0]);
                draw.line([-5.0, 0.0], [5.0, 0.0]);
            },
            None,
        ),
        (
            "a crescent",
            |draw| {
                draw.arc([0.0, 0.0], [4.0, 3.0], [4.0, -3.0]);
                draw.arc([4.0, 0.0], [4.0, 3.0], [4.0, -3.0]);
            },
            None,
        ),
        (
            "a circle in two halves",
            |draw| {
                draw.arc([0.0, 0.0], [5.0, 0.0], [-5.0, 0.0]);
                draw.arc([0.0, 0.0], [-5.0, 0.0], [5.0, 0.0]);
            },
            None,
        ),
        ("a line there and back", |draw| drop(draw.polygon(&[[0.0, 0.0], [10.0, 0.0]])), Some([5.0, 0.0])),
        (
            "an arc there and back",
            |draw| {
                draw.arc([0.0, 0.0], [5.0, 0.0], [-5.0, 0.0]);
                draw.arc([0.0, 0.0], [5.0, 0.0], [-5.0, 0.0]);
            },
            Some([0.0, 5.0]),
        ),
        ("a bow tie", |draw| drop(draw.polygon(&[[0.0, 0.0], [8.0, 6.0], [8.0, 0.0], [0.0, 6.0]])), Some([4.0, 3.0])),
        (
            "an arc back over the line before it",
            |draw| {
                draw.line([0.0, 0.0], [10.0, 0.0]);
                draw.arc([8.0, 1.0], [10.0, 0.0], [8.0, 1.0 - 5.0_f64.sqrt()]);
                draw.line([8.0, 1.0 - 5.0_f64.sqrt()], [0.0, -5.0]);
                draw.line([0.0, -5.0], [0.0, 0.0]);
            },
            Some([6.0, 0.0]),
        ),
        (
            "an arc back over the arc after it",
            |draw| {
                // Two circles of radius 5 that cross at (0, 0) and (6, 0).
                draw.arc([3.0, -4.0], [6.0, -8.0], [0.0, 0.0]);
                draw.arc([3.0, 4.0], [0.0, 0.0], [8.0, 4.0]);
                draw.line([8.0, 4.0], [20.0, 4.0]);
                draw.line([20.0, 4.0], [20.0, -8.0]);
                draw.line([20.0, -8.0], [6.0, -8.0]);
            },
            Some([6.0, 0.0]),
        ),
        (
            "a line back along the line before it",
            |draw| drop(draw.polygon(&[[0.0, 0.0], [10.0, 0.0], [6.0, 0.0], [6.0, 5.0]])),
            Some([6.0, 0.0]),
        ),
        (
            "an arc back along the arc before it",
            |draw| {
                draw.arc([0.0, 0.0], [5.0, 0.0], [-5.0, 0.0]);
                draw.arc([0.0, 0.0], [0.0, 5.0], [-5.0, 0.0]);
                draw.line([0.0, 5.0], [0.0, 0.0]);
                draw.line([0.0, 0.0], [5.0, 0.0]);
            },
            Some([0.0, 5.0]),
        ),
        (
            "a corner on the opposite side",
            |draw| drop(draw.polygon(&[[0.0, 0.0], [10.0, 0.0], [10.0, 5.0], [6.0, 0.0], [0.0, 5.0]])),
            Some([6.0, 0.0]),
        ),
        (
            "a narrow slit",
            |draw| {
                let below = [[0.0, 4.999_98], [0.0, 0.0], [10.0, 0.0], [10.0, 9.0], [0.0, 9.0], [0.0, 5.0]];
                draw.polygon(&[&below[..], &[[8.0, 5.0], [8.0, 4.999_98]]].concat());
            },
            None,
        ),
        ("a needle", |draw| drop(draw.polygon(&[[0.0, 0.0], [10.0, 0.0], [0.0, 0.001]])), None),
        (
            "tangent joints",
            |draw| {
                draw.line([0.0, 0.0], [10.0, 0.0]);
                draw.arc([10.0, 5.0], [10.0, 0.0], [10.0, 10.0]);
                draw.line([10.0, 10.0], [0.0, 10.0]);
                draw.arc([0.0, 5.0], [0.0, 10.0], [0.0, 0.0]);
            },
            None,
        ),
        (
            "tips between an arc and its tangents",
            |draw| {
                draw.arc([0.0, 0.0], [5.0, 0.0], [0.0, 5.0]);
                draw.line([0.0, 5.0], [5.0, 5.0]);
                draw.line([5.0, 5.0], [5.0, 0.0]);
            },
            None,
        ),
        (
            "tips as exact as the solver makes them",
            |draw| {
                draw.arc([0.0, 0.0], [5.0, 1e-6], [1e-6, 5.0]);
                draw.line([1e-6, 5.0], [5.0, 5.0 + 1e-6]);
                draw.line([5.0, 5.0 + 1e-6], [5.0, 1e-6]);
            },
            None,
        ),
    ];
    for (name, draw_loop, expected) in cases {
        let found = drawn(draw_loop).crosses_itself();
        assert_eq!(found.map(|at| at.map(round)), expected, "{name}");
    }
}

/// Numbers that look random but are the same in every run.
struct Numbers(u64);

impl Numbers {
    /// Between 0 and 1.
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn point(&mut self) -> Point2 {
        [10.0 * self.next(), 10.0 * self.next()]
    }

    fn segment(&mut self) -> Segment {
        let (start, end) = (self.point(), self.point());
        let line = Segment { kind: SegmentKind::Line, start, end, center: [0.0; 2], radius: 0.0, clockwise: false };
        let (center, radius) = (self.point(), 0.2 + 5.0 * self.next());
        let on_circle = |angle: f64| [center[0] + radius * angle.cos(), center[1] + radius * angle.sin()];
        let (first, last) = (on_circle(TAU * self.next()), on_circle(TAU * self.next()));
        let round = Segment { center, radius, clockwise: self.next() < 0.5, ..line };
        match (3.0 * self.next()) as u32 {
            0 => line,
            1 => Segment { kind: SegmentKind::Arc, start: first, end: last, ..round },
            _ => Segment { kind: SegmentKind::Circle, start: on_circle(0.0), end: on_circle(0.0), ..round },
        }
    }
}

/// The point after `share` of the way along a curve.
fn along(segment: &Segment, share: f64) -> Point2 {
    if segment.kind == SegmentKind::Line {
        return [0, 1].map(|axis| segment.start[axis] + (segment.end[axis] - segment.start[axis]) * share);
    }
    let [x, y] = segment.center;
    let angle_of = |at: Point2| (at[1] - y).atan2(at[0] - x);
    let turn = match (segment.kind, segment.clockwise) {
        (SegmentKind::Circle, _) => TAU,
        (_, false) => (angle_of(segment.end) - angle_of(segment.start)).rem_euclid(TAU),
        (_, true) => -(angle_of(segment.start) - angle_of(segment.end)).rem_euclid(TAU),
    };
    let angle = angle_of(segment.start) + turn * share;
    [x + segment.radius * angle.cos(), y + segment.radius * angle.sin()]
}

/// Looks for the lowest value between `low` and `high`, where `value` falls first and rises then.
fn lowest(value: impl Fn(f64) -> f64, mut low: f64, mut high: f64) -> f64 {
    for _ in 0..60 {
        let third = (high - low) / 3.0;
        if value(low + third) < value(high - third) { high -= third } else { low += third }
    }
    value(low.midpoint(high))
}

/// The lowest value between 0 and 1, found by trying many places and looking closer around the best of them.
fn lowest_of_all(value: impl Fn(f64) -> f64, tries: u32) -> f64 {
    let at = |index: u32| f64::from(index) / f64::from(tries);
    let tried: Vec<f64> = (0..=tries).map(|index| value(at(index))).collect();
    let is_dip = |index: &u32| {
        let index = *index as usize;
        (index == 0 || tried[index] <= tried[index - 1])
            && tried.get(index + 1).is_none_or(|next| tried[index] <= *next)
    };
    let dips = (0..=tries).filter(is_dip);
    dips.map(|index| lowest(&value, at(index.saturating_sub(1)), at((index + 1).min(tries))))
        .fold(f64::INFINITY, f64::min)
}

/// Compares the exact answer with one that only knows points along the curves.
#[test]
fn single_curves_meet_where_their_points_do() {
    let mut numbers = Numbers(1);
    let (mut meetings, mut misses) = (0, 0);
    for round in 0..150 {
        let (one, other) = (numbers.segment(), numbers.segment());
        let distance = |a: Point2, b: Point2| (a[0] - b[0]).hypot(a[1] - b[1]);
        let to_other = |share: f64| {
            let point = along(&one, share);
            lowest_of_all(|share| distance(point, along(&other, share)), 12)
        };
        let gap = lowest_of_all(to_other, 60);
        let [first, second] =
            [one, other].map(|segment| Loop { curves: vec![Curve { entity: EntityId::new(), segment }] });
        let found = first.crossing(&second);
        assert_eq!(found.is_some(), gap < 1e-5, "round {round}: {one:?} and {other:?} are {gap} apart");
        if let Some(place) = found {
            let off = [one, other].map(|curve| lowest_of_all(|share| distance(place, along(&curve, share)), 60));
            assert!(off.iter().all(|off| *off < 1.1e-5), "round {round}: {place:?} is off by {off:?}");
            meetings += 1;
        } else {
            misses += 1;
        }
    }
    assert!(meetings > 30 && misses > 30, "{meetings} meetings, {misses} misses");
}
