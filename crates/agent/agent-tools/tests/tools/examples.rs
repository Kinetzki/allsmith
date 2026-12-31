//! Agents copy the examples in the tool texts, so every one of them has to work.

use allsmith_agent_tools::{ToolDispatcher, ToolOutput, tool_definitions};
use allsmith_router_client::testing::FakeRouter;
use allsmith_routing_jobs::testing::round;
use allsmith_session::HostMode;
use allsmith_simulator_client::testing::FakeSimulator;
use serde_json::{Value, json};

use crate::{
    electronics::{TwoResistors, place, two_resistors},
    inserting_dxf::CIRCLE,
    support::{Bench, BoxIds},
};

/// Examples that show only a part of a call: the tool, what stands before them in its text, and
/// the call around them.
const FRAGMENTS: [(&str, &str, &str); 8] = [
    ("add_sketch", "\n{", "@"),
    ("add_feature", "\n{", "{base_revision, part, kind: @}"),
    ("edit_sketch", "\n{", "{base_revision, part, sketch, edits: [@]}"),
    ("use_sketch_tool", "\n{", "@"),
    ("edit_assembly", "\nedits: [", "{base_revision, assembly, edits: @}"),
    ("edit_drawing", "\nedits: [", "{base_revision, drawing, edits: @}"),
    ("edit_circuit", "\nedits: [", "{base_revision, circuit, edits: @}"),
    ("edit_board", "\nedits: [", "{base_revision, board, edits: @}"),
];

/// What the examples leave open, and the name from `scene` that takes its place.
const PLACEHOLDERS: [(&str, &str); 30] = [
    ("base_revision: 12", "base_revision"),
    ("[\"U1\", \"C1\", \"C2\"]", "[\"R1\", \"R2\"]"),
    ("job: \"<uuid>\", nets", "job: simulation, nets"),
    ("nets: [\"OUT\"]", "nets: [\"MID\"]"),
    ("job: \"<uuid>\"", "job"),
    ("type: \"circuit\", id: \"<uuid>\", items", "type: \"circuit\", id: divider, items"),
    ("type: \"circuit\", id: \"<uuid>\"", "type: \"circuit\", id: circuit"),
    ("type: \"board\", id: \"<uuid>\"", "type: \"board\", id: board"),
    ("type: \"drawing\", id: \"<uuid>\"", "type: \"drawing\", id: drawing"),
    ("type: \"assembly\", id: \"<uuid>\"", "type: \"assembly\", id: assembly"),
    ("id: \"<uuid>\"", "id: part"),
    ("part: \"<uuid>\"", "part"),
    ("sketch: \"<uuid>\"", "sketch"),
    ("feature: \"<uuid>\"", "feature"),
    ("constraint: \"<uuid>\"", "constraint"),
    ("point: \"<uuid>\"", "point: corner"),
    ("curve: \"<uuid>\"", "curve: ring"),
    ("curves: [\"<uuid>\", \"<uuid>\"]", "curves: sides"),
    ("circuit: \"<uuid>\", test_setup", "circuit: divider, test_setup"),
    ("circuit: \"<uuid>\", component: \"J1\"", "circuit: divider, component: \"R1\""),
    ("circuit: \"<uuid>\", component: \"J2\"", "circuit: divider, component: \"R2\""),
    ("net: \"OUT\"", "net: \"MID\""),
    ("circuit: \"<uuid>\"", "circuit"),
    ("board: \"<uuid>\"", "board"),
    ("a: {instance: \"<uuid>\"}", "a: {instance: lid}"),
    ("instance: \"<uuid>\", component", "instance: lamp, component"),
    ("<reference of an edge>", "edge"),
    ("<reference of a face>", "face"),
    ("<reference of another face>", "opposite"),
    ("Button_Switch_THT:SW_PUSH_6mm", "Resistor_SMD:R_0603_1608Metric"),
];

