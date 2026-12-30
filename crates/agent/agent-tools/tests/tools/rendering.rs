use std::{io::Cursor, sync::Arc};

use allsmith_agent_tools::{AgentTools, LazyRenderer, ToolDispatcher, ToolOutput};
use allsmith_doc_model::Command;
use allsmith_electronics_model::{
    Symbol,
    testing::{controller, two_pins},
};
use allsmith_flat_scene::{FlatScene, View};
use allsmith_renderer::{Projection, RenderError, Section, StandardView, ViewSpec};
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

/// An assembly of a base, 40 by 20 by 10 mm, with a lid of 5 mm on it.
pub fn base_and_lid(bench: &Bench) -> Value {
    let [base, lid] = [("Base", 10.0), ("Lid", 5.0)].map(|(name, height)| bench.add_box(name, [40.0, 20.0, height]));
    let assembly = bench.change("add_assembly", json!({ "name": "Box" }))["assembly"].clone();
    let on_top = json!({ "translation": [0, 0, 10], "rotation": [0, 0, 0, 1] });
    let edits = json!([
        { "type": "add_instance", "instance": { "part": base.part, "grounded": true } },
        { "type": "add_instance", "instance": { "part": lid.part, "placement": on_top } },
    ]);
    bench.change("edit_assembly", json!({ "assembly": assembly, "edits": edits }));
    json!({ "type": "assembly", "id": assembly })
}

#[test]
fn t_tools_38_an_assembly_is_drawn_as_far_apart_as_asked() {
    for host in [HostMode::App, HostMode::Headless] {
        let bench = Bench::hosted_by(host);
        let model = base_and_lid(&bench);
        let before = bench.state();
        let heights_seen = |arguments: Value| {
            picture(&bench.tools, arguments);
            let drawn = bench.renderer.drawn.lock().unwrap().pop().unwrap();
            (drawn.view, drawn.scene.iter().map(|body| body.transform[14]).collect::<Vec<_>>())
        };
        let projection = Projection::Orthographic;
        let front = ViewSpec::Fit { from: StandardView::Front, projection };
        let left_out = json!({ "model": model, "from": "front" });
        assert_eq!(heights_seen(left_out), (front, vec![0.0, 10.0]));
        for (exploded, lid) in [(0.0, 10.0), (0.5, 11.0), (1.0, 12.0)] {
            let arguments = json!({ "model": model, "from": "front", "exploded": exploded });
            assert_eq!(heights_seen(arguments), (front, vec![0.0, lid]), "at {exploded}");
        }
        let camera = json!({ "eye": [0, -90, 5], "target": [0, 0, 5] });
        let look = ViewSpec::Look { eye: [0.0, -90.0, 5.0], target: [0.0, 0.0, 5.0], up: [0.0, 0.0, 1.0], projection };
        let close = json!({ "model": model, "camera": camera, "exploded": 1 });
        assert_eq!(heights_seen(close), (look, vec![0.0, 12.0]), "the camera stays where it was put");
        assert_eq!(bench.state(), before);
    }
}

#[test]
fn t_tools_38_only_an_assembly_is_pulled_apart_and_no_further_than_fully() {
    let bench = Bench::new();
    let (assembly, part) = (base_and_lid(&bench), part_ref(&bench.add_box("Plate", [40.0, 20.0, 10.0]).part));
    let board = json!({ "type": "board", "id": two_resistors(&bench).board });
    for (model, exploded, reason) in [
        (&assembly, -0.1, "exploded must be between 0"),
        (&assembly, 1.1, "exploded must be between 0"),
        (&part, 0.5, "exploded: only an assembly"),
        (&board, 0.5, "exploded: only an assembly"),
    ] {
        let error = bench.call("render_view", json!({ "model": model, "exploded": exploded })).unwrap_err();
        assert_eq!((&*error.code, error.message.contains(reason)), ("INVALID_ARGS", true), "{model}: {error}");
    }
    assert!(bench.renderer.drawn.lock().unwrap().is_empty());
    assert_eq!(picture(&bench.tools, json!({ "model": part, "exploded": 0 })), FAKE_PNG, "as if it were left out");
}

