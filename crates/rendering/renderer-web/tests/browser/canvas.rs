//! Bodies drawn by the WASM build in a real browser.

use std::{
    collections::{HashMap, HashSet},
    path::Path,
    process::Command,
    sync::Arc,
};

use allsmith_mesh_data::{ColorRun, SceneBody, SceneShape, encode_scene};
use serde_json::{Value, json};

use crate::{
    components::{board_with_components, mountings},
    shapes::{body, cuboid, large_assembly, large_painted_assembly, moved},
    support::{self, Scene, pages::assert_colors},
};

/// 20 mm cubes, 10 mm apart. Seen from the front, "left" covers x 400 and "right" x 1200 of 1600.
fn two_cubes() -> Scene {
    let cube = || cuboid([20.0, 20.0, 20.0]);
    whole("two-cubes", &[body("left", cube()), moved(body("right", cube()), [30.0, 0.0, 0.0])])
}

fn whole(name: &'static str, bodies: &[SceneBody]) -> Scene {
    (name, encode_scene(bodies, &HashSet::new()))
}

/// One body, for a view that has its shape already.
fn without_shape(name: &'static str, body: SceneBody) -> Scene {
    let known = HashSet::from([body.shape.key()]);
    (name, encode_scene(&[body], &known))
}

fn run_case(case: &str, backend: &str, scene: Scene) -> Value {
    run_with(case, backend, &[scene])
}

fn run_with(case: &str, backend: &str, scenes: &[Scene]) -> Value {
    support::run_case("body-cases", case, backend, scenes)
}

fn color(result: &Value, name: &str) -> [i64; 4] {
    serde_json::from_value(result["pixels"][name].clone()).expect("a pixel has four channels")
}

