//! Previews above a flat scene: pictures of their own, and items that were lifted out of it.

use std::sync::Arc;

use allsmith_flat_scene::{FlatScene, Pen, Piece, SceneUpdate, View};
use allsmith_renderer::{FlatViewport, Pose, RenderError};

use crate::support::{
    BACKGROUND, GREEN, HOVER, RED, SELECTED, YELLOW, assert_color, assert_fills, board, names, over, photograph, pixel,
    scene, shifted, showing, surface, symbol,
};

#[test]
fn a_preview_is_mirrored_then_turned_then_moved() {
    let mut viewport = showing(scene([]));
    viewport.set_preview(symbol().into()).unwrap();
    let here = Pose { about: [10.0, 0.0], ..Pose::default() };
    let shift = [30.0, -25.0];
    let first = ([[20, 10], [60, 20]], [[20, 20], [30, 40]]);
    let quarter = ([[-10, 10], [0, 50]], [[-30, 10], [-10, 20]]);
    assert_fills(&photograph(&viewport), RED, first.0);
    let cases = [
        (here, first),
        (Pose { shift, ..here }, ([[50, -15], [90, -5]], [[50, -5], [60, 15]])),
        (Pose { degrees: 90.0, ..here }, quarter),
        (Pose { degrees: 180.0, ..here }, ([[-40, -20], [0, -10]], [[-10, -40], [0, -20]])),
        (Pose { degrees: -90.0, ..here }, ([[20, -50], [30, -10]], [[30, -20], [50, -10]])),
        (Pose { degrees: 450.0, ..here }, quarter),
        (Pose { is_mirrored: true, ..here }, ([[-40, 10], [0, 20]], [[-10, 20], [0, 40]])),
        (Pose { shift, degrees: 90.0, is_mirrored: true, ..here }, ([[20, -75], [30, -35]], [[0, -45], [20, -35]])),
        // Always counted from where it lay at first.
        (Pose::default(), first),
    ];
    for (pose, (bar, leg)) in cases {
        println!("{pose:?}");
        viewport.place_preview(pose);
        let picture = photograph(&viewport);
        assert_fills(&picture, RED, bar);
        assert_fills(&picture, GREEN, leg);
    }
}

#[test]
fn a_preview_can_be_turned_by_any_angle() {
    let mut dot = Pen::new("dot", RED);
    dot.stroke([50.0, 0.0], [50.0, 0.0], 10.0);
    let mut viewport = showing(scene([]));
    viewport.set_preview(scene(dot.finish()).into()).unwrap();
    viewport.place_preview(Pose { degrees: 30.0, about: [-50.0, 0.0], ..Pose::default() });
    let picture = photograph(&viewport);
    // 100 mm from the place that it is turned around: cos 30° = 0.866 and sin 30° = 0.5.
    assert_color(&picture, pixel(36, 50), RED);
    assert_color(&picture, pixel(36, 58), BACKGROUND);
    assert_color(&picture, pixel(50, 0), BACKGROUND);
}

/// Pages reach up to 2 m, where the numbers of the graphics device are 0.12 micrometres apart. Neither that nor a long
/// way from the library to the page may make a preview jump, here at a scale of one micrometre per pixel.
#[test]
fn far_from_the_origin_a_preview_is_still_exact() {
    let pair = |at: f64| {
        scene([
            surface("left", RED, [at - 0.125, at], [at, at + 0.125]),
            surface("right", GREEN, [at, at], [at + 0.125, at + 0.125]),
        ])
    };
    let view = View { min: [1899.9; 2], max: [1900.1; 2] };
    let mut lifting = showing(FlatScene { view, ..pair(1900.0) });
    lifting.lift(names(["left", "right"]));
    let mut placing = showing(FlatScene { view, ..scene([]) });
    placing.set_preview(pair(0.0).into()).unwrap();

    let (upper_left, upper_right) = ([[-125, 0], [0, 125]], [[0, 0], [125, 125]]);
    let lower_left = [[-125, -125], [0, 0]];
    let cases = [
        (0.0, false, upper_left, upper_right),
        (90.0, false, lower_left, upper_left),
        (0.0, true, upper_right, upper_left),
        (90.0, true, upper_left, lower_left),
    ];
    for (degrees, is_mirrored, left, right) in cases {
        for step in 0..5 {
            let by = [13 * step, -9 * step];
            let [dx, dy] = by.map(|pixels| f64::from(pixels) / 1000.0);
            let pose = Pose { shift: [dx, dy], degrees, is_mirrored, about: [1900.0; 2] };
            lifting.place_preview(pose);
            placing.place_preview(Pose { shift: [1900.0 + dx, 1900.0 + dy], about: [0.0; 2], ..pose });
            for viewport in [&lifting, &placing] {
                println!("{degrees} degrees, mirrored: {is_mirrored}, step {step}");
                let picture = photograph(viewport);
                let follow = |corners: [[i32; 2]; 2]| corners.map(|[x, y]| [x + by[0], y + by[1]]);
                assert_fills(&picture, RED, follow(left));
                assert_fills(&picture, GREEN, follow(right));
            }
        }
    }

    // Half a pixel to the right, the left edge covers one half of a pixel.
    let half = [100, 34, 44, 255];
    for step in 0..12 {
        let dx = f64::from(step) / 1000.0 + 0.0005;
        lifting.place_preview(shifted([dx, 0.0]));
        placing.place_preview(shifted([1900.0 + dx, 1900.0]));
        for viewport in [&lifting, &placing] {
            let picture = photograph(viewport);
            assert_color(&picture, pixel(step - 126, 60), BACKGROUND);
            assert_color(&picture, pixel(step - 125, 60), half);
            assert_color(&picture, pixel(step - 124, 60), RED);
        }
    }
}