/// The ids of the base and the lid.
fn instances(bench: &Bench) -> [Value; 2] {
    let assembly = &bench.snapshot().project.assemblies[0];
    [0, 1].map(|index| json!(assembly.instances[index].id))
}

/// Calls `render_view` for a model.
fn with(model: &Value, mut more: Value) -> Value {
    more["model"] = model.clone();
    more
}

#[test]
fn t_tools_111_instances_of_an_assembly_are_left_out() {
    for host in [HostMode::App, HostMode::Headless] {
        let bench = Bench::hosted_by(host);
        let model = base_and_lid(&bench);
        let ([base, lid], before) = (instances(&bench), bench.state());
        for (chosen, heights) in [
            (json!({ "hide": [], "only": [] }), &[0.0, 10.0][..]),
            (json!({ "hide": [lid] }), &[0.0]),
            (json!({ "only": [lid] }), &[10.0]),
            (json!({ "only": [lid, base] }), &[0.0, 10.0]),
            (json!({ "only": [lid], "exploded": 1 }), &[12.0]),
            (json!({ "hide": [base, lid] }), &[]),
        ] {
            assert_eq!(picture(&bench.tools, with(&model, chosen.clone())), FAKE_PNG);
            let drawn = bench.renderer.drawn.lock().unwrap().pop().unwrap();
            let drawn_at: Vec<f32> = drawn.scene.iter().map(|body| body.transform[14]).collect();
            assert_eq!((&*drawn_at, drawn.section), (heights, None), "{chosen}");
        }
        assert_eq!(bench.state(), before);
        assert!(bench.host.window.shown.lock().unwrap().is_empty(), "the window shows what it did");
    }
}

#[test]
fn t_tools_111_only_instances_that_are_there_can_be_left_out() {
    let bench = Bench::new();
    let assembly = base_and_lid(&bench);
    let [base, lid] = instances(&bench);
    let part = part_ref(&bench.add_box("Plate", [40.0, 20.0, 10.0]).part);
    let board = json!({ "type": "board", "id": two_resistors(&bench).board });
    let missing = "00000000-0000-0000-0000-00000000dead";
    for (model, chosen, code, reason) in [
        (&assembly, json!({ "hide": [lid, missing] }), "NOT_FOUND", missing),
        (&assembly, json!({ "only": [missing] }), "NOT_FOUND", missing),
        (&assembly, json!({ "hide": [lid], "only": [base] }), "INVALID_ARGS", "either hide or only"),
        (&part, json!({ "hide": [lid] }), "INVALID_ARGS", "only an assembly"),
        (&board, json!({ "only": [lid] }), "INVALID_ARGS", "only an assembly"),
    ] {
        let error = bench.call("render_view", with(model, chosen.clone())).unwrap_err();
        assert_eq!((&*error.code, error.message.contains(reason)), (code, true), "{chosen}: {error}");
    }
    assert!(bench.renderer.drawn.lock().unwrap().is_empty());
}

#[test]
fn t_tools_111_a_cut_takes_away_the_half_that_is_nearer_to_the_viewer() {
    let bench = Bench::new();
    let part = part_ref(&bench.add_box("Plate", [40.0, 20.0, 10.0]).part);
    let from_below = json!({ "eye": [5, 5, -80], "target": [20, 10, 0] });
    for (look, axis, at, normal, distance) in [
        (json!({}), "x", 30.0, [1.0, 0.0, 0.0], 30.0),
        (json!({}), "y", 5.0, [0.0, -1.0, 0.0], -5.0),
        (json!({}), "z", 4.0, [0.0, 0.0, 1.0], 4.0),
        (json!({ "from": "front" }), "y", 0.5, [0.0, -1.0, 0.0], -0.5),
        (json!({ "from": "back", "perspective": true }), "y", 19.5, [0.0, 1.0, 0.0], 19.5),
        (json!({ "from": "left" }), "x", 30.0, [-1.0, 0.0, 0.0], -30.0),
        (json!({ "from": "bottom" }), "z", 4.0, [0.0, 0.0, -1.0], -4.0),
        (json!({ "camera": from_below }), "z", 4.0, [0.0, 0.0, -1.0], -4.0),
        (json!({ "camera": from_below }), "x", 30.0, [-1.0, 0.0, 0.0], -30.0),
    ] {
        let mut arguments = with(&part, look);
        arguments["section"] = json!({ "axis": axis, "at": at });
        assert_eq!(picture(&bench.tools, arguments.clone()), FAKE_PNG);
        let drawn = bench.renderer.drawn.lock().unwrap().pop().unwrap();
        assert_eq!((drawn.scene.len(), drawn.section), (1, Some(Section { normal, distance })), "{arguments}");
    }
}

