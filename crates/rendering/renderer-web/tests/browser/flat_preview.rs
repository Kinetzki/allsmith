//! What follows the pointer above a flat scene, drawn by the WASM build in a real browser.

use allsmith_flat_scene::Color;
use serde_json::{Value, json};

use crate::{
    boards::large_board,
    support::{
        self, Scene,
        pages::{BACKGROUND, GRID_POINT, PAD, SYMBOL, TRACK, assert_colors, change, page, symbol, whole},
    },
};

const FIRST_GUIDE: Color = [255, 0, 0, 255];
const SECOND_GUIDE: Color = [0, 255, 255, 255];
const AREA: Color = [0, 136, 17, 255];

fn run_case(case: &str, backend: &str, scenes: &[Scene]) -> Value {
    support::run_case("preview-cases", case, backend, scenes)
}

fn everything_follows_the_pointer(backend: &str) {
    let (first, next) = (page(0.0), page(15.0));
    let scenes = [
        ("page", whole(first.clone())),
        ("symbol", whole(symbol())),
        ("next", change(&first, &next)),
        ("strange", change(&next, &next)),
    ];
    let result = run_case("follows", backend, &scenes);
    assert_eq!(result["backend"], backend);

    let guides = [("first", FIRST_GUIDE), ("second", SECOND_GUIDE), ("above", SECOND_GUIDE)];
    let around = [("background", BACKGROUND), ("grid", GRID_POINT), ("unplaced", BACKGROUND)];
    let with_symbol = [("pad", PAD), ("carried", BACKGROUND), ("preview", SYMBOL), ("later", AREA)];
    let with_pad = |track| [("pad", BACKGROUND), ("carried", PAD), ("preview", BACKGROUND), ("later", track)];
    for (pixels, content) in [
        (&result["placed"], with_symbol),
        (&result["lifted"]["pixels"], with_pad(AREA)),
        (&result["updated"]["pixels"], with_pad(TRACK)),
        (&result["refused"]["pixels"], with_pad(TRACK)),
        (
            &result["dropped"]["pixels"],
            [("pad", PAD), ("carried", BACKGROUND), ("preview", BACKGROUND), ("later", TRACK)],
        ),
    ] {
        assert_colors(pixels, guides);
        assert_colors(pixels, around);
        assert_colors(pixels, content);
    }
    let gone = [("first", BACKGROUND), ("second", BACKGROUND), ("above", PAD), ("grid", BACKGROUND), ("pad", PAD)];
    assert_colors(&result["plain"], gone);

    assert_eq!(result["lifted"]["picks"], json!([[], []]));
    assert_eq!(result["updated"]["picks"], json!([[], []]));
    assert_eq!(result["dropped"]["picks"], json!([["pad"], []]));

    let refused = &result["refused"];
    let says = |refusal: &Value, reason: &str| refusal.as_str().is_some_and(|text| text.starts_with(reason));
    assert!(says(&refused["unreadable"], "the drawing cannot be read: "), "{refused}");
    assert!(says(&refused["unfit"], "the drawing cannot be shown: piece \"pads\" is missing"), "{refused}");
    assert!(
        says(&refused["endless"], "the drawing cannot be shown: a guide has a number that is not finite"),
        "{refused}"
    );
    let misfits = refused["misfits"].as_object().expect("the answers to guides that do not fit together");
    assert_eq!(misfits.len(), 8, "{refused}");
    assert!(misfits.values().all(|refusal| says(refusal, "guides need 4 bytes for each colour")), "{refused}");

    // 20 mm fill 95 % of the 900 pixels from the bottom to the top.
    assert_eq!(result["close"]["middle"], json!([40, 0]));
    let pixel = result["close"]["pixel"].as_f64().expect("the size of a pixel");
    assert!((pixel - 20.0 / 855.0).abs() < 1e-9, "one pixel is {pixel} mm");
    let on_area = [("point", [79, 134, 86, 255]), ("place of the point in a picture upside down", AREA)];
    assert_colors(&result["close"]["pixels"], on_area);
}

#[test]
#[ignore = "needs a browser"]
fn t_seam_33_preview_guides_and_grid_are_drawn_with_webgpu() {
    everything_follows_the_pointer("webgpu");
}

#[test]
#[ignore = "needs a browser"]
fn t_seam_33_preview_guides_and_grid_are_drawn_with_webgl2() {
    everything_follows_the_pointer("webgl2");
}

/// While something is carried, only its pose and the guides are sent, and nothing piles up.
#[test]
#[ignore = "needs a browser"]
fn t_render_07_what_is_carried_is_uploaded_once() {
    let (board, moved) = (large_board(0.0), large_board(0.5));
    let result = run_case("sends", "webgpu", &[("board", whole(board.clone())), ("moved", change(&board, &moved))]);
    let bytes = |step: &str, kind: &str| result[step][kind].as_u64().expect("a number of bytes");
    // 500 strokes of 24 bytes, then 5,000 of 20 bytes, and the few numbers that every frame needs.
    assert!((12_000..12_500).contains(&bytes("carried", "sent")), "{result}");
    assert!((100_000..101_000).contains(&bytes("updated", "sent")), "{result}");
    assert_eq!(bytes("dropped", "memory"), bytes("board", "memory"), "{result}");
}

/// Compares finished frames in milliseconds: carrying 20 components with 500 connection lines over a grid, and panning
/// the board without any of that.
fn components_are_carried_as_fast_as_the_board_is_panned(backend: &str) {
    let result = run_case("carries", backend, &[("board", whole(large_board(0.0)))]);
    println!("{result:#}");
    let time = |step: &str, kind: &str| result[step][kind].as_f64().expect("a time");
    let extra = time("carried", "median") - time("panned", "median");
    assert!(extra <= 1.0, "a frame takes {extra} ms longer");
    assert!(time("lift", "p95") <= 10.0, "lifting takes {} ms", time("lift", "p95"));
    for step in ["place", "guides"] {
        assert!(time(step, "mean") <= 0.3, "{step} takes {} ms", time(step, "mean"));
    }
}

#[test]
#[ignore = "needs a browser"]
fn t_render_07_components_of_a_large_board_are_dragged_at_60_fps_with_webgpu() {
    components_are_carried_as_fast_as_the_board_is_panned("webgpu");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_07_components_of_a_large_board_are_dragged_at_60_fps_with_webgl2() {
    components_are_carried_as_fast_as_the_board_is_panned("webgl2");
}