#[test]
fn lifted_items_follow_the_preview_and_come_back() {
    let mut viewport = showing(board());
    let plain = photograph(&viewport);
    viewport.lift(names(["left pad", "left text", "nowhere"]));
    assert_eq!(photograph(&viewport).difference(&plain), 0.0, "they still lie where they were");

    viewport.place_preview(shifted([10.0, 50.0]));
    let picture = photograph(&viewport);
    let left = [([-55, 8], BACKGROUND), ([-55, 0], GREEN), ([-40, 0], GREEN), ([-45, 50], RED), ([-30, 50], YELLOW)];
    let right = [([25, 8], RED), ([40, 0], YELLOW)];
    for ([x, y], color) in left.into_iter().chain(right) {
        assert_color(&picture, pixel(x, y), color);
    }
    assert_fills(&picture, RED, [[-50, 40], [-10, 60]]);

    viewport.clear_preview();
    assert_eq!(photograph(&viewport).difference(&plain), 0.0, "they are back");
}

#[test]
fn copies_follow_the_preview_while_the_items_stay_as_they_are() {
    let mut viewport = showing(board());
    viewport.set_highlight(Some("left pad".to_owned()), vec![]);
    let plain = photograph(&viewport);
    viewport.copy(names(["left pad", "left text", "nowhere"]));
    viewport.place_preview(shifted([10.0, 50.0]));
    let picture = photograph(&viewport);
    assert_color(&picture, pixel(-55, 8), over(HOVER, RED));
    assert_color(&picture, pixel(-45, 50), RED);
    assert_color(&picture, pixel(-30, 50), YELLOW);
    assert_fills(&picture, RED, [[-50, 40], [-10, 60]]);
    assert_eq!(viewport.pick(145.0, 192.0), ["left pad"], "it can still be pointed at");
    assert_eq!(viewport.pick(155.0, 150.0), [""; 0], "but not its copy");

    let moved = scene([surface("left pad", GREEN, [-90.0, -10.0], [-60.0, 10.0])]);
    viewport.update(moved.update_for(&viewport.marks())).unwrap();
    let picture = photograph(&viewport);
    assert_color(&picture, pixel(-75, 8), over(HOVER, GREEN));
    assert_fills(&picture, GREEN, [[-80, 40], [-50, 60]]);

    viewport.update(board().update_for(&viewport.marks())).unwrap();
    viewport.clear_preview();
    assert_eq!(photograph(&viewport).difference(&plain), 0.0);
}

#[test]
fn a_lifted_item_has_no_highlight() {
    let mut viewport = showing(board());
    viewport.set_highlight(Some("left pad".to_owned()), names(["left pad", "right pad"]));
    viewport.lift(names(["left pad"]));
    viewport.place_preview(shifted([0.0, 50.0]));
    let picture = photograph(&viewport);
    assert_color(&picture, pixel(-55, 8), BACKGROUND);
    assert_color(&picture, pixel(-55, 0), GREEN);
    assert_color(&picture, pixel(-55, 50), RED);
    assert_color(&picture, pixel(25, 8), over(SELECTED, RED));

    viewport.set_highlight(None, names(["left pad"]));
    let picture = photograph(&viewport);
    assert_color(&picture, pixel(-55, 8), BACKGROUND);
    assert_color(&picture, pixel(-55, 50), RED);
    assert_color(&picture, pixel(25, 8), RED);

    viewport.clear_preview();
    assert_color(&photograph(&viewport), pixel(-55, 8), over(SELECTED, RED));
    viewport.set_highlight(Some("left pad".to_owned()), vec![]);
    assert_color(&photograph(&viewport), pixel(-55, 8), over(HOVER, RED));
}

