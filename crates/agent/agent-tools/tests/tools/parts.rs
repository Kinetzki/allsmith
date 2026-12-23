use std::f64::consts::PI;

use allsmith_agent_tools::GUIDE;
use allsmith_session::Actor;
use serde_json::json;

use crate::support::{Bench, part_ref};

#[test]
fn t_tools_01_features_are_added_edited_and_deleted_as_the_agent() {
    let bench = Bench::new();
    let first = bench.revision();
    let made = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    assert_eq!(bench.revision(), first + 3);
    assert_eq!(bench.volume(&made.part), 8000.0);
    let undo = bench.snapshot().undo.clone().unwrap();
    assert_eq!((undo.actor, undo.label.as_str()), (Actor::Agent, "Add extrude"));

    let kind = json!({ "type": "extrude", "sketch": made.sketch, "distance": 25 });
    let edited = bench.change("edit_feature", json!({ "part": made.part, "feature": made.extrude, "kind": kind }));
    assert_eq!(edited["revision"], first + 4);
    assert_eq!(edited["bodies"], json!([{ "feature": made.extrude, "index": 0 }]));
    assert_eq!(edited["changed"], json!([part_ref(&made.part)]));
    assert_eq!(edited["problems"], json!([]));
    assert_eq!(bench.volume(&made.part), 20_000.0);

    let deleted = bench.change("delete_feature", json!({ "part": made.part, "feature": made.extrude }));
    assert_eq!(deleted["revision"], first + 5);
    let left = bench.call("get_topology", json!({ "part": made.part })).unwrap();
    assert_eq!(left["bodies"], json!([]));
    assert_eq!(bench.snapshot().undo.as_ref().unwrap().actor, Actor::Agent);
}

#[test]
fn t_tools_01_a_sketch_edit_reaches_the_solid() {
    let bench = Bench::new();
    let made = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let edits = json!([
        { "type": "set_constraint_value", "constraint": made.labels["base.width"], "value": 50 },
        { "type": "add_entity", "entity": { "id": "from", "geometry": { "type": "point", "at": [5, 5] } } },
        { "type": "add_entity", "entity": { "id": "to", "geometry": { "type": "point", "at": [9, 5] } } },
        {
            "type": "add_entity",
            "entity": {
                "id": "guide",
                "construction": true,
                "geometry": { "type": "line", "start": "from", "end": "to" },
            },
        },
        { "type": "add_constraint", "constraint": { "rule": { "type": "horizontal", "line": "guide" } } },
    ]);
    let before = bench.revision();
    let edited = bench.change("edit_sketch", json!({ "part": made.part, "sketch": made.sketch, "edits": edits }));
    assert_eq!(edited["revision"], before + 1);
    let labels: Vec<_> = edited["ids"].as_object().unwrap().keys().cloned().collect();
    assert_eq!(labels, ["from", "guide", "to"]);
    assert_eq!(edited["under_constrained"], json!(["from", "to"]));
    assert_eq!(bench.volume(&made.part), 10_000.0);

    let shown = bench.call("get_model", json!({ "item": part_ref(&made.part) })).unwrap();
    let corner = made.labels["base.bottom_right"].as_str().unwrap();
    let solved = shown["features"][0]["solved"]["points"][corner].clone();
    assert!((solved[0].as_f64().unwrap() - 50.0).abs() < 1e-6, "{solved}");
}

#[test]
fn a_sketch_says_where_it_lies() {
    let bench = Bench::new();
    let part = bench.change("add_part", json!({ "name": "Plate" }))["part"].clone();
    let plane = json!({ "type": "xz", "offset": 5 });
    let spot = json!([{ "id": "spot", "geometry": { "type": "point", "at": [1, 2] } }]);
    let drawn = bench.change("add_sketch", json!({ "part": part, "plane": plane, "entities": spot }));
    let expected = json!({ "origin": [0.0, -5.0, 0.0], "x_direction": [1.0, 0.0, 0.0], "normal": [0.0, -1.0, 0.0] });
    assert_eq!(drawn["sketch_plane"], expected);
    let shown = bench.call("get_model", json!({ "item": part_ref(&part) })).unwrap();
    assert_eq!(shown["features"][0]["solved"]["plane"], expected);
}

