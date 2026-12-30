//! Features switched off and moved, and parts copied by agents.

use serde_json::{Value, json};

use crate::support::{Bench, BoxIds, part_ref};

/// A plate with a rounded edge and a tower on it.
fn plate(bench: &Bench) -> (BoxIds, Value, Value) {
    let made = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let add = |name: &str, kind: Value| {
        let feature = json!({ "part": made.part, "name": name, "kind": kind });
        bench.change("add_feature", feature)["feature"].clone()
    };
    let round = add("Round", json!({ "type": "fillet", "edges": [upper_edge(&made.extrude, 1)], "radius": 1 }));
    let base = json!({ "type": "xy", "offset": 30 });
    let outline = json!([{ "type": "rectangle", "label": "tower", "min": [0, 0], "max": [5, 5] }]);
    let sketch = bench.change("add_sketch", json!({ "part": made.part, "plane": base, "shapes": outline }));
    let tower = add("Tower", json!({ "type": "extrude", "sketch": sketch["sketch"], "distance": 5 }));
    (made, round, tower)
}

/// The upper edge at one of the four sides of the box that `solid` makes.
fn upper_edge(solid: &Value, side: u8) -> Value {
    let solid = solid.as_str().unwrap();
    json!({ "kind": "edge", "name": format!("{solid}/cap/end|{solid}/side/{side}") })
}

fn order(bench: &Bench, part: &Value) -> Vec<String> {
    let shown = bench.call("get_model", json!({ "item": part_ref(part) })).unwrap();
    shown["features"].as_array().unwrap().iter().map(|step| step["name"].as_str().unwrap().to_owned()).collect()
}

fn status(bench: &Bench, part: &Value, feature: &Value) -> Value {
    let shown = bench.call("get_model", json!({ "item": part_ref(part) })).unwrap();
    let steps = shown["features"].as_array().unwrap();
    steps.iter().find(|step| step["id"] == *feature).unwrap()["status"].clone()
}

#[test]
fn t_tools_104_a_feature_is_switched_off_and_the_answer_names_what_is_off_with_it() {
    let bench = Bench::new();
    let (made, round, tower) = plate(&bench);
    let switch = |feature: &Value, off: bool| {
        bench.change("edit_feature", json!({ "part": made.part, "feature": feature, "off": off }))
    };

    let off = switch(&made.extrude, true);
    assert_eq!(off["also_off"], json!([{ "feature": round, "name": "Round" }]));
    assert_eq!((&off["problems"], &off["bodies"]), (&json!([]), &json!([])));
    assert_eq!(status(&bench, &made.part, &round), json!({ "type": "off", "because_of": made.extrude }));
    let exported =
        bench.call("export_file", json!({ "item": part_ref(&made.part), "format": "step", "path": "a.step" }));
    let switched_off = json!({ "total": 1, "first": [{ "part": "Plate", "feature": "Extrude 1" }] });
    assert_eq!(exported.unwrap()["switched_off"], switched_off);

    let fillet = |side| json!({ "type": "fillet", "edges": [upper_edge(&made.extrude, side)], "radius": 2 });
    let edited = bench.change("edit_feature", json!({ "part": made.part, "feature": round, "kind": fillet(1) }));
    assert_eq!((&edited["off_because_of"], &edited["also_off"]), (&made.extrude, &Value::Null));
    let added = bench.change("add_feature", json!({ "part": made.part, "kind": fillet(3) }));
    assert_eq!(added["off_because_of"], made.extrude);

    let on = switch(&made.extrude, false);
    assert_eq!((&on["also_off"], &on["off_because_of"], &on["problems"]), (&Value::Null, &Value::Null, &json!([])));
    assert_eq!(on["bodies"], json!([{ "feature": made.extrude, "index": 0 }]));
    assert_eq!(switch(&tower, true)["also_off"], json!([]));
}

