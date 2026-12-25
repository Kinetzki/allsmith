//! What is found under a point of a flat scene.

mod support;

use allsmith_flat_scene::{FlatScene, Pen};
use allsmith_renderer::{FlatViewport, Pose};
use support::{rectangle, scene, showing};

const COLOR: [u8; 4] = [200, 52, 52, 255];

/// The tracks, areas and pads of a board and the symbols of a page, drawn in this order.
fn crowded() -> FlatScene {
    let mut lowest = Pen::new("lowest", COLOR);
    lowest.item("back track").stroke([-150.0, -100.0], [150.0, -100.0], 3.0);
    lowest.item("back pad");
    rectangle(&mut lowest, [140.0, -140.0], [150.0, -130.0]);

    let mut areas = Pen::new("areas", [0, 0, 200, 90]);
    areas.item("area");
    rectangle(&mut areas, [-150.0, -150.0], [150.0, -50.0]);
    areas.item("body");
    rectangle(&mut areas, [-150.0, 50.0], [-100.0, 150.0]);

    let mut pads = Pen::new("pads", COLOR);
    pads.item("small pad");
    rectangle(&mut pads, [-6.0, 44.0], [6.0, 56.0]);
    pads.item("large pad");
    rectangle(&mut pads, [70.0, 20.0], [130.0, 80.0]);
    pads.item("via").stroke([0.0, -70.0], [0.0, -70.0], 12.0);

    let mut lines = Pen::new("lines", COLOR);
    lines.item("track").stroke([0.0, 50.0], [0.0, 150.0], 3.0);
    lines.item("other track").stroke([100.0, 50.0], [100.0, 150.0], 3.0);
    lines.item("front track").stroke([-150.0, -120.0], [150.0, -120.0], 3.0);
    lines.item("broad track").stroke([-150.0, -80.0], [-50.0, -80.0], 10.0);
    lines.item("pin").stroke([-100.0, 100.0], [-80.0, 100.0], 0.0);
    lines.item("wire").stroke([-97.0, 60.0], [-97.0, 90.0], 0.0);

    let mut paper = Pen::new("paper", [255, 255, 255, 20]);
    rectangle(&mut paper, [-190.0; 2], [190.0; 2]);
    scene([lowest, areas, pads, lines, paper].map(|pen| pen.finish().unwrap()))
}

/// What is under a place in a picture where one millimetre is one pixel.
fn at(viewport: &FlatViewport, [x, y]: [f64; 2]) -> Vec<String> {
    viewport.pick(200.0 + x, 200.0 - y)
}

#[test]
fn t_render_09_the_item_that_is_meant_comes_first() {
    let viewport = showing(crowded());
    let cases: [([f64; 2], &[&str]); 21] = [
        ([50.0, -60.0], &["area"]),
        ([0.0, 0.0], &[]),
        // On, near and beside a thin line over an area.
        ([50.0, -120.0], &["front track", "area"]),
        ([50.0, -123.5], &["front track", "area"]),
        ([50.0, -124.5], &["area"]),
        // The same with a line below the area.
        ([50.0, -100.0], &["back track", "area"]),
        ([50.0, -103.5], &["back track", "area"]),
        // A small pad that a track ends in: on the track, beside it, and past its end.
        ([0.0, 52.0], &["track", "small pad"]),
        ([3.0, 52.0], &["small pad", "track"]),
        ([0.0, 45.5], &["small pad"]),
        // A pad with enough room beside the track.
        ([102.0, 60.0], &["other track", "large pad"]),
        ([105.0, 60.0], &["large pad"]),
        // What is wider than a thin line is hit only where it is drawn.
        ([-100.0, -84.5], &["broad track", "area"]),
        ([-100.0, -85.5], &["area"]),
        ([5.5, -70.0], &["via", "area"]),
        ([4.5, -74.5], &["area"]),
        // Below a wide thing only thin lines are preferred.
        ([145.0, -135.0], &["area", "back pad"]),
        // A pin that ends at a body, and a wire that passes it.
        ([-90.0, 100.0], &["pin"]),
        ([-102.0, 100.0], &["pin", "body"]),
        ([-98.5, 75.0], &["wire"]),
        ([-100.5, 75.0], &["wire", "body"]),
    ];
    for (place, expected) in cases {
        assert_eq!(at(&viewport, place), expected, "at {place:?}");
    }
}