#[test]
fn t_tools_111_a_cut_that_would_show_nothing_is_refused_with_the_reason() {
    let bench = Bench::new();
    let assembly = base_and_lid(&bench);
    let [_, lid] = instances(&bench);
    let part = part_ref(&bench.add_box("Plate", [40.0, 20.0, 10.0]).part);
    let empty = part_ref(&bench.change("add_part", json!({ "name": "Empty" }))["part"]);
    let along_x = "from 0 to 40 mm along x";
    for (model, look, axis, at, reason) in [
        (&part, json!({}), "x", 80.0, along_x),
        (&part, json!({}), "x", -3.0, along_x),
        (&part, json!({}), "x", 40.0, along_x),
        (&part, json!({}), "x", 0.0, along_x),
        (&part, json!({ "from": "front" }), "x", 20.0, "seen from its edge"),
        (&part, json!({ "from": "top" }), "y", 10.0, "seen from its edge"),
        (&empty, json!({}), "x", 20.0, "no body to cut"),
        (&assembly, json!({}), "z", 16.0, "from 0 to 15 mm along z"),
        (&assembly, json!({ "only": [lid] }), "z", 5.0, "from 10 to 15 mm along z"),
        (&assembly, json!({ "exploded": 1 }), "z", 18.0, "from 0 to 17 mm along z"),
    ] {
        let mut arguments = with(model, look);
        arguments["section"] = json!({ "axis": axis, "at": at });
        let error = bench.call("render_view", arguments.clone()).unwrap_err();
        assert_eq!((&*error.code, error.message.contains(reason)), ("INVALID_ARGS", true), "{arguments}: {error}");
    }
    assert!(bench.renderer.drawn.lock().unwrap().is_empty());
}

/// A board with R1 on its front at the left and R2 on its back at the right.
fn board_with_two_sides(bench: &Bench) -> Value {
    let board = two_resistors(bench).board;
    put(bench, &board, "R1", "front", 10);
    put(bench, &board, "R2", "back", 40);
    board
}

fn put(bench: &Bench, board: &Value, component: &str, side: &str, x: i32) {
    let edit = json!({ "type": "place", "component": component, "at": [x, 15], "side": side });
    bench.change("edit_board", json!({ "board": board, "edits": [edit] }));
}

#[test]
fn t_tools_58_a_board_is_drawn_with_its_components_in_every_host() {
    for host in [HostMode::App, HostMode::Headless] {
        let bench = Bench::hosted_by(host);
        let board = board_with_two_sides(&bench);
        let before = bench.state();
        let draw = |mut arguments: Value| {
            arguments["model"] = json!({ "type": "board", "id": board });
            assert_eq!(picture(&bench.tools, arguments), FAKE_PNG);
            bench.renderer.drawn.lock().unwrap().pop().unwrap()
        };
        let drawn = draw(json!({}));
        let circuit = &bench.snapshot().project.circuits[0];
        let component = |reference| format!("component:{}:0", circuit.by_reference(reference).unwrap().id);
        let expected = [format!("{}:0", board.as_str().unwrap()), component("R1"), component("R2")];
        assert_eq!(drawn.scene.iter().map(|body| &body.id).collect::<Vec<_>>(), expected.iter().collect::<Vec<_>>());
        assert_eq!(drawn.scene[0].transform[12..15], [0.0; 3], "it lies where it does in 2D");

        let projection = Projection::Orthographic;
        assert_eq!(drawn.view, ViewSpec::Fit { from: StandardView::Isometric, projection });
        let below = draw(json!({ "from": "bottom", "width": 64, "height": 32 }));
        assert_eq!((below.view, below.size), (ViewSpec::Fit { from: StandardView::Bottom, projection }, (64, 32)));
        let close = draw(json!({ "camera": { "eye": [10, -30, 20], "target": [10, 15, 1.6] } }));
        let (eye, target) = ([10.0, -30.0, 20.0], [10.0, 15.0, 1.6]);
        assert_eq!(close.view, ViewSpec::Look { eye, target, up: [0.0, 0.0, 1.0], projection });
        assert_eq!(bench.state(), before);
    }
}