#[test]
fn an_update_keeps_items_lifted_with_the_look_that_they_have_then() {
    let show = |viewport: &mut FlatViewport, scene: &FlatScene| {
        viewport.update(scene.update_for(&viewport.marks())).unwrap();
        photograph(viewport)
    };
    let pad = |color, min, max| surface("pad", color, min, max);
    let mut viewport = showing(scene([pad(RED, [-50.0; 2], [0.0; 2]), surface("other", RED, [50.0; 2], [90.0; 2])]));
    viewport.lift(names(["pad", "late"]));
    viewport.place_preview(shifted([0.0, 100.0]));

    let changed = scene([pad(GREEN, [-90.0; 2], [-60.0; 2]), surface("other", YELLOW, [50.0; 2], [90.0; 2])]);
    let picture = show(&mut viewport, &changed);
    assert_fills(&picture, GREEN, [[-90, 10], [-60, 40]]);
    assert_fills(&picture, YELLOW, [[50, 50], [90, 90]]);
    assert_color(&picture, pixel(-75, -75), BACKGROUND);
    assert_color(&picture, pixel(-25, 75), BACKGROUND);

    let gone = scene([surface("other", YELLOW, [50.0; 2], [90.0; 2])]);
    assert_eq!(show(&mut viewport, &gone).difference(&photograph(&showing(gone))), 0.0);

    let late = scene([pad(RED, [-50.0; 2], [0.0; 2]), surface("late", GREEN, [0.0, -50.0], [50.0, 0.0])]);
    let picture = show(&mut viewport, &late);
    assert_fills(&picture, RED, [[-50, 50], [0, 100]]);
    assert_fills(&picture, GREEN, [[0, 50], [50, 100]]);
    assert_color(&picture, pixel(-25, -25), BACKGROUND);

    viewport.clear_preview();
    assert_eq!(photograph(&viewport).difference(&photograph(&showing(late))), 0.0);
}

#[test]
fn a_new_preview_replaces_the_last_one_and_its_pose() {
    let mut viewport = showing(board());
    let plain = photograph(&viewport);
    viewport.lift(names(["left pad"]));
    viewport.place_preview(shifted([0.0, 50.0]));
    viewport.set_preview(symbol().into()).unwrap();
    let picture = photograph(&viewport);
    assert_fills(&picture, GREEN, [[20, 20], [30, 40]]);
    assert_color(&picture, pixel(-55, 8), RED);
    assert_color(&picture, pixel(-55, 50), BACKGROUND);

    viewport.place_preview(shifted([0.0, 50.0]));
    viewport.lift(names(["right pad", "right text"]));
    assert_eq!(photograph(&viewport).difference(&plain), 0.0, "the symbol is gone, and the pad lies where it was");
    viewport.place_preview(shifted([0.0, 50.0]));
    viewport.lift(vec![]);
    assert_eq!(photograph(&viewport).difference(&plain), 0.0);
    viewport.set_preview(symbol().into()).unwrap();
    viewport.clear_preview();
    assert_eq!(photograph(&viewport).difference(&plain), 0.0);
}

#[test]
fn background_and_view_of_a_preview_mean_nothing() {
    let mut viewport = showing(board());
    viewport.set_preview(symbol().into()).unwrap();
    let expected = photograph(&viewport);
    for view in [View { min: [5.0; 2], max: [6.0; 2] }, View { min: [f64::NAN; 2], max: [0.0; 2] }] {
        viewport.clear_preview();
        viewport.set_preview(FlatScene { background: YELLOW, view, ..symbol() }.into()).unwrap();
        assert_eq!(photograph(&viewport).difference(&expected), 0.0);
    }
}

#[test]
fn t_render_10_a_damaged_preview_changes_nothing() {
    type Damage = fn(&mut SceneUpdate);
    fn piece(scene: &mut SceneUpdate) -> &mut Piece {
        Arc::make_mut(&mut scene.pieces[1])
    }
    let damages: [(&str, Damage); 8] = [
        ("uses corner 9, but has only 4", |scene| piece(scene).triangles[0] = [0, 1, 9]),
        ("uses item 3, but has only 1", |scene| piece(scene).triangle_items[1] = [3]),
        ("not finite", |scene| piece(scene).corners[2] = [0.0, f32::NAN]),
        ("not finite", |scene| {
            let piece = piece(scene);
            piece.strokes.push([0.0, 0.0, 1.0, f32::INFINITY, 1.0]);
            piece.stroke_items.push([0]);
        }),
        ("2 triangles, but the items of 1", |scene| piece(scene).triangle_items.truncate(1)),
        ("piece \"bar\" is missing", |scene| drop(scene.pieces.remove(0))),
        ("piece \"leg\" was sent, but is not listed", |scene| drop(scene.order.pop())),
        ("piece \"bar\" was sent twice", |scene| scene.pieces.push(scene.pieces[0].clone())),
    ];
    let mut viewport = showing(board());
    for has_preview in [false, true] {
        if has_preview {
            viewport.set_preview(symbol().into()).unwrap();
        } else {
            viewport.lift(names(["left pad"]));
        }
        viewport.place_preview(shifted([0.0, 50.0]));
        let before = photograph(&viewport);
        for (reason, damage) in &damages {
            let mut scene = SceneUpdate::from(symbol());
            damage(&mut scene);
            let refusal = viewport.set_preview(scene).unwrap_err();
            assert!(matches!(&refusal, RenderError::BadScene(text) if text.contains(reason)), "{refusal:?}");
            assert_eq!(photograph(&viewport).difference(&before), 0.0, "after {refusal}");
        }
    }
}