/// A project that has everything the examples speak of, and the names they use for it.
fn scene() -> (Bench, Value) {
    let router = FakeRouter::new(|_, _| Ok(round(&[], 0)));
    let bench = Bench::with(HostMode::App, router, FakeSimulator::over_time(2, 100));
    for path in ["vendor/motor.step", "vendor/switch.step"] {
        bench.repository.add_external(path, "solid");
    }
    bench.repository.add_external("in/plate.dxf", CIRCLE);
    bench.add_kicad_project();
    bench.host.logs.lock().unwrap()[0] = Some(String::new());
    let BoxIds { part, extrude, .. } = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let drawn = bench.change(
        "add_sketch",
        json!({
            "part": part,
            "plane": { "type": "xy", "offset": 5 },
            "shapes": [{ "type": "rectangle", "label": "pad", "min": [5, 5], "max": [35, 15] }],
            "entities": [
                { "id": "spot", "geometry": { "type": "point", "at": [20, 10] } },
                { "id": "hub", "geometry": { "type": "point", "at": [29, 10] } },
                { "id": "ring", "geometry": { "type": "circle", "center": "hub", "radius": 3 } },
            ],
        }),
    );
    let TwoResistors { circuit: divider, board } = two_resistors(&bench);
    let ends = json!([
        { "type": "connect", "net": "GND", "pins": ["R1.1"] },
        { "type": "connect", "net": "VIN", "pins": ["R2.2"] },
    ]);
    bench.change("edit_circuit", json!({ "circuit": divider, "edits": ends }));
    let places = [("R1", 10), ("R2", 20)].map(|(reference, x)| place(reference, [f64::from(x), 15.0]));
    bench.change("edit_board", json!({ "board": board, "edits": places }));
    let shape = json!({ "footprint": "Resistor_SMD:R_0603_1608Metric", "path": "vendor/switch.step" });
    bench.change("add_shape", shape);
    // Only in an assembly does a board have faces and edges.
    let assembly = bench.change("add_assembly", json!({ "name": "Case" }))["assembly"].clone();
    let above = json!({ "translation": [0, 0, 30], "rotation": [0, 0, 0, 1] });
    let inserted = json!([
        { "type": "add_instance", "instance": { "id": "lamp", "board": board, "grounded": true } },
        { "type": "add_instance", "instance": { "id": "lid", "part": part, "placement": above } },
    ]);
    let standing = bench.change("edit_assembly", json!({ "assembly": assembly, "edits": inserted }))["ids"].clone();
    let supply = json!({ "name": "supply", "plus": { "net": "VIN" }, "gives": { "voltage": { "type": "constant", "value": 5 } } });
    let setup = json!({ "sources": [supply], "calculation": { "type": "over_time", "duration": 1 } });
    let simulated = bench.call("simulate_circuit", json!({ "circuit": divider, "test_setup": setup })).unwrap();
    let circuit = bench.change("add_circuit", json!({ "name": "Diode" }))["circuit"].clone();
    let diode = json!([{ "type": "add_components", "components": [{ "symbol": "Device:D", "reference": "D1" }] }]);
    bench.change("edit_circuit", json!({ "circuit": circuit, "edits": diode }));
    let mut names = json!({
        "simulation": simulated["job"],
        "part": part,
        "feature": extrude,
        "sketch": drawn["sketch"],
        "constraint": drawn["ids"]["pad.width"],
        "corner": drawn["ids"]["pad.top_right"],
        "ring": drawn["ids"]["ring"],
        "sides": (["pad.bottom", "pad.right"].map(|side| &drawn["ids"][side])),
        "edge": bench.shapes(&part, json!({ "kind": "edge", "direction": [1, 0, 0] }))[0]["reference"],
        "face": bench.face(&part, [0, 0, 1]),
        "opposite": bench.face(&part, [0, 0, -1]),
        "assembly": assembly,
        "lamp": standing["lamp"],
        "lid": standing["lid"],
        "drawing": bench.change("add_drawing", json!({ "name": "Sheet" }))["drawing"],
        "circuit": circuit,
        "divider": divider,
        "board": board,
        "job": bench.change("route_board", json!({ "board": board }))["job"],
    });
    names["base_revision"] = json!(bench.revision());
    (bench, names)
}

