use allsmith_doc_model::Point2;

use super::Drawing;
use crate::{Loop, outline};

/// In millimetres (A126).
const ALLOWED: f64 = 0.005;

fn edge(draw: Drawing) -> Loop {
    outline(&draw.done()).unwrap().edge
}

/// How far the circle around `center` and the straight pieces between `corners` are apart at most. Between two corners
/// on a circle that is in the middle.
fn deviation(center: Point2, radius: f64, corners: &[Point2]) -> f64 {
    let to_center = |[x, y]: Point2| (x - center[0]).hypot(y - center[1]);
    let at_corners = corners.iter().map(|corner| (to_center(*corner) - radius).abs());
    let between = corners.windows(2).map(|ends| {
        let middle = [ends[0][0].midpoint(ends[1][0]), ends[0][1].midpoint(ends[1][1])];
        (radius - to_center(middle)).abs()
    });
    at_corners.chain(between).fold(0.0, f64::max)
}

#[test]
fn t_outline_03_straight_pieces_stay_close_to_the_curves() {
    // The fewest pieces that keep 5 µm: a full turn through 2 acos(1 - 0.005 / radius).
    for (radius, fewest) in [(0.1, 10), (500.0, 703)] {
        let mut circle = Drawing::default();
        circle.circle([12.0, 34.0], radius);
        let mut corners = edge(circle).corners();
        assert!((fewest..=fewest + 2).contains(&corners.len()), "{} pieces for a radius of {radius}", corners.len());
        corners.push(corners[0]);
        assert!(deviation([12.0, 34.0], radius, &corners) <= ALLOWED, "circle with a radius of {radius}");

        // A quarter turn, once with the arc in the direction of the outline and once against it.
        for is_hollow in [false, true] {
            let mut quarter = Drawing::default();
            quarter.arc([0.0, 0.0], [radius, 0.0], [0.0, radius]);
            let tip = if is_hollow { [radius, radius] } else { [0.0, 0.0] };
            quarter.line([0.0, radius], tip);
            quarter.line(tip, [radius, 0.0]);
            let mut corners = edge(quarter).corners();
            let tip_at = corners.iter().position(|corner| *corner == tip).unwrap();
            corners.rotate_left(tip_at + 1);
            corners.pop();
            assert!(corners.len() > fewest / 4, "{} corners for a radius of {radius}", corners.len());
            assert!(deviation([0.0, 0.0], radius, &corners) <= ALLOWED, "arc with a radius of {radius}");
        }
    }
}

#[test]
fn corners_follow_the_loop_and_the_first_is_not_repeated() {
    let mut draw = Drawing::default();
    draw.line([0.0, 0.0], [4.0, 0.0]);
    draw.line([4.0, 2.0], [4.0, 0.0]);
    draw.line([4.0, 2.0], [0.0, 2.0]);
    draw.line([0.0, 0.0], [0.0, 2.0]);
    assert_eq!(edge(draw).corners(), [[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [0.0, 2.0]]);
}

#[test]
fn the_smallest_and_flattest_curves_still_enclose_something() {
    let mut tiny = Drawing::default();
    tiny.circle([0.0, 0.0], 0.001);
    assert_eq!(edge(tiny).corners().len(), 8);

    // The arc rises 3 µm above the line.
    let mut flat = Drawing::default();
    let radius = 0.5 * (1.0 / 0.003 + 0.003);
    flat.arc([0.0, 0.003 - radius], [1.0, 0.0], [-1.0, 0.0]);
    flat.line([-1.0, 0.0], [1.0, 0.0]);
    let corners = edge(flat).corners();
    assert_eq!(corners.len(), 3);
    assert!(corners[1][0].abs() < 1e-9 && (corners[1][1] - 0.003).abs() < 1e-9, "{corners:?}");
}

#[test]
fn an_arc_through_three_quarters_keeps_its_direction() {
    let mut draw = Drawing::default();
    draw.arc([0.0, 0.0], [10.0, 0.0], [0.0, -10.0]);
    draw.line([0.0, -10.0], [0.0, 0.0]);
    draw.line([0.0, 0.0], [10.0, 0.0]);
    let corners = edge(draw).corners();
    // The missing quarter is the one below and to the right.
    assert!(corners.iter().all(|[x, y]| *x < 1e-9 || *y > -1e-9), "{corners:?}");
    assert!(corners.iter().any(|[x, y]| *x < -9.0 && y.abs() < 1.0), "{corners:?}");
}
