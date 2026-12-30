//! Items of a flat scene that stay as they are while everything else in it is dimmed.

use allsmith_flat_scene::{Color, FlatScene};

use crate::support::{
    BACKGROUND, GREEN, RED, SELECTED, YELLOW, assert_color, board, guide, names, over, photograph, pixel, scene,
    shifted, showing, surface,
};

/// Three quarters of the background.
const VEIL: Color = [0, 16, 35, 191];

#[test]
fn t_render_43_what_is_lit_stays_as_it_is_above_everything_that_is_dimmed() {
    let mut viewport = showing(board());
    let plain = photograph(&viewport);
    viewport.set_lit(names(["track"]));
    let picture = photograph(&viewport);
    // It runs below both pads and their texts.
    for x in [-90, -50, -40, 0, 40, 90] {
        assert_color(&picture, pixel(x, 0), GREEN);
    }
    for x in [-50, 50] {
        assert_color(&picture, pixel(x, 8), over(VEIL, RED));
    }
    assert_color(&picture, pixel(0, 50), BACKGROUND);

    viewport.set_lit(names(["left pad", "left text", "nowhere"]));
    let picture = photograph(&viewport);
    for (x, expected) in [(-80, over(VEIL, GREEN)), (-50, RED), (-40, YELLOW), (0, over(VEIL, GREEN))] {
        assert_color(&picture, pixel(x, 0), expected);
    }
    for (x, expected) in [(50, over(VEIL, RED)), (40, over(VEIL, YELLOW))] {
        assert_color(&picture, pixel(x, 0), expected);
    }

    viewport.set_lit(vec![]);
    assert_eq!(photograph(&viewport).difference(&plain), 0.0);
}

#[test]
fn t_render_43_the_other_layers_lie_above_what_is_lit_and_are_not_dimmed() {
    let (grid, blue) = ([132, 132, 132, 153], [0, 0, 255, 255]);
    let mut viewport = showing(scene([
        surface("lit", RED, [-50.0, -50.0], [0.0, 50.0]),
        surface("dimmed", GREEN, [0.0, -50.0], [50.0, 50.0]),
    ]));
    viewport.set_lit(names(["lit"]));
    viewport.set_grid(Some(10.0));
    let picture = photograph(&viewport);
    assert_color(&picture, pixel(-40, -1), over(grid, RED));
    assert_color(&picture, pixel(40, -1), over(grid, over(VEIL, GREEN)));

    viewport.set_grid(None);
    viewport.set_highlight(None, names(["lit", "dimmed"]));
    viewport.set_guides(vec![guide(YELLOW, [[-20.0, 0.0, 20.0, 0.0, 10.0]])]).unwrap();
    viewport.set_preview(scene([surface("symbol", blue, [-10.0, 20.0], [10.0, 40.0])]).into()).unwrap();
    let picture = photograph(&viewport);
    assert_color(&picture, pixel(-40, -20), over(SELECTED, RED));
    assert_color(&picture, pixel(40, -20), over(SELECTED, over(VEIL, GREEN)));
    for x in [-5, 5] {
        assert_color(&picture, pixel(x, 0), YELLOW);
        assert_color(&picture, pixel(x, 30), blue);
    }
}

/// A net keeps its light when a track is laid, and a component whose pads are lit can be carried away.
#[test]
fn t_render_43_what_is_lit_is_followed_into_the_next_scene_and_when_it_is_lifted() {
    let mut viewport = showing(scene([surface("area", RED, [-50.0; 2], [50.0; 2])]));
    viewport.set_lit(names(["area", "later"]));
    let next = scene([
        surface("area", RED, [-150.0, -50.0], [-100.0, 50.0]),
        surface("between", GREEN, [-50.0; 2], [50.0; 2]),
        surface("later", RED, [100.0, -50.0], [150.0, 50.0]),
    ]);
    viewport.update(next.update_for(&viewport.marks())).unwrap();
    let picture = photograph(&viewport);
    for (x, expected) in [(-125, RED), (0, over(VEIL, GREEN)), (125, RED)] {
        assert_color(&picture, pixel(x, 0), expected);
    }

    let mut viewport = showing(board());
    viewport.set_lit(names(["left pad", "right pad"]));
    viewport.lift(names(["left pad"]));
    viewport.place_preview(shifted([0.0, 50.0]));
    let picture = photograph(&viewport);
    for (at, expected) in [([-50, 50], RED), ([-50, 0], over(VEIL, GREEN)), ([-50, 8], BACKGROUND), ([50, 0], RED)] {
        assert_color(&picture, pixel(at[0], at[1]), expected);
    }
    viewport.clear_preview();
    assert_color(&photograph(&viewport), pixel(-50, 0), RED);
}

#[test]
fn t_render_43_a_page_is_dimmed_in_the_color_of_its_paper() {
    const PAPER: Color = [245, 244, 239, 255];
    let wires = [surface("wire", RED, [-50.0; 2], [0.0; 2]), surface("other", GREEN, [0.0; 2], [50.0; 2])];
    let mut viewport = showing(FlatScene { background: PAPER, ..scene(wires) });
    viewport.set_lit(names(["wire"]));
    let picture = photograph(&viewport);
    assert_color(&picture, pixel(-25, -25), RED);
    assert_color(&picture, pixel(25, 25), over([245, 244, 239, 191], GREEN));
    assert_color(&picture, pixel(25, -25), PAPER);
}

#[test]
fn t_render_43_another_scene_begins_without_light() {
    let mut viewport = showing(board());
    viewport.set_lit(names(["track"]));
    assert_eq!(viewport.pick(145.0, 200.0), ["left pad", "track"], "what is dimmed can still be picked");
    viewport.clear();
    viewport.update(board().into()).unwrap();
    assert_eq!(photograph(&viewport).difference(&photograph(&showing(board()))), 0.0);
}