fn bodies_are_drawn(backend: &str) {
    let result = run_case("draws", backend, two_cubes());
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
#[ignore = "needs a browser"]
fn t_seam_24_bodies_are_drawn_with_webgpu() {
    bodies_are_drawn("webgpu");
}

#[test]
#[ignore = "needs a browser"]
fn t_seam_24_bodies_are_drawn_with_webgl2() {
    bodies_are_drawn("webgl2");
}

/// The right cube goes 40 mm up. Halfway there its lower side is where its upper side was.
fn a_scene_is_pulled_apart(backend: &str) {
    let result = run_case("pullsApart", backend, two_cubes());
    let right = json!({ "body": "right", "kind": "face", "index": 0 });
    assert_eq!(result["picks"], json!({ "together": { "inside": right }, "halfway": { "above": right } }));
    let is_cube = |name: &str| color(&result, name) == color(&result, "left");
    assert_eq!(["inside", "above"].map(is_cube), [false, true], "{result}");
    assert_eq!(result["refusal"], "every beginning needs a way of 3 numbers");
}

#[test]
#[ignore = "needs a browser"]
fn t_seam_73_a_scene_is_pulled_apart_with_webgpu() {
    a_scene_is_pulled_apart("webgpu");
}

#[test]
#[ignore = "needs a browser"]
fn t_seam_73_a_scene_is_pulled_apart_with_webgl2() {
    a_scene_is_pulled_apart("webgl2");
}

/// The smaller cube stands behind the middle of the left one. Cut at 10 mm, the cubes are filled there. Cut at 25 mm,
/// the front row is gone.
fn a_view_is_hidden_and_cut(backend: &str) {
    let cube = |size: f32| cuboid([size, size, 20.0]);
    let row = [
        body("left", cube(20.0)),
        moved(body("right", cube(20.0)), [30.0, 0.0, 0.0]),
        moved(body("behind", cube(10.0)), [5.0, 30.0, 0.0]),
    ];
    let result = run_case("hidesAndCuts", backend, whole("rows", &row));
    let places = ["middle", "corner", "right"];
    let color = |step: &str, place: &str| -> [i64; 4] {
        serde_json::from_value(result[step]["pixels"][place].clone()).expect("a pixel has four channels")
    };
    // The background is not the same from top to bottom, so each place is compared with itself.
    let assert_seen = |step: &str, like: [&str; 3], picks: Value, extent: Value| {
        for (place, like) in places.into_iter().zip(like) {
            let expected = if like == "filling" { [111, 114, 118, 255] } else { color(like, place) };
            let actual = color(step, place);
            let is_equal = actual.iter().zip(expected).all(|(a, b)| (a - b).abs() <= 2);
            assert!(is_equal, "{step}, {place}: {actual:?} instead of {expected:?}");
        }
        assert_eq!(result[step]["picks"], picks, "{step}");
        assert_eq!(result[step]["extent"], extent, "{step}");
    };
    let everything = json!([0, 0, 0, 50, 40, 20]);
    let all = json!({ "middle": "left", "corner": "left", "right": "right" });
    let only_behind = json!({ "middle": "behind" });
    for place in places {
        let [face, background] = ["whole", "nothing"].map(|step| color(step, place)[0]);
        assert!(face + 20 < background, "{place}: {result}");
    }
    assert_seen("whole", ["whole"; 3], all.clone(), everything.clone());
    let without_left = json!({ "middle": "behind", "right": "right" });
    let from_behind = json!([5, 0, 0, 50, 40, 20]);
    assert_seen("hidden", ["whole", "nothing", "whole"], without_left, from_behind);
    assert_seen("cut", ["filling"; 3], json!({}), everything.clone());
    for step in ["beyond", "afterRefusals"] {
        assert_seen(step, ["whole", "nothing", "nothing"], only_behind.clone(), everything.clone());
    }
    let reasons = ["a section needs exactly 4 numbers", "rendering failed: the section has no direction or no place"];
    assert_eq!(result["refusals"], json!(reasons));
    assert_seen("closed", ["whole"; 3], all, everything);
    assert_seen("nothing", ["nothing"; 3], json!({}), json!([]));
}

#[test]
#[ignore = "needs a browser"]
fn t_seam_114_a_view_is_hidden_and_cut_with_webgpu() {
    a_view_is_hidden_and_cut("webgpu");
}

#[test]
#[ignore = "needs a browser"]
fn t_seam_114_a_view_is_hidden_and_cut_with_webgl2() {
    a_view_is_hidden_and_cut("webgl2");
}

/// Written and taken apart by the window's own scripts, as while it runs in a plain browser.
fn scene_of_the_demo() -> Vec<u8> {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let output = Command::new("node")
        .args(["--experimental-strip-types", "--no-warnings"])
        .arg(here.join("tests/browser/support/demo-scene.mjs"))
        .arg(here.join("../../../apps/desktop/src"))
        .output()
        .expect("Node.js runs");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    output.stdout
}

fn paint_is_drawn(backend: &str) {
    let run = |color, triangles| ColorRun { color, triangles };
    let mut plate = body("plate", cuboid([40.0, 20.0, 1.6]));
    // The last two triangles are the upper face. The line between them begins in its lower left corner.
    let colors = vec![run([16, 92, 50], 10), run([200, 52, 52], 1), run([52, 52, 200], 1)];
    plate.shape = Arc::new(SceneShape::new(plate.shape.mesh().clone(), colors));
    let result = run_with("showsPaint", backend, &[whole("painted", &[plate]), ("demo", scene_of_the_demo())]);

    // Worked out by hand from the light in the shader.
    let (red, blue, grey) = ([202, 58, 58, 255], [58, 58, 202, 255], [209, 217, 225, 255]);
    assert_colors(&result["pixels"], [("left", blue), ("right", red), ("demo", grey)]);
    let front = json!({ "body": "plate", "kind": "face", "index": 5 });
    assert_eq!(result["picks"], json!({ "left": front, "right": front }));
    let views = &result["views"];
    assert!(views["turned"] != views["before"] && views["back"] == views["before"], "{views}");
    assert_eq!(result["refusal"], "rendering failed: these numbers are no camera");
}

#[test]
#[ignore = "needs a browser"]
fn t_seam_93_paint_is_drawn_with_webgpu() {
    paint_is_drawn("webgpu");
}

#[test]
#[ignore = "needs a browser"]
fn t_seam_93_paint_is_drawn_with_webgl2() {
    paint_is_drawn("webgl2");
}

fn a_lost_device_is_replaced(backend: &str) {
    let result = run_case("recovers", backend, two_cubes());
    assert_eq!(result["isAsked"], true, "{result}");
    assert_eq!(result["after"], result["before"], "{result}");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_05_a_lost_webgpu_device_is_replaced() {
    a_lost_device_is_replaced("webgpu");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_05_a_lost_webgl2_context_is_replaced() {
    a_lost_device_is_replaced("webgl2");
}

/// The viewport asks for a frame, which then throws, and so does every later one.
fn a_failure_is_announced(case: &str, backend: &str, reason: &str) {
    let result = run_case(case, backend, two_cubes());
    assert_eq!(result["isAsked"], true, "{result}");
    for error in [&result["errors"][0], &result["errors"][1]] {
        assert!(error.as_str().is_some_and(|error| error.contains(reason)), "{result}");
    }
}

#[test]
#[ignore = "needs a browser"]
fn t_render_05_a_webgpu_device_that_cannot_be_replaced_is_announced() {
    a_failure_is_announced("givesUp", "webgpu", "lost and did not come back");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_05_a_webgl2_context_that_does_not_come_back_is_announced() {
    a_failure_is_announced("givesUp", "webgl2", "lost and did not come back");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_05_an_error_between_two_frames_is_announced() {
    a_failure_is_announced("fails", "webgpu", "BufferUsage");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_05_views_that_are_gone_cost_no_other_its_webgl2_context() {
    let result = run_case("outlivesOthers", "webgl2", two_cubes());
    assert_eq!(result["isLost"], false, "{result}");
    assert_ne!(result["before"], json!({ "left": [] }), "{result}");
    assert_eq!(result["after"], result["before"], "{result}");
}

/// The browser frees graphics memory only when it collects garbage, which can be much too late.
#[test]
#[ignore = "needs a browser"]
fn graphics_memory_is_released_at_once() {
    let result = run_case("releases", "webgpu", two_cubes());
    assert!(result["shown"].as_u64().is_some_and(|bytes| bytes > 40_000_000), "{result}");
    assert_eq!(result["resized"], result["shown"], "{result}");
    assert_eq!(result["updated"], result["shown"], "{result}");
    assert_eq!(result["isDestroyed"], true, "{result}");
}

/// Seen from above, a component shows the colour of its uppermost face in its middle. The colours are worked out by
/// hand from the light in the shader.
fn components_are_drawn(backend: &str) {
    let board = board_with_components(2);
    let is_can = |component: usize| mountings()[component].shape % 2 == 1;
    assert_eq!([0, 40].map(is_can), [false, true]);
    assert_eq!(mountings()[0].shape, mountings()[114].shape);
    let moved_away = moved(board[1].clone(), [0.0, 5.0, 0.0]);
    let result = run_with(
        "showsComponents",
        backend,
        &[whole("components", &board), without_shape("moved", moved_away), without_shape("unknown", stranger())],
    );
    let (black, silver, plate) = ([46, 46, 49], [207, 209, 214], [35, 95, 58]);
    // Three fifths of (28, 126, 242) over black.
    let selected = [35, 94, 165];
    for (place, expected) in [
        ("chip", black),
        ("can", silver),
        ("selected", selected),
        ("sameShape", black),
        ("left", plate),
        ("moved", black),
    ] {
        let actual = color(&result, place);
        let is_equal = actual.iter().zip(expected).all(|(a, b)| (a - b).abs() <= 2);
        assert!(is_equal, "{place}: {actual:?} instead of {expected:?}");
    }
    assert_eq!(result["refusal"], "a body has a shape that is neither in the scene buffer nor known");
    assert_eq!(color(&result, "afterRefusal"), color(&result, "moved"));
}

fn stranger() -> SceneBody {
    body("stranger", cuboid([3.0, 4.0, 5.0]))
}

#[test]
#[ignore = "needs a browser"]
fn t_render_08_components_are_drawn_with_webgpu() {
    components_are_drawn("webgpu");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_08_components_are_drawn_with_webgl2() {
    components_are_drawn("webgl2");
}

/// Counts the bytes in graphics memory and those on their way there.
#[test]
#[ignore = "needs a browser"]
fn t_render_08_a_shape_is_in_graphics_memory_once_and_as_long_as_a_body_has_it() {
    const UNIFORM: usize = 144;
    let board = board_with_components(2);
    let size_of_shape = |body: &SceneBody| {
        let mesh = body.shape.mesh();
        let segments: usize = mesh.edges.iter().map(|edge| edge.count as usize - 1).sum();
        // Position, normal and colour of each vertex, the indices, and two points for each piece of an edge.
        mesh.positions.len() / 3 * 28 + mesh.indices.len() * 4 + segments * 24
    };
    let sizes: HashMap<_, _> = board.iter().map(|body| (body.shape.key(), size_of_shape(body))).collect();
    let alike: Vec<&str> =
        board.iter().filter(|body| body.shape.key() == board[1].shape.key()).map(|body| body.id.as_str()).collect();
    let scenes = [
        whole("components", &board),
        without_shape("moved", moved(board[1].clone(), [0.0, 5.0, 0.0])),
        whole("nothing", &[]),
        ("alike", serde_json::to_vec(&alike).unwrap()),
    ];
    let result = run_with("sharesShapes", "webgpu", &scenes);
    let count = |name: &str| result[name].as_u64().expect("a number of bytes") as usize;
    assert_eq!(count("shown"), sizes.values().sum::<usize>() + board.len() * UNIFORM, "{result}");
    assert_eq!(count("sentForMoved"), UNIFORM, "{result}");
    assert_eq!(count("moved"), count("shown"), "{result}");
    assert_eq!(count("shown") - count("oneLeft"), (alike.len() - 1) * UNIFORM, "{result}");
    assert_eq!(count("oneLeft") - count("noneLeft"), UNIFORM + sizes[&board[1].shape.key()], "{result}");
    assert_eq!(count("empty"), 0, "{result}");
}

/// Counts a frame from the change that the case makes until the GPU has finished it.
fn runs_at_60_fps(case: &str, backend: &str, bodies: &[SceneBody], more: Option<Scene>) {
    let one = moved(bodies[1].clone(), [1.0, 0.0, 0.0]);
    let scenes: Vec<Scene> = [whole("bodies", bodies), without_shape("moved", one)].into_iter().chain(more).collect();
    let result = run_with(case, backend, &scenes);
    println!("{result:#}");
    let frame = result["finished"]["p95"].as_f64().expect("a frame time");
    assert!(frame < 1000.0 / 60.0, "95 % of the frames take up to {frame} ms");
}

fn orbits_at_60_fps(backend: &str, bodies: &[SceneBody]) {
    runs_at_60_fps("orbits", backend, bodies, None);
}

fn is_pulled_apart_at_60_fps(backend: &str) {
    let named = |body: SceneBody| SceneBody { id: format!("{}/0", body.id), ..body };
    let bodies: Vec<SceneBody> = large_assembly().into_iter().map(named).collect();
    let beginnings: Vec<&str> = bodies.iter().map(|body| body.id.trim_end_matches('0')).collect();
    let beginnings = serde_json::to_vec(&beginnings).unwrap();
    runs_at_60_fps("explodes", backend, &bodies, Some(("beginnings", beginnings)));
}

#[test]
#[ignore = "needs a browser"]
fn t_render_03_a_large_assembly_orbits_at_60_fps_with_webgpu() {
    orbits_at_60_fps("webgpu", &large_assembly());
}

#[test]
#[ignore = "needs a browser"]
fn t_render_03_a_large_assembly_orbits_at_60_fps_with_webgl2() {
    orbits_at_60_fps("webgl2", &large_assembly());
}

#[test]
#[ignore = "needs a browser"]
fn t_render_33_a_large_assembly_with_six_painted_plates_orbits_at_60_fps_with_webgpu() {
    orbits_at_60_fps("webgpu", &large_painted_assembly());
}

#[test]
#[ignore = "needs a browser"]
fn t_render_33_a_large_assembly_with_six_painted_plates_orbits_at_60_fps_with_webgl2() {
    orbits_at_60_fps("webgl2", &large_painted_assembly());
}

#[test]
#[ignore = "needs a browser"]
fn t_render_14_a_large_assembly_is_pulled_apart_at_60_fps_with_webgpu() {
    is_pulled_apart_at_60_fps("webgpu");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_14_a_large_assembly_is_pulled_apart_at_60_fps_with_webgl2() {
    is_pulled_apart_at_60_fps("webgl2");
}

#[test]
#[ignore = "needs a browser"]
fn t_render_41_a_section_goes_through_a_large_assembly_at_60_fps_with_webgpu() {
    runs_at_60_fps("cuts", "webgpu", &large_assembly(), None);
}

#[test]
#[ignore = "needs a browser"]
fn t_render_41_a_section_goes_through_a_large_assembly_at_60_fps_with_webgl2() {
    runs_at_60_fps("cuts", "webgl2", &large_assembly(), None);
}

#[test]
#[ignore = "needs a browser"]
fn t_render_08_a_board_with_300_components_orbits_at_60_fps_with_webgpu() {
    orbits_at_60_fps("webgpu", &board_with_components(140));
}

#[test]
#[ignore = "needs a browser"]
fn t_render_08_a_board_with_300_components_orbits_at_60_fps_with_webgl2() {
    orbits_at_60_fps("webgl2", &board_with_components(140));
}
