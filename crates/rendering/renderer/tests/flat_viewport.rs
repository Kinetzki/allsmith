mod support;

use std::sync::Arc;

use allsmith_flat_scene::{FlatScene, Pen, Piece, SceneUpdate, View};
use allsmith_renderer::{FlatViewport, RenderError};
use support::{rectangle, scene, showing};

const COLOR: [u8; 4] = [200, 52, 52, 255];
const NAN: f64 = f64::NAN;

fn dot(name: &str) -> Arc<Piece> {
    let mut pen = Pen::new(name, COLOR);
    pen.item(name).stroke([0.0, 0.0], [0.0, 0.0], 10.0);
    pen.finish().unwrap()
}

fn is_near([x, y]: [f64; 2], expected: [f64; 2]) -> bool {
    (x - expected[0]).abs() < 1e-9 && (y - expected[1]).abs() < 1e-9
}

#[track_caller]
fn assert_shows(viewport: &FlatViewport, middle: [f64; 2], pixel: f64) {
    let [at, beside] = [viewport.position(200.0, 200.0), viewport.position(201.0, 199.0)];
    assert!(is_near(at, middle), "{at:?} is in the middle, not {middle:?}");
    assert!(is_near(beside, [at[0] + pixel, at[1] + pixel]), "{beside:?} is one pixel beside {at:?}, not {pixel} mm");
}

#[test]
fn the_first_scene_is_fitted_and_later_ones_keep_the_camera() {
    let mut viewport = showing(scene([dot("a")]));
    assert_shows(&viewport, [0.0, 0.0], 1.0);
    viewport.pan(10.0, 5.0);
    assert_shows(&viewport, [-10.0, 5.0], 1.0);

    let elsewhere = FlatScene { view: View { min: [1000.0, 0.0], max: [1038.0, 19.0] }, ..scene([dot("b")]) };
    viewport.update(elsewhere.clone().into()).unwrap();
    assert_shows(&viewport, [-10.0, 5.0], 1.0);
    viewport.fit();
    assert_shows(&viewport, [1019.0, 9.5], 0.1);

    viewport.clear();
    assert!(viewport.marks().is_empty() && viewport.pick(200.0, 200.0).is_empty());
    viewport.update(scene([dot("a")]).into()).unwrap();
    assert_shows(&viewport, [0.0, 0.0], 1.0);
}

#[test]
fn the_whole_view_is_visible_in_every_shape_of_picture() {
    for (width, height, corner) in [(800.0, 400.0, [-400.0, 200.0]), (400.0, 800.0, [-200.0, 400.0])] {
        let mut viewport = FlatViewport::default();
        viewport.resize(width, height, 2.0);
        viewport.update(scene([dot("a")]).into()).unwrap();
        assert!(is_near(viewport.position(0.0, 0.0), corner), "{width} x {height}");
    }
}

#[test]
fn what_is_to_be_shown_waits_until_there_is_a_size() {
    let mut viewport = FlatViewport::default();
    viewport.update(scene([dot("a")]).into()).unwrap();
    viewport.show(30.0, 40.0, 5.0, false);
    assert!(viewport.pick(0.0, 0.0).is_empty(), "nothing is visible yet");
    for (width, height) in [(0.0, 0.0), (400.0, 0.0), (NAN, 400.0), (-400.0, 400.0)] {
        viewport.resize(width, height, 1.0);
    }
    viewport.resize(400.0, 400.0, 1.0);
    assert_shows(&viewport, [30.0, 40.0], 1.0);

    viewport.resize(0.0, 0.0, 1.0);
    viewport.show(30.0, 40.0, 19.0, true);
    viewport.resize(400.0, 400.0, 1.0);
    assert_shows(&viewport, [30.0, 40.0], 0.1);

    viewport.resize(0.0, 0.0, 1.0);
    viewport.show(1.0, 2.0, 3.0, true);
    viewport.fit();
    viewport.resize(400.0, 400.0, 1.0);
    assert_shows(&viewport, [0.0, 0.0], 1.0);
}

#[test]
fn a_new_size_keeps_the_middle_and_the_scale() {
    let mut viewport = showing(scene([dot("a")]));
    viewport.zoom(2.0, 200.0, 200.0);
    viewport.pan(-20.0, 0.0);
    viewport.resize(1000.0, 600.0, 1.5);
    assert!(is_near(viewport.position(500.0, 300.0), [10.0, 0.0]));
    assert!(is_near(viewport.position(502.0, 300.0), [11.0, 0.0]));
    viewport.resize(0.0, 0.0, 1.5);
    viewport.resize(400.0, 400.0, NAN);
    assert_shows(&viewport, [10.0, 0.0], 0.5);
}

