//! Flat scenes drawn by the WASM build in a real browser.

use std::sync::Arc;

use allsmith_flat_scene::{FlatScene, Piece};
use serde_json::{Value, json};

use crate::{
    boards::large_board,
    support::{
        self, Scene,
        pages::{BACKGROUND, GRID_POINT, PAD, SYMBOL, TRACK, assert_colors, change, page, symbol, whole},
    },
};

/// The time one frame may take at 60 frames per second, in milliseconds.
const FRAME: f64 = 1000.0 / 60.0;

fn run_case(case: &str, backend: &str, scenes: &[Scene]) -> Value {
    support::run_case("flat-cases", case, backend, scenes)
}

fn marks(scene: &FlatScene) -> Value {
    scene.pieces.iter().map(|piece: &Arc<Piece>| (piece.name.clone(), piece.mark.to_string())).collect()
}

fn a_page_is_drawn_and_picked(backend: &str) {
    let (first, next) = (page(0.0), page(15.0));
    let scenes = [("page", whole(first.clone())), ("next", change(&first, &next)), ("strange", change(&next, &next))];
    let result = run_case("draws", backend, &scenes);
    assert_eq!(result["backend"], backend);

    let area = [0, 136, 17, 255];
    let plain = [("background", BACKGROUND), ("pad", PAD), ("track", TRACK), ("area", area), ("later", area)];
    assert_colors(&result["first"]["pixels"], plain);
    let picks =
        json!({ "background": [], "pad": ["pad"], "track": ["track", "area"], "area": ["area"], "later": ["area"] });
    assert_eq!(result["first"]["picks"], picks);
    assert_eq!(result["first"]["marks"], marks(&first));

    // Three quarters of (64, 156, 255) over the pad, three fifths of (255, 176, 46) over the track.
    let (selected, hovered) = ([98, 130, 204, 255], [184, 156, 106, 255]);
    let highlighted =
        [("background", BACKGROUND), ("pad", selected), ("track", hovered), ("area", area), ("later", area)];
    assert_colors(&result["highlighted"], highlighted);

    // Three quarters of the background over everything but the track.
    let (dim_pad, dim_area) = ([50, 25, 39, 255], [0, 46, 31, 255]);
    let lit = [("background", BACKGROUND), ("pad", dim_pad), ("track", TRACK), ("area", dim_area), ("later", dim_area)];
    assert_colors(&result["lit"], lit);

    let refused = &result["refused"];
    let says = |refusal: &str, reason: &str| refused[refusal].as_str().is_some_and(|text| text.starts_with(reason));
    assert!(says("unreadable", "the drawing cannot be read: "), "{refused}");
    assert!(says("unfit", "the drawing cannot be shown: piece \"tracks\" is missing"), "{refused}");
    assert_colors(&refused["pixels"], plain);
    assert_eq!(refused["marks"], marks(&first));

    let moved = [("background", BACKGROUND), ("pad", PAD), ("track", area), ("area", area), ("later", TRACK)];
    assert_colors(&result["next"]["pixels"], moved);
    assert_eq!(result["next"]["picks"]["later"], json!(["track", "area"]));
    assert_eq!(result["next"]["marks"], marks(&next));

    let is_at = |name: &str, [x, y]: [f64; 2]| {
        let [at_x, at_y]: [f64; 2] = serde_json::from_value(result[name].clone()).expect("a place has two numbers");
        assert!((at_x - x).abs() < 1e-9 && (at_y - y).abs() < 1e-9, "{at_x}, {at_y} is {name}");
    };
    is_at("middle", [0.0, 0.0]);
    is_at("moved", [-10.0, 5.0]);
    is_at("shown", [40.0, 0.0]);
    is_at("fitted", [0.0, 0.0]);
    assert_colors(&result["cleared"]["pixels"], plain.map(|(place, _)| (place, BACKGROUND)));
    assert_eq!(result["cleared"]["marks"], json!({}));
}

#[test]
#[ignore = "needs a browser"]
fn t_seam_33_a_flat_scene_is_drawn_and_picked_with_webgpu() {
    a_page_is_drawn_and_picked("webgpu");
}

#[test]
#[ignore = "needs a browser"]
fn t_seam_33_a_flat_scene_is_drawn_and_picked_with_webgl2() {
    a_page_is_drawn_and_picked("webgl2");
}

