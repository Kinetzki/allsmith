//! Colours, materials and weights.

use allsmith_agent_tools::{ToolDispatcher, tool_definitions};
use allsmith_doc_model::MATERIALS;
use serde_json::{Value, json};

use crate::support::{Bench, part_ref};

/// What the overview and the part by itself show.
fn look(bench: &Bench, part: &Value) -> [Option<Value>; 2] {
    let overview = bench.call("get_model", json!({})).unwrap();
    let listed = overview["parts"].as_array().unwrap().iter().find(|one| one["id"] == *part).cloned().unwrap();
    let alone = bench.call("get_model", json!({ "item": part_ref(part) })).unwrap();
    ["color", "material"].map(|field| {
        assert_eq!(listed.get(field), alone.get(field));
        alone.get(field).cloned()
    })
}

#[test]
fn t_tools_109_an_agent_gives_a_part_a_color_and_a_material() {
    let bench = Bench::new();
    let part = bench.add_box("Base", [30.0, 20.0, 10.0]).part;
    let set = |mut change: Value| {
        change["part"] = part.clone();
        bench.change("set_look", change)
    };
    let steel = json!({ "name": "Steel", "density": 7850.0 });
    assert_eq!(look(&bench, &part), [None, None]);

    let changed = set(json!({ "color": "#ff8000", "material": "steel" }));
    assert_eq!(changed["changed"], json!([part_ref(&part)]));
    assert_eq!(look(&bench, &part), [Some(json!("#ff8000")), Some(steel.clone())]);
    bench.tools.dispatch("render_view", json!({ "model": part_ref(&part) })).unwrap();
    let drawn = bench.renderer.drawn.lock().unwrap()[0].scene[0].color;
    assert!(drawn[0] == 1.0 && (drawn[1] - 0.21586).abs() < 1e-5 && drawn[2] == 0.0, "{drawn:?}");

    set(json!({ "color": null }));
    assert_eq!(look(&bench, &part), [None, Some(steel)], "what is left out stays");
    let oak = json!({ "name": "Oak", "density": 720.0 });
    set(json!({ "material": oak }));
    assert_eq!(look(&bench, &part), [None, Some(oak)]);
    set(json!({ "color": "#000000" }));
    set(json!({ "material": null }));
    assert_eq!(look(&bench, &part), [Some(json!("#000000")), None]);
}

#[test]
fn t_tools_109_what_cannot_be_a_look_is_refused_with_its_field() {
    let bench = Bench::new();
    let part = bench.add_box("Base", [30.0, 20.0, 10.0]).part;
    for (change, named) in [
        (json!({}), "`color` or `material`"),
        (json!({ "color": "red" }), "#1e90ff"),
        (json!({ "material": "Unobtainium" }), "Unobtainium"),
        (json!({ "material": 7850 }), "the name of a material"),
        (json!({ "material": { "name": "Oak" } }), "the name of a material"),
        (json!({ "material": { "name": "Oak", "density": 0 } }), "density"),
    ] {
        let mut arguments = change.clone();
        arguments["part"] = part.clone();
        let refused = bench.refused("set_look", arguments);
        assert!(refused.code == "INVALID_ARGS" && refused.message.contains(named), "{change}: {refused}");
    }
    let nobody = json!({ "part": "00000000-0000-0000-0000-000000000001", "color": "#ff8000" });
    assert_eq!(bench.refused("set_look", nobody).code, "NOT_FOUND");
}

#[test]
fn t_tools_109_the_text_names_every_material_to_choose_from() {
    let tool = tool_definitions().into_iter().find(|tool| tool.name == "set_look").unwrap();
    let listed: Vec<&str> = tool.description.lines().filter_map(|line| line.strip_prefix("- ")).collect();
    let names: Vec<&str> = listed.iter().flat_map(|line| line.split_once(": ").unwrap().1.split(", ")).collect();
    assert_eq!(names, MATERIALS.iter().flat_map(|(_, group)| group.iter().map(|(name, _)| *name)).collect::<Vec<_>>());
}

#[test]
fn t_tools_109_measure_tells_the_weight_of_a_part_and_of_an_assembly() {
    let bench = Bench::new();
    let [base, lid] = [("Base", 10.0), ("Lid", 2.0)].map(|(name, z)| bench.add_box(name, [30.0, 20.0, z]).part);
    let weigh = |model: Value| bench.call("measure", json!({ "model": model })).unwrap();
    let unknown = json!({
        "revision": bench.revision(),
        "grams": 0.0,
        "center": null,
        "without_material": [base],
        "boards": [],
    });
    assert_eq!(weigh(part_ref(&base)), unknown);

    bench.change("set_look", json!({ "part": base, "material": "PLA" }));
    let known = weigh(part_ref(&base));
    assert_eq!((&known["grams"], &known["center"]), (&json!(7.44), &json!([15.0, 10.0, 5.0])));
    assert_eq!(known["without_material"], json!([]));

    let assembly = bench.change("add_assembly", json!({ "name": "Box" }))["assembly"].clone();
    let board = bench.change("add_board", json!({ "name": "Main" }))["board"].clone();
    let at = |x: f64| json!({ "translation": [x, 0, 0], "rotation": [0, 0, 0, 1] });
    let edits = json!([
        { "type": "add_instance", "instance": { "part": base, "grounded": true } },
        { "type": "add_instance", "instance": { "part": base, "placement": at(100.0) } },
        { "type": "add_instance", "instance": { "part": lid, "placement": at(500.0) } },
        { "type": "add_instance", "instance": { "board": board } },
    ]);
    bench.change("edit_assembly", json!({ "assembly": assembly, "edits": edits }));
    let whole = weigh(json!({ "type": "assembly", "id": assembly }));
    let expected = json!({
        "revision": bench.revision(),
        "grams": 14.88,
        "center": [65.0, 10.0, 5.0],
        "without_material": [lid],
        "boards": [board],
    });
    assert_eq!(whole, expected);

    let side = json!({ "shape": bench.face(&base, [1, 0, 0]) });
    for (given, missing) in [("a", "b"), ("b", "a")] {
        let half = json!({ "model": part_ref(&base), given: side });
        let refused = bench.call("measure", half).unwrap_err();
        assert!(refused.code == "INVALID_ARGS" && refused.message.starts_with(missing), "{refused}");
    }
}
