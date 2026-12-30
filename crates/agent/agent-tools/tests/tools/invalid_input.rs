use serde_json::{Value, json};

use crate::support::Bench;

const NOWHERE: &str = "00000000-0000-4000-8000-000000000000";

#[test]
fn t_tools_02_invalid_arguments_never_reach_the_session() {
    let bench = Bench::new();
    let made = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let revision = bench.revision();
    let extrude = |change: &dyn Fn(&mut Value)| {
        let kind = json!({ "type": "extrude", "sketch": made.sketch, "distance": 5 });
        let mut arguments = json!({ "base_revision": revision, "part": made.part, "kind": kind });
        change(&mut arguments);
        arguments
    };
    let without = |field: &'static str| {
        extrude(&|arguments| {
            arguments.as_object_mut().unwrap().remove(field);
        })
    };
    let cases = [
        ("missing field", without("part"), "missing field `part`"),
        ("no base revision", without("base_revision"), "missing field `base_revision`"),
        ("wrong type", extrude(&|a| a["kind"]["distance"] = json!("5")), "kind: invalid type"),
        ("unknown field", extrude(&|a| a["depth"] = json!(5)), "unknown field `depth`"),
        ("unknown nested field", extrude(&|a| a["kind"]["depth"] = json!(5)), "unknown field `depth`"),
        (
            "field that the tag does not take",
            extrude(&|a| a["kind"]["operation"] = json!({ "type": "new_body", "target": null })),
            "unknown field `kind.operation.target`",
        ),
        ("not a number", extrude(&|a| a["kind"]["distance"] = json!(f64::NAN)), "kind: invalid type: null"),
        ("not a number as text", extrude(&|a| a["kind"]["distance"] = json!("NaN")), "kind: invalid type"),
        ("huge string", extrude(&|a| a["name"] = json!("x".repeat(1_000_000))), "name is too long"),
        ("negative size", extrude(&|a| a["kind"]["distance"] = json!(-5)), "distance"),
        ("not an id", extrude(&|a| a["part"] = json!("Plate")), "part: "),
        ("negative revision", extrude(&|a| a["base_revision"] = json!(-1)), "base_revision: "),
        ("a list", json!([1, 2]), "must be a JSON object"),
    ];
    let before = bench.state();
    for (case, arguments, expected) in cases {
        let error = bench.call("add_feature", arguments).unwrap_err();
        assert_eq!(error.code, "INVALID_ARGS", "{case}: {error}");
        assert!(error.message.contains(expected), "{case}: {} does not contain {expected}", error.message);
        assert_eq!(bench.state(), before, "{case}");
    }
}

#[test]
fn t_tools_02_every_changing_tool_insists_on_a_revision() {
    let bench = Bench::new();
    let before = bench.state();
    let edits = json!([]);
    for (tool, arguments) in [
        ("add_part", json!({ "name": "a" })),
        ("add_assembly", json!({ "name": "a" })),
        ("add_drawing", json!({ "name": "a" })),
        ("rename_item", json!({ "item": { "type": "project" }, "name": "a" })),
        ("delete_item", json!({ "item": { "type": "part", "id": NOWHERE } })),
        ("set_units", json!({ "units": "inches" })),
        ("choose_for_export", json!({ "items": [{ "type": "part", "id": NOWHERE }], "chosen": false })),
        ("edit_numbers", json!({ "edits": edits })),
        ("add_sketch", json!({ "part": NOWHERE, "plane": { "type": "xy" } })),
        ("edit_sketch", json!({ "part": NOWHERE, "sketch": NOWHERE, "edits": edits })),
        ("add_feature", json!({ "part": NOWHERE, "kind": { "type": "fillet", "edges": [], "radius": 1 } })),
        (
            "edit_feature",
            json!({ "part": NOWHERE, "feature": NOWHERE, "kind": { "type": "fillet", "edges": [], "radius": 1 } }),
        ),
        ("delete_feature", json!({ "part": NOWHERE, "feature": NOWHERE })),
        ("make_part", json!({ "what": { "type": "copy", "part": NOWHERE } })),
        ("set_look", json!({ "part": NOWHERE, "color": "#ff8000" })),
        ("edit_assembly", json!({ "assembly": NOWHERE, "edits": edits })),
        ("edit_drawing", json!({ "drawing": NOWHERE, "edits": edits })),
        ("add_circuit", json!({ "name": "a" })),
        ("edit_circuit", json!({ "circuit": NOWHERE, "edits": edits })),
        ("add_board", json!({ "name": "a" })),
        ("edit_board", json!({ "board": NOWHERE, "edits": edits })),
        ("use_board_tool", json!({ "board": NOWHERE, "tool": { "type": "align", "components": [], "to": "left" } })),
        ("undo", json!({})),
        ("redo", json!({})),
        ("import_step", json!({ "path": "a.step" })),
        ("add_shape", json!({ "footprint": "a", "path": "a.step" })),
        ("turn_shape", json!({ "footprint": "a" })),
        ("import_kicad", json!({ "path": "a.kicad_pro" })),
        ("run_script", json!({ "code": "return 1" })),
    ] {
        let error = bench.call(tool, arguments).unwrap_err();
        assert_eq!((error.code.as_str(), error.message.as_str()), ("INVALID_ARGS", "missing field `base_revision`"));
    }
    assert_eq!(bench.state(), before);
}

#[test]
fn t_tools_02_labels_and_shapes_are_checked_too() {
    let bench = Bench::new();
    let part = bench.change("add_part", json!({ "name": "Plate" }))["part"].clone();
    let line = |start: &str| json!([{ "id": "l", "geometry": { "type": "line", "start": start, "end": "l" } }]);
    for (more, expected) in [
        (json!({ "entities": line("nowhere") }), "`nowhere` is neither a UUID nor the label"),
        (json!({ "shapes": [{ "type": "circle", "label": "c", "center": [0, 0] }] }), "missing field `radius`"),
        (json!({ "shapes": [{ "type": "star", "label": "s" }] }), "unknown variant `star`"),
        (json!({ "shapes": "circle" }), "expected a sequence"),
        (json!({ "shapes": [], "entities": 7 }), "entities"),
    ] {
        let mut arguments = json!({ "part": part, "plane": { "type": "xy" } });
        arguments.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let error = bench.refused("add_sketch", arguments);
        assert_eq!(error.code, "INVALID_ARGS");
        assert!(error.message.contains(expected), "{} does not contain {expected}", error.message);
    }
}

#[test]
fn unknown_tools_are_refused() {
    let error = Bench::new().call("save", json!({})).unwrap_err();
    assert_eq!(error.code, "UNKNOWN_TOOL");
}

#[test]
fn t_tools_04_errors_carry_only_code_message_and_safe_details() {
    let bench = Bench::new();
    let made = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let missing = bench.call("get_model", json!({ "item": { "type": "part", "id": NOWHERE } })).unwrap_err();
    assert_eq!(missing.code, "NOT_FOUND");
    let missing = bench.refused("delete_feature", json!({ "part": made.part, "feature": NOWHERE }));
    assert_eq!(missing.code, "NOT_FOUND");
    assert_eq!(missing.details, json!({ "what": "feature", "id": NOWHERE }));

    let outside = r"C:\Users\someone\part.step";
    let arguments = json!({ "item": { "type": "part", "id": made.part }, "format": "step", "path": outside });
    let error = bench.call("export_file", arguments).unwrap_err();
    assert_eq!(error.code, "PATH_OUTSIDE_PROJECT");
    assert!(!json!(error).to_string().contains("someone"), "{error}");
}