fn a_lost_device_is_replaced(backend: &str) {
    let result = run_case("recovers", backend, &[("page", whole(page(0.0))), ("symbol", whole(symbol()))]);
    assert_eq!(result["isAsked"], true, "{result}");
    let everything = [("pad", PAD), ("grid", GRID_POINT), ("preview", SYMBOL), ("guide", [255, 0, 0, 255])];
    assert_colors(&result["before"], everything);
    assert_eq!(result["after"], result["before"], "{result}");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_05_a_lost_webgpu_device_is_replaced_under_a_flat_scene() {
    a_lost_device_is_replaced("webgpu");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_05_a_lost_webgl2_context_is_replaced_under_a_flat_scene() {
    a_lost_device_is_replaced("webgl2");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_05_a_flat_view_that_has_lost_its_device_for_good_says_so() {
    let result = run_case("givesUp", "webgpu", &[("page", whole(page(0.0)))]);
    assert_eq!(result["isAsked"], true, "{result}");
    for error in [&result["errors"][0], &result["errors"][1]] {
        assert!(error.as_str().is_some_and(|error| error.contains("lost and did not come back")), "{result}");
    }
}

/// An update of one piece must not send the others again, and nothing may pile up.
#[test]
#[ignore = "needs a browser"]
fn t_render_07_only_what_changed_is_uploaded() {
    let (board, moved) = (large_board(0.0), large_board(0.5));
    let result = run_case("uploads", "webgpu", &[("board", whole(board.clone())), ("moved", change(&board, &moved))]);
    let bytes = |step: &str, kind: &str| result[step][kind].as_u64().expect("a number of bytes");
    // 5,000 strokes of 20 bytes, and the few numbers that every frame and every piece need.
    assert!(bytes("board", "sent") > 6_000_000, "{result}");
    assert!(bytes("panned", "sent") < 1_000, "{result}");
    assert!((100_000..101_000).contains(&bytes("moved", "sent")), "{result}");
    assert_eq!(bytes("moved", "memory"), bytes("board", "memory"), "{result}");
    assert_eq!(bytes("resized", "memory"), bytes("board", "memory"), "{result}");
    assert!(bytes("cleared", "memory") + 6_000_000 < bytes("board", "memory"), "{result}");
    assert_eq!(result["isDestroyed"], true, "{result}");
}

fn slow_frame(result: &Value) -> f64 {
    println!("{result:#}");
    result["finished"]["p95"].as_f64().expect("a frame time")
}

/// Counts a frame from the camera move until the GPU has finished it.
fn a_large_board_moves_at_60_fps(backend: &str) {
    let board = large_board(0.0);
    let strokes: usize = board.pieces.iter().map(|piece| piece.strokes.len()).sum();
    let triangles: usize = board.pieces.iter().map(|piece| piece.triangles.len()).sum();
    assert_eq!((board.pieces.len(), strokes, triangles), (30, 100_000, 200_000));
    let frame = slow_frame(&run_case("moves", backend, &[("board", whole(board))]));
    assert!(frame < FRAME, "95 % of the frames take up to {frame} ms");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_07_a_large_board_is_panned_and_zoomed_at_60_fps_with_webgpu() {
    a_large_board_moves_at_60_fps("webgpu");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_07_a_large_board_is_panned_and_zoomed_at_60_fps_with_webgl2() {
    a_large_board_moves_at_60_fps("webgl2");
}

fn a_track_is_dragged_at_60_fps(backend: &str) {
    let (board, moved) = (large_board(0.0), large_board(0.5));
    let (there, back) = (change(&board, &moved), change(&moved, &board));
    let scenes = [("board", whole(board)), ("moved", there), ("moved-back", back)];
    let frame = slow_frame(&run_case("drags", backend, &scenes));
    assert!(frame < FRAME, "95 % of the frames take up to {frame} ms");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_07_a_track_of_a_large_board_is_dragged_at_60_fps_with_webgpu() {
    a_track_is_dragged_at_60_fps("webgpu");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_07_a_track_of_a_large_board_is_dragged_at_60_fps_with_webgl2() {
    a_track_is_dragged_at_60_fps("webgl2");
}
