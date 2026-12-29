//! Paint ends where the plate ends.

use std::f64::consts::PI;

use allsmith_board_surface::colors;
use allsmith_copper_geometry::testing::{layers, pad, round, size, surface_pad};
use allsmith_electronics_model::{Pad, PadKind, PadShape, Point, Side};

use crate::support::{Place, ROUNDED, add_pad, add_rectangle, add_text, cut_out, paint, scene, state};

fn through(shape: PadShape, hole: Place) -> Pad {
    let through = pad(PadKind::Through, Point::ORIGIN, shape, &["*.Cu", "*.Mask"]);
    Pad { hole: Some(size(hole[0], hole[1])), layers: layers(&["*.Cu", "*.Mask"]), ..through }
}

#[test]
fn t_surface_03_paint_ends_at_the_edge_at_cut_outs_and_at_holes() {
    let mut scene = scene(2, [40.0, 30.0]);
    cut_out(&mut scene, [15.0, 10.0], [20.0, 15.0]);
    let small = || surface_pad(PadShape::Rectangle { size: size(2.0, 1.0) });
    add_pad(&mut scene, small(), [0.0, 5.0], Side::Front);
    add_rectangle(&mut scene, "F.SilkS", [13.0, 12.0], [22.0, 13.0]);
    add_text(&mut scene, "B.SilkS", "across the cut-out", [17.5, 12.5]);
    add_pad(&mut scene, through(PadShape::Oval { size: size(3.0, 1.6) }, [2.0, 0.6]), [30.0, 5.0], Side::Front);
    add_pad(&mut scene, small(), [60.0, 5.0], Side::Front);
    // The plate has no hole here, because it would touch the edge.
    add_pad(&mut scene, through(round(3.0), [1.0, 1.0]), [30.0, 29.8], Side::Front);
    let [front, back] = paint(&state(scene));

    let gold = colors::BARE_COPPER;
    assert_eq!(front.seen([0.5, 5.0]), Some(gold));
    assert!((front.area(gold, [-5.0, 0.0], [5.0, 10.0]) - 1.0).abs() < ROUNDED, "half of the pad is on the board");
    let printed = front.area(colors::PRINTING, [10.0, 8.0], [25.0, 17.0]);
    assert!((printed - 4.0).abs() < ROUNDED, "{printed} mm² beside the cut-out");
    for (left, right) in [(5.0, 15.0), (20.0, 30.0)] {
        let printed = back.area(colors::PRINTING, [left, 8.0], [right, 17.0]);
        assert!(printed > 0.5, "{printed} mm² of text from {left} to {right}");
    }
    let around_slot = (1.4 * 1.6 + PI * 0.8 * 0.8) - (1.4 * 0.6 + PI * 0.3 * 0.3);
    for view in [&front, &back] {
        let area = view.area(gold, [27.0, 3.0], [33.0, 7.0]);
        assert!((area - around_slot).abs() < ROUNDED, "{area} mm² instead of {around_slot}");
        for nothing in [[30.0, 5.0], [17.5, 12.5], [60.0, 5.0], [-0.5, 5.0], [30.0, 30.2]] {
            assert_eq!(view.seen(nothing), None, "{nothing:?}");
        }
        assert_eq!(view.seen([30.0, 29.8]), Some(gold), "the hole is painted over");
        let corners = view.surfaces.iter().flat_map(|surface| surface.corners);
        for [x, y] in corners {
            let is_on_board = (0.0..=40.0).contains(&x) && (0.0..=30.0).contains(&y);
            let is_in_cut_out = x > 15.0 && x < 20.0 && y > 10.0 && y < 15.0;
            assert!(is_on_board && !is_in_cut_out, "[{x}, {y}]");
        }
    }
}

#[test]
fn t_surface_03_corners_of_the_edge_can_be_closer_together_than_the_picture_can_tell() {
    // So far from the origin, places in the picture are 31 nm apart.
    let [middle, right, left] = [290.899, 290.899_001, 290.898_990];
    let up = [[middle, 0.0], [middle, 6.0], [right, 6.0], [right, 11.0], [left, 11.0], [left, 17.0]];
    let edge: Vec<_> = [[0.0, 20.0], [0.0, 0.0]].into_iter().chain(up).collect();
    let mut scene = scene(2, [middle, 20.0]);
    scene.edge(&edge, &[]);
    add_rectangle(&mut scene, "F.SilkS", [-1.0, -1.0], [292.0, 21.0]);
    let [front, _] = paint(&state(scene));
    let printed = front.area(colors::PRINTING, [-1.0, -1.0], [292.0, 21.0]);
    assert!((printed - middle * (17.0 + 20.0) / 2.0).abs() < ROUNDED, "{printed} mm² are printed");
}