#[test]
fn t_render_09_the_nearer_of_two_thin_lines_comes_first() {
    let mut lines = Pen::new("lines", COLOR);
    lines.item("lower").stroke([-50.0, 0.0], [50.0, 0.0], 0.0);
    lines.item("upper").stroke([-50.0, 6.0], [50.0, 6.0], 0.0);
    let viewport = showing(scene(lines.finish()));
    let cases: [(f64, &[&str]); 4] =
        [(1.0, &["lower"]), (2.5, &["lower", "upper"]), (3.5, &["upper", "lower"]), (3.0, &["upper", "lower"])];
    for (y, expected) in cases {
        assert_eq!(at(&viewport, [10.0, y]), expected, "at y = {y}");
    }
}

#[test]
fn t_render_09_the_uppermost_of_equal_items_comes_first() {
    let pad = |name: &str| {
        let mut pen = Pen::new(name, COLOR);
        rectangle(pen.item(name), [-20.0; 2], [20.0; 2]);
        pen.finish().unwrap()
    };
    let mut viewport = showing(scene([pad("back"), pad("inner"), pad("front")]));
    assert_eq!(viewport.pick(200.0, 200.0), ["front", "inner", "back"]);
    let front_hidden = scene([pad("inner"), pad("back")]);
    viewport.update(front_hidden.update_for(&viewport.marks())).unwrap();
    assert_eq!(viewport.pick(200.0, 200.0), ["back", "inner"]);
}

#[test]
fn t_render_09_what_is_thin_depends_on_the_scale() {
    let mut viewport = showing(crowded());
    viewport.show(50.0, -100.0, 0.0, false);
    assert_eq!(viewport.pick(200.0, 203.0), ["back track", "area"], "3 mm wide, 3 pixels wide");
    viewport.zoom(10.0, 200.0, 200.0);
    assert_eq!(viewport.pick(200.0, 203.0), ["area", "back track"], "3 mm wide, 30 pixels wide");
    assert_eq!(viewport.pick(200.0, 217.0), ["area"], "2 pixels beside it");
}

#[test]
fn t_render_09_lifted_items_are_not_under_the_pointer() {
    let mut viewport = showing(crowded());
    viewport.lift(["area", "small pad"].map(str::to_owned).into());
    viewport.place_preview(Pose { shift: [0.0, 100.0], ..Pose::default() });
    let cases: [([f64; 2], &[&str]); 6] = [
        ([50.0, -60.0], &[]),
        ([50.0, -120.0], &["front track"]),
        ([145.0, -135.0], &["back pad"]),
        ([3.0, 52.0], &["track"]),
        ([0.0, 45.5], &[]),
        // Where the area is seen now.
        ([50.0, 0.0], &[]),
    ];
    for is_updated in [false, true] {
        if is_updated {
            viewport.update(crowded().update_for(&viewport.marks())).unwrap();
        }
        for (place, expected) in cases {
            assert_eq!(at(&viewport, place), expected, "at {place:?}, updated: {is_updated}");
        }
    }
    viewport.clear_preview();
    assert_eq!(at(&viewport, [50.0, -120.0]), ["front track", "area"]);
}

#[test]
fn t_render_09_an_item_of_several_shapes_is_found_once() {
    let mut pads = Pen::new("pads", COLOR);
    rectangle(pads.item("pad"), [-20.0, -10.0], [20.0, 10.0]);
    pads.stroke([-20.0, 0.0], [20.0, 0.0], 20.0);
    let mut masks = Pen::new("masks", COLOR);
    rectangle(masks.item("pad"), [-25.0, -15.0], [25.0, 15.0]);
    let viewport = showing(scene([pads, masks].map(|pen| pen.finish().unwrap())));
    // The middle lies on the edge that two triangles share.
    assert_eq!(viewport.pick(200.0, 200.0), ["pad"]);
}
