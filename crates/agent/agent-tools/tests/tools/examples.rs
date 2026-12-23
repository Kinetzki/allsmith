//! Agents copy the examples in the tool texts, so every one of them has to work.

use allsmith_agent_tools::{ToolDispatcher, ToolOutput, tool_definitions};
use serde_json::{Value, json};

use crate::support::Bench;

/// Examples that show only a part of a call: the tool, what stands before them in its text, and
/// the call around them.
const FRAGMENTS: [(&str, &str, &str); 5] = [
    ("add_sketch", "\n{", "@"),
    ("add_feature", "\n{", "{base_revision, part, kind: @}"),
    ("edit_sketch", "add_sketch: {", "{base_revision, part, sketch, edits: [@]}"),
    ("edit_assembly", "\nedits: [", "{base_revision, assembly, edits: @}"),
    ("edit_drawing", "\nedits: [", "{base_revision, drawing, edits: @}"),
];

/// What the examples leave open, and the name from `scene` that takes its place.
const PLACEHOLDERS: [(&str, &str); 6] = [
    ("id: \"<uuid>\"", "id: part"),
    ("part: \"<uuid>\"", "part"),
    ("sketch: \"<uuid>\"", "sketch"),
    ("constraint: \"<uuid>\"", "constraint"),
    ("<reference of an edge>", "edge"),
    ("<reference of a face>", "face"),
];

/// A project that has everything the examples speak of, and the names they use for it.
fn scene() -> (Bench, Value) {
    let bench = Bench::new();
    bench.repository.add_external("vendor/motor.step", "solid");
    let part = bench.add_box("Plate", [40.0, 20.0, 10.0]).part;
    let drawn = bench.change(
        "add_sketch",
        json!({
            "part": part,
            "plane": { "type": "xy", "offset": 10 },
            "shapes": [{ "type": "rectangle", "label": "pad", "min": [5, 5], "max": [35, 15] }],
            "entities": [{ "id": "spot", "geometry": { "type": "point", "at": [20, 10] } }],
        }),
    );
    let mut names = json!({
        "part": part,
        "sketch": drawn["sketch"],
        "constraint": drawn["ids"]["pad.width"],
        "edge": bench.shapes(&part, json!({ "kind": "edge", "direction": [1, 0, 0] }))[0]["reference"],
        "face": bench.face(&part, [0, 0, 1]),
        "assembly": bench.change("add_assembly", json!({ "name": "Case" }))["assembly"],
        "drawing": bench.change("add_drawing", json!({ "name": "Sheet" }))["drawing"],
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
fn every_example_in_the_tool_texts_works() {
    let examples = examples();
    assert_eq!(examples.len(), 22, "an example was added, or one is no longer found: {examples:#?}");
    for (tool, literal) in examples {
        let (bench, names) = scene();
        let arguments = evaluate(&bench, &names, &literal);
        match bench.tools.dispatch(&tool, arguments) {
            Ok(ToolOutput::Json { value }) => {
                assert!(value["problems"].as_array().is_none_or(Vec::is_empty), "{tool} {literal}: {value}");
            }
            Ok(ToolOutput::Image { .. }) => assert_eq!(tool, "render_view"),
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
