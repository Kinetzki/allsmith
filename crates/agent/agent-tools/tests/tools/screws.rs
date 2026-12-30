//! T-TOOLS-108: holes by the size of a screw, and standard parts.

use serde_json::{Value, json};

use crate::support::{Bench, part_ref};

/// A plate with a sketch on its top that has one free point.
fn plate(bench: &Bench) -> (Value, Value) {
    let part = bench.add_box("Plate", [40.0, 20.0, 10.0]).part;
    let point = json!([{ "id": "spot", "geometry": { "type": "point", "at": [20, 10] } }]);
    let plane = json!({ "type": "xy", "offset": 10 });
    let drawn = bench.change("add_sketch", json!({ "part": part, "plane": plane, "entities": point }));
    (part, drawn["sketch"].clone())
}

fn through(sketch: &Value) -> Value {
    json!({ "type": "hole", "sketch": sketch, "depth": { "type": "through" } })
}

/// The parameters of a step, as an agent reads them.
fn kind(bench: &Bench, part: &Value, feature: &Value) -> Value {
    let shown = bench.call("get_model", json!({ "item": part_ref(part) })).unwrap();
    let steps = shown["features"].as_array().unwrap();
    steps.iter().find(|step| step["id"] == *feature).unwrap()["kind"].clone()
}

#[test]
fn t_tools_108_a_hole_for_a_screw_has_the_numbers_of_the_table() {
    let bench = Bench::new();
    let (part, sketch) = plate(&bench);
    let add = |screw: Value| {
        let added = bench.change("add_feature", json!({ "part": part, "kind": through(&sketch), "screw": screw }));
        (kind(&bench, &part, &added["feature"]), added["screw"].clone())
    };

    let (hole, told) = add(json!({ "size": "M3" }));
    assert_eq!((&hole["diameter"], &hole["style"]), (&json!(3.4), &json!({ "type": "simple" })));
    assert_eq!((&told["size"], &told["fit"], &told["diameter"]), (&json!("M3"), &json!("medium"), &json!(3.4)));

    let (hole, _) = add(json!({ "size": "m4", "fit": "fine", "head": "cap" }));
    assert_eq!(hole["diameter"], json!(4.3));
    assert_eq!(hole["style"], json!({ "type": "counterbore", "diameter": 8.0, "depth": 4.4 }));

    let (hole, _) = add(json!({ "size": "M5", "fit": "thread" }));
    assert_eq!((&hole["diameter"], &hole["thread"]), (&json!(4.2), &json!("M5x0.8")));

    // How deep it has to be is for the agent to see, because it says the depth itself.
    let (hole, told) = add(json!({ "size": "M3", "fit": "insert" }));
    assert_eq!((&hole["diameter"], &told["depth"]), (&json!(4.0), &json!(6.7)));
}

#[test]
fn t_tools_108_a_hole_changes_to_another_screw() {
    let bench = Bench::new();
    let (part, sketch) = plate(&bench);
    let made = json!({ "part": part, "kind": through(&sketch), "screw": { "size": "M3", "head": "cap" } });
    let feature = bench.change("add_feature", made)["feature"].clone();
    let change = json!({ "part": part, "feature": feature, "kind": through(&sketch), "screw": { "size": "M4" } });
    assert_eq!(bench.change("edit_feature", change)["screw"]["diameter"], json!(4.5));
    let hole = kind(&bench, &part, &feature);
    assert_eq!((&hole["diameter"], &hole["style"]), (&json!(4.5), &json!({ "type": "simple" })));
}

#[test]
fn t_tools_108_a_hole_that_the_table_does_not_have_is_refused() {
    let bench = Bench::new();
    let (part, sketch) = plate(&bench);
    let refused = |kind: &Value, screw: Value| {
        let error = bench.refused("add_feature", json!({ "part": part, "kind": kind, "screw": screw }));
        assert_eq!(error.code, "INVALID_ARGS");
        error.message
    };
    let hole = through(&sketch);
    let sizes = "screw.size: has to be one of M1.6, M2, M2.5, M3, M4, M5, M6, M8, M10";
    assert_eq!(refused(&hole, json!({ "size": "M7" })), sizes);
    for screw in [
        json!({ "size": "M8", "fit": "insert" }),
        json!({ "size": "M1.6", "head": "countersunk" }),
        json!({ "size": "M3", "fit": "thread", "head": "cap" }),
    ] {
        assert!(refused(&hole, screw).starts_with("screw: there is no such hole. Inserts are for M2 to M6"));
    }

    let mut with_diameter = hole.clone();
    with_diameter["diameter"] = json!(5);
    assert!(refused(&with_diameter, json!({ "size": "M3" })).ends_with("so leave them out"));
    let extrude = json!({ "type": "extrude", "sketch": sketch, "distance": 5 });
    assert_eq!(refused(&extrude, json!({ "size": "M3" })), "screw: only a hole is made for one");

    let without = bench.refused("add_feature", json!({ "part": part, "kind": hole }));
    assert!(without.message.contains("kind.diameter: must be above 0"), "{}", without.message);
    let lonely = json!({ "part": part, "feature": sketch, "off": true, "screw": { "size": "M3" } });
    assert_eq!(bench.refused("edit_feature", lonely).message, "screw: send it together with `kind`");
}

#[test]
fn t_tools_108_a_standard_part_is_made_once() {
    let bench = Bench::new();
    let screw =
        |length: f64| json!({ "what": { "type": "standard", "kind": "cap_screw", "size": "M3", "length": length } });
    let first = bench.change("make_part", screw(10.0));
    assert_eq!((&first["name"], &first["is_new"]), (&json!("Cap screw M3 × 10 (ISO 4762)"), &json!(true)));
    assert_eq!(first["changed"], json!([part_ref(&first["part"])]));

    let again = bench.change("make_part", screw(10.0));
    assert_eq!((&again["part"], &again["is_new"], &again["changed"]), (&first["part"], &json!(false), &json!([])));
    assert_eq!(bench.change("make_part", screw(12.0))["is_new"], json!(true));

    let nut = json!({ "what": { "type": "standard", "kind": "nut", "size": "M3" } });
    assert_eq!(bench.change("make_part", nut)["name"], "Nut M3 (ISO 4032)");
}

#[test]
fn t_tools_108_a_standard_part_that_does_not_exist_is_refused_with_the_sizes_that_do() {
    let bench = Bench::new();
    let refused = |kind: &str, size: &str, length: Option<f64>| {
        let mut what = json!({ "type": "standard", "kind": kind, "size": size });
        if let Some(length) = length {
            what["length"] = json!(length);
        }
        let error = bench.refused("make_part", json!({ "what": what }));
        assert_eq!(error.code, "INVALID_ARGS");
        error.message
    };
    let sizes = refused("button_head_screw", "M2", Some(5.0));
    assert_eq!(sizes, "size has to be one of M3, M4, M5, M6, M8, M10 for a button head screw");
    assert_eq!(refused("cap_screw", "M3", None), "length is needed for a cap screw");
    assert_eq!(refused("nut", "M3", Some(5.0)), "length cannot be chosen, a nut has one length for each size");
}