/// The objects or lists in `text` that begin with the last character of `before`.
fn literals<'a>(text: &'a str, before: &str) -> Vec<&'a str> {
    let literal = |(at, _): (usize, &str)| {
        let rest = &text[at + before.len() - 1..];
        let mut depth = 0;
        let end = rest.find(|c: char| {
            depth += i32::from(matches!(c, '{' | '[')) - i32::from(matches!(c, '}' | ']'));
            depth == 0
        });
        &rest[..=end.unwrap()]
    };
    text.match_indices(before).map(literal).collect()
}

/// Every example as the name of a tool and the JavaScript for its arguments.
fn examples() -> Vec<(String, String)> {
    let tools = tool_definitions();
    let mut found = Vec::new();
    for shown in &tools {
        for called in &tools {
            let calls = literals(&shown.description, &format!("{} {{", called.name));
            found.extend(calls.into_iter().map(|literal| (called.name.clone(), literal.to_owned())));
        }
        for (_, before, call) in FRAGMENTS.iter().filter(|(tool, ..)| *tool == shown.name) {
            let fragments = literals(&shown.description, before);
            found.extend(fragments.into_iter().map(|literal| (shown.name.clone(), call.replace('@', literal))));
        }
    }
    found
}

fn evaluate(bench: &Bench, names: &Value, literal: &str) -> Value {
    let filled = PLACEHOLDERS.iter().fold(literal.to_owned(), |text, (open, name)| text.replace(open, name));
    assert!(!filled.contains('<'), "nothing takes this place: {filled}");
    let known = names.as_object().unwrap().keys().cloned().collect::<Vec<_>>().join(", ");
    let code = format!("const {{ {known} }} = {names}; return ({filled});");
    let ran = bench.call("run_script", json!({ "base_revision": names["base_revision"], "code": code }));
    ran.unwrap_or_else(|error| panic!("{literal}: {error}"))["result"].clone()
}

#[test]
#[ignore = "slow"]
fn every_example_in_the_tool_texts_works() {
    let examples = examples();
    assert_eq!(examples.len(), 81, "an example was added, or one is no longer found: {examples:#?}");
    for (tool, literal) in examples {
        let (bench, names) = scene();
        let arguments = evaluate(&bench, &names, &literal);
        match bench.tools.dispatch(&tool, arguments) {
            Ok(ToolOutput::Json { value }) => {
                assert!(value["problems"].as_array().is_none_or(Vec::is_empty), "{tool} {literal}: {value}");
            }
            Ok(ToolOutput::Image { .. }) => assert!(tool.starts_with("render_"), "{tool}"),
            Err(error) => panic!("{tool} {literal}: {error}"),
        }
    }
}

#[test]
fn the_example_drawing_shows_the_view_from_above_below_the_front_view() {
    let (bench, names) = scene();
    let (tool, literal) = examples().into_iter().find(|(tool, _)| tool == "edit_drawing").unwrap();
    bench.call(&tool, evaluate(&bench, &names, &literal)).unwrap();
    let item = json!({ "type": "drawing", "id": names["drawing"] });
    let views = bench.call("get_model", json!({ "item": item })).unwrap()["views"].clone();
    let height = |view: usize| views[view]["position"][1].as_f64().unwrap();
    assert!(height(1) < height(0), "{views}");
    let shown = bench.call("get_drawing", json!({ "drawing": names["drawing"] })).unwrap();
    assert_eq!(shown["views"][0]["outcome"]["dimensions"][0]["outcome"]["value"], 40.0, "{shown}");
}

#[test]
fn the_example_script_makes_a_row_of_posts() {
    let text = tool_definitions().into_iter().find(|tool| tool.name == "run_script").unwrap().description;
    let (_, code) = text.split_once("a row of posts:\n").unwrap();
    let bench = Bench::new();
    let ran = bench.change("run_script", json!({ "code": code }));
    let topology = bench.call("get_topology", json!({ "part": ran["result"] })).unwrap();
    let heights: Vec<_> = topology["bodies"].as_array().unwrap().iter().map(|body| &body["bounds_max"][2]).collect();
    assert_eq!(json!(heights), json!([10.0, 15.0, 20.0, 25.0, 30.0]));
}