#[test]
fn the_place_under_the_pointer_stays_while_zooming() {
    let mut viewport = showing(scene([dot("a")]));
    for (factor, pixel) in [(4.0, 0.25), (0.5, 0.5), (1e9, 1e-3), (1e-9, 20.0)] {
        let before = viewport.position(320.0, 90.0);
        viewport.zoom(factor, 320.0, 90.0);
        assert!(is_near(viewport.position(320.0, 90.0), before), "after zooming {factor} times");
        let [left, right] = [100.0, 101.0].map(|x| viewport.position(x, 0.0)[0]);
        assert!((right - left - pixel).abs() < 1e-9, "one pixel is {} mm, not {pixel}", right - left);
    }
}

#[test]
fn a_scene_that_shrinks_does_not_make_the_next_zoom_jump() {
    let mut viewport = showing(scene([dot("a")]));
    viewport.zoom(0.1, 200.0, 200.0);
    let small = FlatScene { view: View { min: [0.0; 2], max: [3.8; 2] }, ..scene([dot("a")]) };
    viewport.update(small.into()).unwrap();
    viewport.zoom(0.9, 200.0, 200.0);
    assert_shows(&viewport, [0.0, 0.0], 10.0);
    viewport.zoom(2.0, 200.0, 200.0);
    assert_shows(&viewport, [0.0, 0.0], 5.0);
}

#[test]
fn showing_a_place_zooms_out_only_as_far_as_needed() {
    let mut viewport = showing(scene([dot("a")]));
    viewport.show(100.0, -50.0, 20.0, false);
    assert_shows(&viewport, [100.0, -50.0], 1.0);
    viewport.zoom(100.0, 200.0, 200.0);
    viewport.show(7.0, 8.0, 19.0, false);
    assert_shows(&viewport, [7.0, 8.0], 0.1);
}

#[test]
fn showing_a_place_from_close_by_zooms_in_and_out() {
    let mut viewport = showing(scene([dot("a")]));
    for (x, y, radius, pixel) in [(100.0, -50.0, 19.0, 0.1), (7.0, 8.0, 38.0, 0.2), (7.0, 9.0, 0.0, 1e-3)] {
        viewport.show(x, y, radius, true);
        assert_shows(&viewport, [x, y], pixel);
    }
}

#[test]
fn numbers_that_make_no_sense_do_not_move_the_camera() {
    let mut viewport = showing(scene([dot("a")]));
    for bad in [NAN, f64::INFINITY, f64::NEG_INFINITY] {
        viewport.pan(bad, 0.0);
        viewport.pan(0.0, bad);
        viewport.zoom(bad, 0.0, 0.0);
        viewport.zoom(2.0, bad, 0.0);
        viewport.zoom(2.0, 0.0, bad);
        for is_close in [false, true] {
            viewport.show(bad, 0.0, 1.0, is_close);
            viewport.show(0.0, bad, 1.0, is_close);
            viewport.show(9.0, 9.0, bad, is_close);
        }
        assert!(viewport.pick(bad, 200.0).is_empty());
    }
    for factor in [0.0, -1.0] {
        viewport.zoom(factor, 0.0, 0.0);
    }
    for _ in 0..3 {
        viewport.pan(f64::MAX, f64::MAX);
    }
    viewport.show(9.0, 9.0, f64::MAX, true);
    assert_shows(&viewport, [0.0, 0.0], 1.0);
}