#[test]
fn t_tools_104_a_feature_is_moved_but_not_across_what_it_needs() {
    let bench = Bench::new();
    let (made, round, tower) = plate(&bench);
    let to = |feature: &Value, before: &Value| json!({ "part": made.part, "feature": feature, "before": before });
    assert_eq!(order(&bench, &made.part), ["Sketch 1", "Extrude 1", "Round", "Sketch 2", "Tower"]);

    bench.change("edit_feature", to(&round, &json!("end")));
    assert_eq!(order(&bench, &made.part), ["Sketch 1", "Extrude 1", "Sketch 2", "Tower", "Round"]);
    bench.change("edit_feature", to(&round, &tower));
    assert_eq!(order(&bench, &made.part), ["Sketch 1", "Extrude 1", "Sketch 2", "Round", "Tower"]);

    let refused = bench.refused("edit_feature", to(&round, &made.extrude));
    assert_eq!(refused.code, "INVALID_ARGS");
    assert_eq!(refused.message, "invalid value for before: it has to stay behind Extrude 1, which it needs");
    let nowhere = bench.refused("edit_feature", to(&round, &json!("front")));
    assert_eq!(
        (&*nowhere.code, &*nowhere.message),
        ("INVALID_ARGS", "before: expected the id of a feature, or \"end\"")
    );
}

#[test]
fn t_tools_104_all_changes_of_a_feature_are_one_undo_step() {
    let bench = Bench::new();
    let (made, round, _) = plate(&bench);
    let before = bench.state()["project"].clone();
    let (revision, kind) =
        (bench.revision(), json!({ "type": "fillet", "edges": [upper_edge(&made.extrude, 1)], "radius": 3 }));
    let all = json!({ "part": made.part, "feature": round, "kind": kind, "off": true, "before": "end" });
    let changed = bench.change("edit_feature", all);
    assert_eq!(changed["revision"], json!(revision + 1));
    assert_eq!(order(&bench, &made.part).last().unwrap(), "Round");
    bench.change("undo", json!({}));
    assert_eq!(bench.state()["project"], before);

    for (wrong, reason) in [
        (json!({}), "say what to change: `kind`, `off` or `before`"),
        (json!({ "formulas": { "radius": "2" } }), "formulas: send them together with `kind`"),
    ] {
        let mut arguments = json!({ "part": made.part, "feature": round });
        arguments.as_object_mut().unwrap().extend(wrong.as_object().unwrap().clone());
        let error = bench.refused("edit_feature", arguments);
        assert_eq!((&*error.code, &*error.message), ("INVALID_ARGS", reason));
    }
}

#[test]
fn t_tools_104_a_part_is_copied() {
    let bench = Bench::new();
    let (made, ..) = plate(&bench);
    let copy = |name: &str| json!({ "what": { "type": "copy", "part": made.part, "name": name } });
    let first = bench.change("make_part", json!({ "what": { "type": "copy", "part": made.part } }));
    assert_eq!(first["name"], "Plate copy");
    assert_eq!(first["changed"], json!([part_ref(&first["part"])]));
    assert_eq!(bench.change("make_part", copy("Cover"))["name"], "Cover");
    assert_eq!(order(&bench, &first["part"]), order(&bench, &made.part));
    assert_eq!(bench.volume(&first["part"]), bench.volume(&made.part));

    let ids = |part: &Value| {
        let shown = bench.call("get_model", json!({ "item": part_ref(part) })).unwrap();
        shown["features"].as_array().unwrap().iter().map(|step| step["id"].to_string()).collect::<Vec<_>>()
    };
    let (original, copied) = (ids(&made.part), ids(&first["part"]));
    assert!(copied.iter().all(|id| !original.contains(id)));

    let missing = json!({ "what": { "type": "copy", "part": "00000000-0000-4000-8000-000000000001" } });
    assert_eq!(bench.refused("make_part", missing).code, "NOT_FOUND");
}
