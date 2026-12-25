//! Everything that can lie above a flat scene at once, guides above all, and what takes no notice of it.

mod support;

use allsmith_flat_scene::Pen;
use allsmith_renderer::{FlatViewport, Pose, RenderError};
use support::{
    BACKGROUND, RED, SELECTED, YELLOW, assert_color, board, guide, names, over, photograph, pixel, scene, shifted,
    showing, surface, symbol,
};

/// All of them are translucent, so that the colour tells in which order they lie.
#[test]
fn grid_highlight_preview_and_guides_lie_above_the_scene_in_this_order() {
    let (grid, blue, white) = ([132, 132, 132, 153], [0, 0, 255, 128], [255, 255, 255, 128]);
    let mut viewport = showing(scene([surface("area", RED, [-50.0; 2], [50.0; 2])]));
    viewport.set_guides(vec![guide(white, [[-10.0, -0.5, 10.0, -0.5, 4.0]])]).unwrap();
    viewport.set_preview(scene([surface("symbol", blue, [-30.0; 2], [30.0; 2])]).into()).unwrap();
    viewport.set_highlight(None, names(["area"]));
    viewport.set_grid(Some(10.0));
    let picture = photograph(&viewport);
    let with_grid = over(grid, RED);
    let with_highlight = over(SELECTED, with_grid);
    let with_preview = over(blue, with_highlight);
    assert_color(&picture, pixel(60, -1), over(grid, BACKGROUND));
    assert_color(&picture, pixel(40, -1), with_highlight);
    assert_color(&picture, pixel(20, -1), with_preview);
    assert_color(&picture, pixel(0, -1), over(white, with_preview));

    viewport.set_highlight(None, vec![]);
    assert_color(&photograph(&viewport), pixel(40, -1), with_grid);
}

#[test]
fn guides_have_their_own_colors_and_widths() {
    let mut viewport = showing(board());
    let plain = photograph(&viewport);
    let blue = [0, 0, 255, 255];
    let across = |y: f32, width: f32| [-100.0, y, 100.0, y, width];
    viewport.set_guides(vec![guide(blue, [across(50.0, 10.0), across(0.0, 4.0)]), guide(YELLOW, [])]).unwrap();
    let picture = photograph(&viewport);
    for (y, color) in [(44, BACKGROUND), (45, blue), (54, blue), (55, BACKGROUND), (-3, RED), (-2, blue), (1, blue)] {
        assert_color(&picture, pixel(-55, y), color);
    }

    viewport.set_guides(vec![guide(YELLOW, [across(50.0, 2.0)]), guide(blue, [across(70.0, 2.0)])]).unwrap();
    let picture = photograph(&viewport);
    for (y, color) in [(45, BACKGROUND), (49, YELLOW), (50, YELLOW), (51, BACKGROUND), (69, blue), (0, RED)] {
        assert_color(&picture, pixel(-55, y), color);
    }

    viewport.set_guides(vec![]).unwrap();
    assert_eq!(photograph(&viewport).difference(&plain), 0.0);
}

#[test]
fn guides_and_lines_of_a_preview_are_as_thin_as_the_screen_allows() {
    // The guide runs through the middles of the pixels in row 200, and so does the line when it is turned and moved.
    let mut line = Pen::new("line", RED);
    line.stroke([0.5, -100.0], [0.5, 100.0], 0.0);
    let thin = guide(YELLOW, [[-100.0, -0.5, 100.0, -0.5, 0.0]]);
    for (factor, pixel_ratio) in [(1.0, 1.0), (50.0, 1.0), (0.1, 1.0), (1.0, 2.0), (50.0, 2.0)] {
        let mut viewport = FlatViewport::default();
        viewport.resize(400.0 / pixel_ratio, 400.0 / pixel_ratio, pixel_ratio);
        viewport.update(scene([]).into()).unwrap();
        viewport.zoom(factor, 200.0 / pixel_ratio, 200.5 / pixel_ratio);
        viewport.set_guides(vec![thin.clone()]).unwrap();
        let picture = photograph(&viewport);
        for (row, expected) in [(199, BACKGROUND), (200, YELLOW), (201, BACKGROUND)] {
            assert_color(&picture, (203, row), expected);
        }
        viewport.set_guides(vec![]).unwrap();
        viewport.set_preview(scene([line.clone().finish().unwrap()]).into()).unwrap();
        viewport.place_preview(Pose { degrees: 90.0, shift: [0.0, -1.0], ..Pose::default() });
        let picture = photograph(&viewport);
        for (row, expected) in [(199, BACKGROUND), (200, RED), (201, BACKGROUND)] {
            assert_color(&picture, (203, row), expected);
        }
    }
}

