use std::sync::Arc;

use allsmith_agent_tools::{AgentTools, LazyRenderer, ToolDispatcher, ToolOutput};
use allsmith_doc_model::Command;
use allsmith_electronics_model::{
    Symbol,
    testing::{controller, two_pins},
};
use allsmith_flat_scene::{FlatScene, View};
use allsmith_renderer::{Projection, RenderError, StandardView, ViewSpec};
use allsmith_session::{Actor, ChangeRequest, HostMode};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};

use crate::{
    drawings::sheet_with_one_view,
    electronics::{TwoResistors, two_resistors},
    support::{Bench, FAKE_PNG, part_ref},
};

fn picture(tools: &AgentTools, arguments: Value) -> Vec<u8> {
    drawn_by(tools, "render_view", arguments)
}

fn drawn_by(tools: &AgentTools, tool: &str, arguments: Value) -> Vec<u8> {
    match tools.dispatch(tool, arguments).unwrap() {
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
        let top = drawn[0].scene[0].shape.mesh().positions.iter().skip(2).step_by(3).copied().fold(f32::MIN, f32::max);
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
fn really_drawing(bench: &Bench) -> AgentTools {
    let renderer = Arc::new(LazyRenderer::default());
    AgentTools::new(bench.session.clone(), bench.jobs.clone(), bench.simulations.clone(), renderer)
}

#[test]
fn t_seam_17_the_real_renderer_draws_a_valid_png() {
    let bench = Bench::new();
    let made = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let tools = really_drawing(&bench);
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

#[test]
fn t_tools_14_pages_and_boards_are_drawn_as_they_are_now_in_every_host() {
    for host in [HostMode::App, HostMode::Headless] {
        let bench = Bench::hosted_by(host);
        let TwoResistors { circuit, board } = two_resistors(&bench);
        let draw = |arguments: Value| {
            assert_eq!(drawn_by(&bench.tools, "render_sheet", arguments), FAKE_PNG);
            bench.renderer.sheets.lock().unwrap().pop().unwrap()
        };
        let names = |scene: &FlatScene| scene.pieces.iter().map(|piece| piece.name.clone()).collect::<Vec<_>>();

        let (page, size) = draw(json!({ "sheet": { "type": "circuit", "id": circuit } }));
        assert!(!page.pieces.is_empty());
        assert_eq!(size, (1024, 768));

        let (before, _) = draw(json!({ "sheet": { "type": "board", "id": board } }));
        let place = json!({ "type": "place", "component": "R1", "at": [10, 15] });
        bench.change("edit_board", json!({ "board": board, "edits": [place] }));
        let (after, _) = draw(json!({ "sheet": { "type": "board", "id": board } }));
        assert_ne!(before.pieces, after.pieces, "R1 has got its place");
        assert!(names(&after).iter().any(|name| name == "open connections"));

        let layers = json!(["B.Cu", "F.Mask", "Edge.Cuts"]);
        let chosen =
            json!({ "type": "board", "id": board, "layers": layers, "top": "F.Mask", "open_connections": false });
        let area = json!({ "min": [5, 10], "max": [15, 20] });
        let (part, size) = draw(json!({ "sheet": chosen, "area": area, "width": 300, "height": 200 }));
        assert_eq!((part.view, size), (View { min: [5.0, 10.0], max: [15.0, 20.0] }, (300, 200)));
        assert_eq!(names(&part), ["Edge.Cuts/outline", "F.Mask/openings"]);
    }
}

#[test]
fn t_tools_14_what_cannot_be_drawn_is_refused_with_the_reason() {
    let bench = Bench::new();
    let TwoResistors { circuit, board } = two_resistors(&bench);
    let missing = json!("00000000-0000-0000-0000-00000000dead");
    let sheet = json!({ "type": "board", "id": board });
    for (arguments, code) in [
        (json!({ "sheet": { "type": "board", "id": missing } }), "NOT_FOUND"),
        (json!({ "sheet": { "type": "circuit", "id": circuit, "page": missing } }), "NOT_FOUND"),
        (json!({ "sheet": { "type": "board", "id": board, "layers": ["F.Cuts"] } }), "INVALID_ARGS"),
        (json!({ "sheet": { "type": "circuit", "id": circuit, "layers": [] } }), "INVALID_ARGS"),
        (json!({ "sheet": sheet, "area": { "min": [5, 5], "max": [5, 9] } }), "INVALID_ARGS"),
        (json!({ "sheet": sheet, "area": { "min": [5, 5], "max": [9, 1] } }), "INVALID_ARGS"),
    ] {
        let error = bench.call("render_sheet", arguments.clone()).unwrap_err();
        assert_eq!(error.code, code, "{arguments}: {error}");
    }
    assert!(bench.renderer.sheets.lock().unwrap().is_empty());
}

#[test]
fn t_tools_14_the_real_renderer_draws_a_valid_png() {
    let bench = Bench::new();
    let TwoResistors { circuit, board } = two_resistors(&bench);
    let tools = really_drawing(&bench);
    let draw = |sheet: Value| drawn_by(&tools, "render_sheet", json!({ "sheet": sheet, "width": 200, "height": 100 }));
    let page = draw(json!({ "type": "circuit", "id": circuit }));
    let board = draw(json!({ "type": "board", "id": board }));
    for png in [&page, &board] {
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&png[12..24], b"IHDR\0\0\0\xc8\0\0\0\x64", "200 x 100 pixels");
    }
    assert_ne!(page, board);
}

const RESISTOR: &str = "Resistor_SMD:R_0603_1608Metric";

fn flat(bench: &Bench, sheet: Value) -> FlatScene {
    assert_eq!(drawn_by(&bench.tools, "render_sheet", json!({ "sheet": sheet })), FAKE_PNG);
    bench.renderer.sheets.lock().unwrap().pop().unwrap().0
}

#[test]
fn t_tools_29_a_drawing_is_shown_as_it_is_now() {
    for host in [HostMode::App, HostMode::Headless] {
        let bench = Bench::hosted_by(host);
        let (part, drawing, _) = sheet_with_one_view(&bench);
        let sheet = json!({ "type": "drawing", "id": drawing });
        let before = flat(&bench, sheet.clone());
        assert_eq!((before.background, before.view.min), ([255; 4], [0.0, 0.0]));
        let strokes = |scene: &FlatScene| scene.pieces[0].strokes.len();
        bench.change("delete_item", json!({ "item": part_ref(&part) }));
        assert_ne!(strokes(&flat(&bench, sheet)), strokes(&before), "it says that the view cannot be drawn");
        let empty = bench.change("add_drawing", json!({ "name": "Empty" }))["drawing"].clone();
        assert!(strokes(&flat(&bench, json!({ "type": "drawing", "id": empty }))) > 0, "its border");
    }
}

#[test]
fn t_tools_29_symbols_and_footprints_are_shown_from_the_library_and_as_corrected() {
    let bench = Bench::new();
    two_resistors(&bench);
    let names = |scene: &FlatScene| scene.pieces.iter().flat_map(|piece| piece.items.clone()).collect::<Vec<_>>();
    let symbol = flat(&bench, json!({ "type": "symbol", "name": "Device:MCU" }));
    assert!(names(&symbol).contains(&"pin:5".to_owned()), "{:?}", names(&symbol));

    let footprint = |from: &str| flat(&bench, json!({ "type": "footprint", "name": RESISTOR, "from": from }));
    assert_eq!(footprint("library"), footprint("project"));
    let edits = json!([{ "type": "pad", "index": 0, "size": [1.0, 1.2] }]);
    bench.change("edit_electronic_part", json!({ "kind": "footprint", "name": RESISTOR, "edits": edits }));
    assert_ne!(footprint("library"), footprint("project"));
    assert_eq!(footprint("library"), flat(&bench, json!({ "type": "footprint", "name": RESISTOR })));
}

#[test]
fn t_tools_29_each_unit_of_a_symbol_is_shown_on_its_own() {
    let bench = Bench::new();
    let units = [two_pins("Dual", "U").units, controller().units].concat();
    let dual = Symbol { units, source: None, ..two_pins("Dual", "U") };
    let commands = vec![Command::AddSymbol { symbol: Arc::new(dual) }];
    bench.session.apply(ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None }).unwrap();
    let pins = |unit: Value| {
        let scene = flat(&bench, json!({ "type": "symbol", "name": "Dual", "from": "project", "unit": unit }));
        let items = scene.pieces.iter().flat_map(|piece| piece.items.clone());
        items.collect::<std::collections::BTreeSet<_>>().len()
    };
    assert_eq!((pins(Value::Null), pins(json!(1)), pins(json!(2))), (2, 2, 5));
    for (sheet, code) in [
        (json!({ "type": "symbol", "name": "Dual", "from": "project", "unit": 3 }), "NOT_FOUND"),
        (json!({ "type": "symbol", "name": "Dual", "from": "project", "unit": 0 }), "NOT_FOUND"),
        (json!({ "type": "symbol", "name": "Dual" }), "INVALID_ARGS"),
        (json!({ "type": "symbol", "name": "Device:Nothing" }), "NOT_FOUND"),
        (json!({ "type": "footprint", "name": RESISTOR, "from": "project" }), "NOT_FOUND"),
        (json!({ "type": "drawing", "id": "00000000-0000-0000-0000-00000000dead" }), "NOT_FOUND"),
    ] {
        let error = bench.call("render_sheet", json!({ "sheet": sheet })).unwrap_err();
        assert_eq!(error.code, code, "{sheet}: {error}");
    }
}
