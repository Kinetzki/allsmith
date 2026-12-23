use std::sync::Arc;

use allsmith_agent_tools::{AgentTools, LazyRenderer, ToolDispatcher, ToolOutput};
use allsmith_renderer::{Projection, RenderError, StandardView, ViewSpec};
use allsmith_session::HostMode;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

use crate::support::{Bench, FAKE_PNG, part_ref};

fn picture(tools: &AgentTools, arguments: Value) -> Vec<u8> {
    match tools.dispatch("render_view", arguments).unwrap() {
        ToolOutput::Image { png_base64 } => STANDARD.decode(png_base64).unwrap(),
        ToolOutput::Json { value } => panic!("not a picture: {value}"),
    }
}

#[test]
fn t_tools_05_the_current_revision_is_drawn_in_every_host() {
    for host in [HostMode::App, HostMode::Headless] {
        let bench = Bench::hosted_by(host);
        let made = bench.add_box("Plate", [40.0, 20.0, 10.0]);
        let kind = json!({ "type": "extrude", "sketch": made.sketch, "distance": 25 });
        bench.change("edit_feature", json!({ "part": made.part, "feature": made.extrude, "kind": kind }));
        assert_eq!(picture(&bench.tools, json!({ "model": part_ref(&made.part) })), FAKE_PNG);

        let drawn = bench.renderer.drawn.lock().unwrap();
        let isometric = ViewSpec::Fit { from: StandardView::Isometric, projection: Projection::Orthographic };
        assert_eq!((drawn[0].view, drawn[0].size), (isometric, (1024, 768)));
        let top = drawn[0].scene[0].mesh.positions.iter().skip(2).step_by(3).copied().fold(f32::MIN, f32::max);
        assert_eq!(top, 25.0);
    }
}

#[test]
fn t_tools_05_assemblies_are_drawn_too() {
    let bench = Bench::new();
    let made = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let assembly = bench.change("add_assembly", json!({ "name": "Pair" }))["assembly"].clone();
    let add = json!({ "type": "add_instance", "instance": { "part": made.part } });
    bench.change("edit_assembly", json!({ "assembly": assembly, "edits": [add, add] }));
    let arguments = json!({
        "model": { "type": "assembly", "id": assembly }, "from": "front", "perspective": true, "width": 64, "height": 32,
    });
    picture(&bench.tools, arguments);
    let drawn = bench.renderer.drawn.lock().unwrap();
    let front = ViewSpec::Fit { from: StandardView::Front, projection: Projection::Perspective };
    assert_eq!((drawn[0].scene.len(), drawn[0].view, drawn[0].size), (2, front, (64, 32)));
}

#[test]
fn t_tools_05_a_computer_without_graphics_gets_a_clear_error() {
    let bench = Bench::new();
    let made = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let failing = |failure| {
        *bench.renderer.failure.lock().unwrap() = Some(failure);
        bench.call("render_view", json!({ "model": part_ref(&made.part) })).unwrap_err()
    };
    let error = failing(RenderError::Unavailable("adapter X".into()));
    assert_eq!(error.code, "RENDER_UNAVAILABLE");
    assert!(!error.message.contains("adapter X"));
    assert_eq!(failing(RenderError::BadSize { width: 5000, height: 1 }).code, "INVALID_ARGS");
}

/// Uses the graphics card, or the software renderer of Windows when there is none.
#[test]
fn t_seam_17_the_real_renderer_draws_a_valid_png() {
    let bench = Bench::new();
    let made = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let tools = AgentTools::new(bench.session.clone(), Arc::new(LazyRenderer::default()));
    let draw = |from: &str| {
        picture(&tools, json!({ "model": part_ref(&made.part), "from": from, "width": 200, "height": 100 }))
    };
    let (front, top) = (draw("front"), draw("top"));
    for png in [&front, &top] {
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[12..24], b"IHDR\0\0\0\xc8\0\0\0\x64", "200 x 100 pixels");
        assert!(png.ends_with(b"IEND\xaeB`\x82"));
    }
    assert_ne!(front, top);
    let too_large = json!({ "model": part_ref(&made.part), "width": 4097 });
    assert_eq!(tools.dispatch("render_view", too_large).unwrap_err().code, "INVALID_ARGS");
}