#[test]
fn t_render_10_a_scene_that_is_not_right_is_refused_as_a_whole() {
    type Damage = fn(&mut Piece);
    let damages: [(&str, Damage); 9] = [
        ("uses corner 4, but has only 4", |piece| piece.triangles[1] = [0, 2, 4]),
        ("uses item 1, but has only 1", |piece| piece.stroke_items[0] = [1]),
        ("uses item 7, but has only 1", |piece| piece.triangle_items[1] = [7]),
        ("not finite", |piece| piece.strokes[0][4] = f32::NAN),
        ("not finite", |piece| piece.strokes[0][0] = f32::NEG_INFINITY),
        ("not finite", |piece| piece.corners[3][1] = f32::INFINITY),
        ("1 strokes, but the items of 0", |piece| piece.stroke_items.clear()),
        ("1 strokes, but the items of 2", |piece| piece.stroke_items.push([0])),
        ("2 triangles, but the items of 1", |piece| piece.triangle_items.truncate(1)),
    ];
    let sound = pad("pad");
    let damaged = damages.map(|(reason, damage)| {
        let mut piece = Piece::clone(&sound);
        damage(&mut piece);
        (reason, SceneUpdate::from(scene([dot("a"), Arc::new(piece)])))
    });
    let views =
        [[0.0, 0.0], [0.0, -1.0], [0.0, NAN], [NAN, 1.0], [0.0, f64::INFINITY], [0.0, 1e39]].map(|[min, max]| {
            let view = View { min: [0.0, min], max: [1.0, max] };
            ("the part to be shown is empty or not finite", SceneUpdate { view, ..scene([dot("a")]).into() })
        });
    let update = SceneUpdate::from(scene([dot("a"), sound]));
    let mut other = Pen::new("a", COLOR);
    other.stroke([1.0; 2], [2.0; 2], 0.0);
    let other = other.finish().unwrap();
    let [first, second] = [&update.order[0], &update.order[1]].map(Clone::clone);
    let [dot_piece, pad_piece] = [&update.pieces[0], &update.pieces[1]].map(Arc::clone);
    let with = |order: Vec<_>, pieces: Vec<_>| SceneUpdate { order, pieces, ..update.clone() };
    let orders = [
        ("piece \"pad\" is missing", with(vec![first.clone(), second.clone()], vec![dot_piece.clone()])),
        ("piece \"a\" is missing or has another mark", with(vec![("a".into(), other.mark)], vec![])),
        ("piece \"a\" is missing or has another mark", with(vec![first.clone()], vec![other])),
        ("piece \"a\" is listed twice", with(vec![first.clone(), first.clone()], vec![])),
        ("piece \"pad\" was sent twice", with(vec![second], vec![pad_piece.clone(), pad_piece.clone()])),
        ("piece \"pad\" was sent, but is not listed", with(vec![first], vec![pad_piece])),
    ];

    let mut viewport = showing(scene([dot("kept"), dot("a")]));
    viewport.pan(1.0, 1.0);
    let before = viewport.marks();
    for (reason, update) in damaged.into_iter().chain(views).chain(orders) {
        let refusal = viewport.update(update).unwrap_err();
        assert!(matches!(refusal, RenderError::BadScene(_)), "{refusal:?}");
        let message = refusal.to_string();
        assert!(message.starts_with("the drawing cannot be shown: ") && message.contains(reason), "{message}");
        assert_eq!(viewport.marks(), before, "after {message}");
        assert_eq!(viewport.pick(201.0, 201.0), ["a", "kept"], "after {message}");
        assert_shows(&viewport, [-1.0, 1.0], 1.0);
    }
}

fn pad(name: &str) -> Arc<Piece> {
    let mut pen = Pen::new(name, COLOR);
    rectangle(pen.item("pad"), [-20.0, -10.0], [20.0, 10.0]);
    pen.stroke([0.0; 2], [1.0; 2], 0.5);
    pen.finish().unwrap()
}

#[test]
fn t_render_10_empty_scenes_and_pieces_are_shown() {
    let nothing = Piece { strokes: vec![], stroke_items: vec![], triangles: vec![], ..Piece::clone(&pad("nothing")) };
    let nothing = Piece { triangle_items: vec![], corners: vec![], items: vec![], ..nothing };
    for pieces in [vec![], vec![Arc::new(nothing)]] {
        let mut viewport = showing(scene(pieces));
        viewport.set_highlight(Some("pad".to_owned()), vec!["other".to_owned()]);
        assert!(viewport.pick(200.0, 200.0).is_empty());
        assert_shows(&viewport, [0.0, 0.0], 1.0);
    }
}

/// Coordinates that are finite but absurd must not end in a panic.
#[test]
fn t_render_10_the_largest_numbers_are_harmless() {
    let huge = f64::from(f32::MAX);
    let mut pen = Pen::new("huge", COLOR);
    rectangle(pen.item("huge"), [-huge; 2], [huge; 2]);
    pen.stroke([-huge; 2], [huge; 2], huge).stroke([huge; 2], [huge; 2], -huge);
    let mut viewport = showing(FlatScene { view: View { min: [-huge; 2], max: [huge; 2] }, ..scene(pen.finish()) });
    assert_eq!(viewport.pick(200.0, 200.0), ["huge"]);
    viewport.zoom(1e30, 200.0, 200.0);
    viewport.show(huge, huge, huge, true);
    viewport.pan(1e6, 1e6);
    assert_eq!(viewport.pick(200.0, 200.0), ["huge"]);
}

#[test]
fn only_changed_pieces_have_to_be_sent() {
    let before = scene([dot("a"), pad("b")]);
    let mut viewport = showing(before.clone());
    let marks = before.pieces.iter().map(|piece| (piece.name.clone(), piece.mark)).collect();
    assert_eq!(viewport.marks(), marks);

    let after = scene([dot("c"), dot("a")]);
    let update = after.update_for(&viewport.marks());
    assert_eq!(update.pieces.iter().map(|piece| &piece.name).collect::<Vec<_>>(), ["c"]);
    viewport.update(update).unwrap();
    assert_eq!(viewport.pick(200.0, 200.0), ["a", "c"]);
}
