//! Named numbers, which steps and sketches follow.

use serde_json::{Value, json};

use crate::support::{Bench, part_ref};

fn set(name: &str, formula: &str) -> Value {
    json!({ "type": "set", "name": name, "formula": formula })
}

#[test]
fn t_tools_101_steps_and_sketches_follow_a_number() {
    let bench = Bench::new();
    let edits = json!([set("wall", "2"), set("size", "10 * wall"), set("gap", "1/2 in")]);
    let made = bench.change("edit_numbers", json!({ "edits": edits }));
    assert_eq!(made["numbers"], json!({ "wall": 2.0, "size": 20.0, "gap": 12.7 }));
    assert_eq!((&made["changed"], &made["followed"]["total"]), (&json!([{ "type": "project" }]), &json!(0)));

    let plate = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let kind = json!({ "type": "extrude", "sketch": plate.sketch, "distance": 1 });
    let formulas = json!({ "distance": "size / 2" });
    let edit = json!({ "part": plate.part, "feature": plate.extrude, "kind": kind, "formulas": formulas });
    bench.change("edit_feature", edit);
    let width =
        json!({ "type": "set_constraint_formula", "constraint": plate.labels["base.width"], "formula": "size + 20" });
    bench.change("edit_sketch", json!({ "part": plate.part, "sketch": plate.sketch, "edits": [width] }));
    assert_eq!(bench.volume(&plate.part), 40.0 * 20.0 * 10.0);

    let changed = bench.change("edit_numbers", json!({ "edits": [set("wall", "3")] }));
    assert_eq!(changed["numbers"], json!({ "wall": 3.0, "size": 30.0 }));
    assert_eq!(changed["changed"], json!([{ "type": "project" }, part_ref(&plate.part)]));
    assert_eq!(changed["problems"], json!([]));
    let step = |feature: &Value, name: &str| json!({ "part": plate.part, "part_name": "Plate", "feature": feature, "feature_name": name });
    let followed = json!([step(&plate.sketch, "Sketch 1"), step(&plate.extrude, "Extrude 1")]);
    assert_eq!(changed["followed"], json!({ "total": 2, "first": followed }));
    assert_eq!(bench.volume(&plate.part), 50.0 * 20.0 * 15.0);

    let overview = bench.call("get_model", json!({})).unwrap();
    let wall = json!({ "name": "wall", "formula": "3", "value": 3.0 });
    assert_eq!((overview["numbers"].as_array().unwrap().len(), &overview["numbers"][0]), (3, &wall));
    let shown = bench.call("get_model", json!({ "item": part_ref(&plate.part) })).unwrap();
    let steps = shown["features"].as_array().unwrap();
    assert_eq!((&steps[0]["formulas"], &steps[1]["formulas"]), (&Value::Null, &formulas));
    let rules = steps[0]["kind"]["sketch"]["constraints"].as_array().unwrap();
    assert!(rules.iter().any(|rule| rule["formula"] == "size + 20"), "{rules:?}");
}

#[test]
fn t_tools_101_a_sketch_can_be_drawn_with_formulas() {
    let bench = Bench::new();
    bench.change("edit_numbers", json!({ "edits": [set("wall", "2")] }));
    let part = bench.change("add_part", json!({ "name": "Ring" }))["part"].clone();
    let radius = |curve: &str, formula: &str| json!({ "rule": { "type": "radius", "curve": curve, "value": 1 }, "formula": formula });
    let circle = json!({ "type": "circle", "center": "middle", "radius": 1 });
    let sketch = json!({
        "part": part,
        "plane": { "type": "xy", "offset": 0 },
        "formulas": { "sketch.plane.offset": "wall / 4" },
        "entities": [
            { "id": "middle", "geometry": { "type": "point", "at": [0, 0] } },
            { "id": "rim", "geometry": circle },
        ],
        "constraints": [radius("rim", "10 * wall")],
    });
    let drawn = bench.change("add_sketch", sketch);
    let shown = bench.call("get_model", json!({ "item": part_ref(&part) })).unwrap();
    let step = &shown["features"][0];
    assert_eq!(step["solved"]["radii"][drawn["ids"]["rim"].as_str().unwrap()], 20.0);
    assert_eq!(step["kind"]["sketch"]["plane"]["offset"], 0.5);
    assert_eq!(step["formulas"], json!({ "sketch.plane.offset": "wall / 4" }));
}

#[test]
fn t_tools_101_numbers_are_renamed_and_deleted_and_mistakes_name_their_place() {
    let bench = Bench::new();
    let edits = json!([set("wall", "2"), set("size", "10 * wall"), set("gap", "1")]);
    bench.change("edit_numbers", json!({ "edits": edits }));
    let renamed = json!([{ "type": "rename", "name": "wall", "to": "side" }, { "type": "delete", "name": "gap" }]);
    let renamed = bench.change("edit_numbers", json!({ "edits": renamed }));
    assert_eq!(
        (&renamed["numbers"], &renamed["followed"]["total"]),
        (&json!({ "side": 2.0, "size": 20.0 }), &json!(0))
    );

    let cases = [
        (set("size", "10 * wall"), "INVALID_ARGS", "numbers.size: there is no number called `wall` (character 6)"),
        (set("size", "10 * ("), "INVALID_ARGS", "ends too early"),
        (set("side", "size"), "INVALID_ARGS", "in a circle: side, size"),
        (set("2nd", "1"), "INVALID_ARGS", "edits[0].name"),
        (json!({ "type": "delete", "name": "side" }), "IN_USE", "still used by size"),
        (json!({ "type": "delete", "name": "gap" }), "NOT_FOUND", "gap"),
    ];
    for (edit, code, text) in cases {
        let refused = bench.refused("edit_numbers", json!({ "edits": [edit] }));
        assert_eq!(refused.code, code, "{refused}");
        assert!(refused.message.contains(text), "{} does not contain {text}", refused.message);
    }
    let late = json!({ "base_revision": bench.revision() - 1, "edits": [set("side", "3")] });
    assert_eq!(bench.call("edit_numbers", late).unwrap_err().code, "STALE_REVISION");
}