#[test]
fn t_tools_58_a_board_that_cannot_be_drawn_is_refused_with_the_reason() {
    let bench = Bench::new();
    let bare = bench.change("add_board", json!({ "name": "Bare" }))["board"].clone();
    let missing = json!("00000000-0000-0000-0000-00000000dead");
    for (board, code, reason) in [(bare, "INVALID_ARGS", "no outline"), (missing, "NOT_FOUND", "board")] {
        let error = bench.call("render_view", json!({ "model": { "type": "board", "id": board } })).unwrap_err();
        assert_eq!((&*error.code, error.message.contains(reason)), (code, true), "{error}");
    }
    assert!(bench.renderer.drawn.lock().unwrap().is_empty());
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

/// How many bands of rows show something, with nothing but background above, between and below them. Looks at the right
/// quarter of the picture, because the axes are in the left half. The background gets darker from row to row.
fn bands(png: &[u8]) -> usize {
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let row_bytes = reader.next_frame(&mut pixels).unwrap().line_size;
    let shows = |row: &[u8]| {
        let row = row.as_chunks::<4>().0;
        row[row.len() / 4 * 3..].iter().any(|pixel| *pixel != row[0])
    };
    let rows: Vec<bool> = pixels.chunks_exact(row_bytes).map(shows).collect();
    assert_eq!((rows.first(), rows.last()), (Some(&false), Some(&false)), "nothing is cut off");
    rows.windows(2).filter(|pair| pair[1] && !pair[0]).count()
}

#[test]
fn t_seam_72_the_real_renderer_shows_background_between_parts_that_are_apart() {
    let bench = Bench::new();
    let (model, tools) = (base_and_lid(&bench), really_drawing(&bench));
    let bands_at = |exploded: f64| {
        let size = json!({ "model": model, "from": "front", "exploded": exploded, "width": 200, "height": 150 });
        bands(&picture(&tools, size))
    };
    assert_eq!([0.0, 1.0].map(bands_at), [1, 2]);
}

#[test]
fn t_tools_111_the_real_renderer_shows_the_inside_in_this_picture_only() {
    let bench = Bench::new();
    let (model, tools) = (base_and_lid(&bench), really_drawing(&bench));
    let [_, lid] = instances(&bench);
    let draw = |more: Value| {
        let mut arguments = with(&model, more);
        (arguments["width"], arguments["height"]) = (json!(200), json!(150));
        picture(&tools, arguments)
    };
    let seen_from = |from: &str| {
        let whole = draw(json!({ "from": from }));
        let cut = draw(json!({ "from": from, "section": { "axis": "y", "at": 10 } }));
        assert_ne!(whole, cut, "the half toward the viewer is gone, from the {from}");
        assert_eq!(whole, draw(json!({ "from": from })));
        (whole, cut)
    };
    let (whole, cut) = seen_from("front");
    let open = draw(json!({ "from": "front", "hide": [lid] }));
    assert!(open != whole && open != cut);
    seen_from("back");
}

#[test]
fn t_seam_92_the_real_renderer_shows_each_side_of_a_board_with_its_components() {
    let bench = Bench::new();
    let (board, tools) = (board_with_two_sides(&bench), really_drawing(&bench));
    let both_sides = || {
        ["top", "bottom"].map(|from| {
            let model = json!({ "type": "board", "id": board });
            let png = picture(&tools, json!({ "model": model, "from": from, "width": 200, "height": 150 }));
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
            png
        })
    };
    let differ = |before: &[Vec<u8>; 2], after: &[Vec<u8>; 2]| [0, 1].map(|side| before[side] != after[side]);
    let first = both_sides();
    put(&bench, &board, "R1", "front", 20);
    let second = both_sides();
    assert_eq!(differ(&first, &second), [true, false], "R1 can be seen from above only");
    put(&bench, &board, "R2", "back", 30);
    assert_eq!(differ(&second, &both_sides()), [false, true], "R2 can be seen from below only");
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