#[test]
fn shapes_draw_a_fully_constrained_sketch() {
    let bench = Bench::new();
    let part = bench.change("add_part", json!({ "name": "Plate" }))["part"].clone();
    let shapes = json!([
        { "type": "rectangle", "label": "plate", "min": [-20, -10], "max": [20, 10] },
        { "type": "circle", "label": "bore", "center": [0, 0], "radius": 3 },
    ]);
    let drawn = bench.change("add_sketch", json!({ "part": part, "plane": { "type": "xz" }, "shapes": shapes }));
    assert_eq!(drawn["under_constrained"], json!([]));
    assert_eq!(drawn["ids"].as_object().unwrap().len(), 8 + 7 + 2 + 2);

    let triangle = json!([{ "type": "polyline", "label": "t", "points": [[0, 0], [10, 0], [0, 10]] }]);
    let drawn = bench.change("add_sketch", json!({ "part": part, "plane": { "type": "xy" }, "shapes": triangle }));
    let free = drawn["under_constrained"].as_array().unwrap();
    assert!(free.contains(&json!("t.point_1")), "free entities are named by label: {free:?}");
}

/// The example is written so that each line, called on `design`, is valid JavaScript.
#[test]
fn the_example_in_the_guide_makes_the_box_it_promises() {
    let example = GUIDE.split("Box 40 x 20 x 10").nth(1).unwrap().split("\n\n").next().unwrap();
    let steps = example.lines().skip(1).map(|line| {
        let (tool, arguments) = line.split_once(' ').unwrap();
        format!("reply = design.{tool}({arguments}); part ??= reply.part; sketch = reply.sketch;\n")
    });
    let code = format!("let reply, part, sketch, base_revision;\n{}return part;", steps.collect::<String>());

    let bench = Bench::new();
    let ran = bench.change("run_script", json!({ "code": code }));
    let topology = bench.call("get_topology", json!({ "part": ran["result"] })).unwrap();
    let body = &topology["bodies"][0];
    assert_eq!((&body["bounds_min"], &body["bounds_max"]), (&json!([0.0, 0.0, 0.0]), &json!([40.0, 20.0, 10.0])));
    // The fake kernel drills through holes as deep as the longest side of the body.
    let drilled = 40.0 * 20.0 * 10.0 - body["volume"].as_f64().unwrap();
    assert!((drilled - PI * 3.0 * 3.0 * 40.0).abs() < 1e-3, "{drilled}");
}

#[test]
fn a_step_that_cannot_be_built_is_refused() {
    let bench = Bench::new();
    let made = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let edge = bench.shapes(&made.part, json!({ "kind": "edge" }))[0]["reference"].clone();
    let kind = json!({ "type": "fillet", "edges": [edge], "radius": 100 });
    let error = bench.refused("add_feature", json!({ "part": made.part, "kind": kind }));
    assert_eq!(error.code, "BUILD_FAILED");
    assert!(error.message.contains("too large"), "{}", error.message);
}

#[test]
fn sketches_and_imports_have_tools_of_their_own() {
    let bench = Bench::new();
    let part = bench.change("add_part", json!({ "name": "Plate" }))["part"].clone();
    for (kind, hint) in [
        (json!({ "type": "sketch", "sketch": { "plane": { "type": "xy" } } }), "add_sketch"),
        (json!({ "type": "imported", "file": "a.step", "source_name": "a" }), "import_step"),
    ] {
        let error = bench.refused("add_feature", json!({ "part": part, "kind": kind }));
        assert_eq!(error.code, "INVALID_ARGS");
        assert!(error.message.contains(hint), "{}", error.message);
    }
}
