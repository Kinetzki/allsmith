//! Areas that keep something out.

use std::sync::Arc;

use allsmith_electronics_model::*;
use allsmith_electronics_state::{BoardItem, PlacedFootprint};
use allsmith_flat_view::board;

use crate::support::{
    assert_near,
    boards::{keepout_area, lay, layers, rectangle, showing, with_areas, with_footprints},
    items, mm, names, piece, strokes,
};

#[test]
fn a_keep_out_area_is_hatched_inside_its_outline() {
    let mut keepout = keepout_area(&["F.Cu", "B.Cu", "F.Mask"], rectangle([10.0, 10.0], [13.0, 12.0]));
    keepout.cutouts = vec![rectangle([11.0, 10.5], [12.0, 11.25])];
    let item = BoardItem::Area(keepout.id).to_string();
    let state = with_areas([keepout], []);
    let scene = board(&state, &showing(&["*.Cu", "F.Mask"]));
    let expected = [
        [10.0, 10.0, 13.0, 10.0, 0.0],
        [13.0, 10.0, 13.0, 12.0, 0.0],
        [13.0, 12.0, 10.0, 12.0, 0.0],
        [10.0, 12.0, 10.0, 10.0, 0.0],
        [11.0, 10.5, 12.0, 10.5, 0.0],
        [12.0, 10.5, 12.0, 11.25, 0.0],
        [12.0, 11.25, 11.0, 11.25, 0.0],
        [11.0, 11.25, 11.0, 10.5, 0.0],
        [10.0, 11.0, 11.0, 12.0, 0.0],
        [10.0, 10.0, 11.0, 11.0, 0.0],
        [11.25, 11.25, 12.0, 12.0, 0.0],
        [11.0, 10.0, 11.5, 10.5, 0.0],
        [12.0, 11.0, 13.0, 12.0, 0.0],
        [12.0, 10.0, 13.0, 11.0, 0.0],
    ];
    assert_eq!(names(&scene), ["B.Cu/keep-outs", "F.Mask/openings", "F.Cu/keep-outs"]);
    for (drawn, color) in scene.pieces.iter().zip([[77, 127, 196, 255], [216, 100, 255, 102], [200, 52, 52, 255]]) {
        assert_near(&strokes(drawn, &item), &expected);
        assert_eq!(drawn.color, color);
    }
}

#[test]
fn a_footprint_brings_its_keep_out_areas_along() {
    let keepout = Keepout {
        layers: layers(&["F.Cu"]),
        outline: rectangle([0.0, 0.0], [3.0, 2.0]),
        forbids: Forbidden { areas: true, ..Forbidden::default() },
    };
    let mut footprint = testing::chip("Antenna");
    footprint.pads.clear();
    footprint.keepouts = vec![keepout];
    let placed = lay(footprint, mm(20.0, 10.0));
    let turned = PlacedFootprint { side: Side::Back, angle: Angle::from_degrees(90), ..placed.clone() };
    // On the back, y is mirrored before the turn, so x and y change places.
    let cases = [
        (
            placed,
            "F.Cu/keep-outs",
            vec![
                [20.0, 10.0, 23.0, 10.0, 0.0],
                [23.0, 10.0, 23.0, 12.0, 0.0],
                [23.0, 12.0, 20.0, 12.0, 0.0],
                [20.0, 12.0, 20.0, 10.0, 0.0],
                [20.0, 11.0, 21.0, 12.0, 0.0],
                [20.0, 10.0, 22.0, 12.0, 0.0],
                [21.0, 10.0, 23.0, 12.0, 0.0],
                [22.0, 10.0, 23.0, 11.0, 0.0],
            ],
        ),
        (
            turned,
            "B.Cu/keep-outs",
            vec![
                [20.0, 10.0, 20.0, 13.0, 0.0],
                [20.0, 13.0, 22.0, 13.0, 0.0],
                [22.0, 13.0, 22.0, 10.0, 0.0],
                [22.0, 10.0, 20.0, 10.0, 0.0],
                [20.0, 12.0, 21.0, 13.0, 0.0],
                [20.0, 11.0, 22.0, 13.0, 0.0],
                [20.0, 10.0, 22.0, 12.0, 0.0],
                [21.0, 10.0, 22.0, 11.0, 0.0],
            ],
        ),
    ];
    for (placed, name, expected) in cases {
        let item = BoardItem::Footprint(placed.owner).to_string();
        let scene = board(&with_footprints([placed]), &showing(&["*.Cu"]));
        assert_eq!(names(&scene), [name]);
        assert_eq!(items(&scene.pieces[0]), [item.as_str()]);
        assert_near(&strokes(&scene.pieces[0], &item), &expected);
    }
}

#[test]
fn nothing_is_hatched_that_any_cutout_takes_away() {
    let mut keepout = keepout_area(&["F.Cu"], rectangle([0.0, 0.0], [6.0, 6.0]));
    // Both reach beyond the outline, and they overlap.
    let cutouts = [[-1.0, 2.0, 4.0, 4.0], [3.0, 3.0, 8.0, 5.0]];
    keepout.cutouts = cutouts.iter().map(|[x1, y1, x2, y2]| rectangle([*x1, *y1], [*x2, *y2])).collect();
    let item = BoardItem::Area(keepout.id).to_string();
    let scene = board(&with_areas([keepout], []), &showing(&["F.Cu"]));
    let drawn = strokes(piece(&scene, "F.Cu/keep-outs"), &item);
    let hatching = &drawn[12..];
    let contains = |[x1, y1, x2, y2]: [f64; 4], [x, y]: [f64; 2]| x1 < x && x < x2 && y1 < y && y < y2;
    for [x1, y1, x2, y2, _] in hatching {
        let middle = [(x1 + x2) / 2.0, (y1 + y2) / 2.0];
        assert!(contains([0.0, 0.0, 6.0, 6.0], middle), "{middle:?} is outside");
        assert!(!cutouts.iter().any(|cutout| contains(*cutout, middle)), "{middle:?} is cut out");
    }
    let through_corner: Vec<_> = hatching.iter().filter(|[x, y, ..]| x == y).copied().collect();
    assert_near(&through_corner, &[[0.0, 0.0, 2.0, 2.0, 0.0], [5.0, 5.0, 6.0, 6.0, 0.0]]);
}

#[test]
fn hatching_gets_wider_before_it_gets_too_much() {
    let mut state = with_areas([keepout_area(&["*.Cu"], rectangle([-1000.0, -1000.0], [1000.0, 1000.0]))], []);
    Arc::make_mut(&mut state.board).copper_layers = 32;
    let scene = board(&state, &showing(&["*.Cu"]));
    assert_eq!(scene.pieces.len(), 32);
    // On one layer there would be 4,000 lines. All of them together stay at the limit of 50,000.
    let count = scene.pieces[0].strokes.len() - 4;
    assert!((1000..=50_000 / 32).contains(&count), "{count}");
}