#[test]
fn preview_and_guides_are_only_looked_at() {
    let mut viewport = showing(board());
    let (marks, corner) = (viewport.marks(), viewport.position(0.0, 0.0));
    viewport.set_preview(scene([surface("symbol", RED, [-900.0, 20.0], [900.0, 60.0])]).into()).unwrap();
    viewport.set_guides(vec![guide(RED, [[-900.0, 80.0, 900.0, 80.0, 10.0]])]).unwrap();
    viewport.fit();
    assert_eq!((viewport.marks(), viewport.position(0.0, 0.0)), (marks, corner));
    assert!(viewport.pick(200.0, 160.0).is_empty() && viewport.pick(200.0, 120.0).is_empty());
    assert_eq!(viewport.pick(160.0, 200.0), ["left text", "left pad", "track"]);
}

#[test]
fn clearing_takes_away_everything_but_the_grid() {
    let with_grid = |scene| {
        let mut viewport = showing(scene);
        viewport.set_grid(Some(10.0));
        viewport
    };
    let mut viewport = with_grid(board());
    viewport.set_highlight(None, names(["right pad"]));
    viewport.set_guides(vec![guide(YELLOW, [[-100.0, 50.0, 100.0, 50.0, 10.0]])]).unwrap();
    viewport.lift(names(["left pad"]));
    viewport.place_preview(shifted([0.0, 50.0]));
    viewport.clear();
    assert_eq!(photograph(&viewport).difference(&photograph(&with_grid(scene([])))), 0.0);
    viewport.update(board().into()).unwrap();
    assert_eq!(photograph(&viewport).difference(&photograph(&with_grid(board()))), 0.0);
    assert_eq!(viewport.pick(145.0, 200.0), ["left pad", "track"]);
}

#[test]
fn t_render_10_damaged_guides_and_poses_change_nothing() {
    let mut viewport = showing(board());
    viewport.set_guides(vec![guide(YELLOW, [[-100.0, 50.0, 100.0, 50.0, 10.0]])]).unwrap();
    viewport.lift(names(["left pad"]));
    viewport.place_preview(Pose { shift: [0.0, 80.0], degrees: 90.0, is_mirrored: true, about: [-40.0, 0.0] });
    let before = photograph(&viewport);
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for position in 0..5 {
            let mut stroke = [1.0; 5];
            stroke[position] = bad;
            let refusal = viewport.set_guides(vec![guide(RED, [[0.0; 5]]), guide(RED, [[1.0; 5], stroke])]);
            let expected = RenderError::BadScene("a guide has a number that is not finite".to_owned());
            assert_eq!(refusal, Err(expected));
        }
    }
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e39] {
        let bad_poses = [
            Pose { degrees: bad, ..Pose::default() },
            shifted([bad, 0.0]),
            shifted([0.0, bad]),
            Pose { about: [bad, 0.0], ..Pose::default() },
            Pose { about: [0.0, bad], ..Pose::default() },
        ];
        bad_poses.into_iter().for_each(|pose| viewport.place_preview(pose));
    }
    assert_eq!(photograph(&viewport).difference(&before), 0.0);
}

/// Numbers that are finite but absurd must neither end in a panic nor stop the device from drawing the rest.
#[test]
fn t_render_10_the_largest_poses_and_guides_are_harmless() {
    let huge = f64::from(f32::MAX);
    let mut viewport = showing(board());
    let plain = photograph(&viewport);
    viewport.set_preview(symbol().into()).unwrap();
    for (degrees, is_mirrored) in [(45.0, false), (huge, true)] {
        for about in [[huge, -huge], [-huge, huge]] {
            viewport.place_preview(Pose { shift: [-huge, huge], degrees, is_mirrored, about });
            assert_eq!(photograph(&viewport).difference(&plain), 0.0);
        }
    }
    viewport.clear_preview();
    let far = f32::MAX;
    viewport.set_guides(vec![guide(YELLOW, [[far; 5], [far, far, far, far, -1.0]])]).unwrap();
    photograph(&viewport);
}
