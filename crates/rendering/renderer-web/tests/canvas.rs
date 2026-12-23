//! The WASM build in a real browser.
#![cfg(windows)]

#[path = "../../renderer/tests/support/shapes.rs"]
#[allow(dead_code, reason = "shared with the native tests")]
mod shapes;
mod support;

use serde_json::{Value, json};
use shapes::{body, cuboid, large_assembly, moved};
use support::run_case;

/// 20 mm cubes, 10 mm apart. Seen from the front, "left" covers x 400 and "right" x 1200 of 1600.
fn two_cubes() -> Vec<allsmith_mesh_data::SceneBody> {
    let cube = || cuboid([20.0, 20.0, 20.0]);
    vec![body("left", cube()), moved(body("right", cube()), [30.0, 0.0, 0.0])]
}

fn color(result: &Value, name: &str) -> [i64; 4] {
    serde_json::from_value(result["pixels"][name].clone()).expect("a pixel has four channels")
}

fn bodies_are_drawn(backend: &str) {
    let result = run_case("draws", backend, &two_cubes());
    assert_eq!(result["backend"], backend);
    let front = |body| json!({ "body": body, "kind": "face", "index": 0 });
    assert_eq!(result["picks"], json!({ "left": front("left"), "right": front("right") }));
    assert_eq!(result["rejected"], "not a scene buffer");

    let background = color(&result, "background");
    assert!(background.iter().zip([238, 241, 245, 255]).all(|(a, b)| (a - b).abs() <= 2), "{background:?}");
    let left = color(&result, "left");
    assert!(left[..3].iter().all(|channel| (100..200).contains(channel)), "a grey body is grey: {left:?}");
    assert_eq!(color(&result, "right"), left, "equal faces look equal");
    let selected = color(&result, "selected");
    assert!(selected[2] > selected[0] + 80, "a selected face is blue: {selected:?}");
    assert_eq!(color(&result, "unselected"), left);
    assert!(color(&result, "removed")[0] > 200, "a removed body leaves the light background");
    assert_eq!(color(&result, "afterRejection"), selected, "a rejected scene changes nothing");

    let matrix: Vec<f64> = serde_json::from_value(result["viewProjection"].clone()).expect("16 numbers");
    let x_of = |x: f64| ((matrix[0] * x + matrix[12]) + 1.0) / 2.0 * 1600.0;
    assert!((x_of(25.0) - 800.0).abs() < 0.1, "the middle of the scene is in the middle of the picture");
}

#[test]
fn t_seam_24_bodies_are_drawn_with_webgpu() {
    bodies_are_drawn("webgpu");
}

#[test]
fn t_seam_24_bodies_are_drawn_with_webgl2() {
    bodies_are_drawn("webgl2");
}

fn a_lost_device_is_replaced(backend: &str) {
    let result = run_case("recovers", backend, &two_cubes());
    assert_eq!(result["isAsked"], true, "{result}");
    assert_eq!(result["after"], result["before"], "{result}");
}

#[test]
fn t_render_05_a_lost_webgpu_device_is_replaced() {
    a_lost_device_is_replaced("webgpu");
}

#[test]
fn t_render_05_a_lost_webgl2_context_is_replaced() {
    a_lost_device_is_replaced("webgl2");
}

/// The viewport asks for a frame, which then throws, and so does every later one.
fn a_failure_is_announced(case: &str, backend: &str, reason: &str) {
    let result = run_case(case, backend, &two_cubes());
    assert_eq!(result["isAsked"], true, "{result}");
    for error in [&result["errors"][0], &result["errors"][1]] {
        assert!(error.as_str().is_some_and(|error| error.contains(reason)), "{result}");
    }
}

#[test]
fn t_render_05_a_webgpu_device_that_cannot_be_replaced_is_announced() {
    a_failure_is_announced("givesUp", "webgpu", "lost and did not come back");
}

#[test]
fn t_render_05_a_webgl2_context_that_does_not_come_back_is_announced() {
    a_failure_is_announced("givesUp", "webgl2", "lost and did not come back");
}

#[test]
fn t_render_05_an_error_between_two_frames_is_announced() {
    a_failure_is_announced("fails", "webgpu", "BufferUsage");
}

/// The browser frees graphics memory only when it collects garbage, which can be much too late.
#[test]
fn graphics_memory_is_released_at_once() {
    let result = run_case("releases", "webgpu", &two_cubes());
    assert!(result["shown"].as_u64().is_some_and(|bytes| bytes > 40_000_000), "{result}");
    assert_eq!(result["resized"], result["shown"], "{result}");
    assert_eq!(result["updated"], result["shown"], "{result}");
    assert_eq!(result["isDestroyed"], true, "{result}");
}

/// Counts a frame from the camera move until the GPU has finished it.
fn a_large_assembly_orbits_at_60_fps(backend: &str) {
    let result = run_case("orbits", backend, &large_assembly());
    println!("{result:#}");
    let frame = result["finished"]["p95"].as_f64().expect("a frame time");
    assert!(frame < 1000.0 / 60.0, "95 % of the frames take up to {frame} ms");
}

#[test]
fn t_render_03_a_large_assembly_orbits_at_60_fps_with_webgpu() {
    a_large_assembly_orbits_at_60_fps("webgpu");
}

#[test]
fn t_render_03_a_large_assembly_orbits_at_60_fps_with_webgl2() {
    a_large_assembly_orbits_at_60_fps("webgl2");
}
