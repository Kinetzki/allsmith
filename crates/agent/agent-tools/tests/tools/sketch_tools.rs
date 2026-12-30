//! What takes many edits in a sketch, with one call.

use serde_json::{Value, json};

use crate::support::{Bench, BoxIds, part_ref};

fn draw(plate: &BoxIds, tool: Value) -> Value {
    json!({ "part": plate.part, "sketch": plate.sketch, "tool": tool })
}

/// How many points, lines, arcs and circles are among the first that a reply lists.
fn kinds(made: &Value) -> [usize; 4] {
    let first = made["first"].as_array().unwrap();
    let count = |kind: &str| first.iter().filter(|entity| entity["geometry"]["type"] == kind).count();
    ["point", "line", "arc", "circle"].map(count)
}

fn numbers(sizes: &Value) -> Vec<f64> {
    sizes["first"].as_array().unwrap().iter().map(|size| size["rule"]["value"].as_f64().unwrap()).collect()
}

fn ids_in_sketch(bench: &Bench, plate: &BoxIds) -> Vec<Value> {
    let shown = bench.call("get_model", json!({ "item": part_ref(&plate.part) })).unwrap();
    let entities = shown["features"][0]["kind"]["sketch"]["entities"].as_array().unwrap().clone();
    entities.into_iter().map(|entity| entity["id"].clone()).collect()
}

#[test]
fn t_tools_105_the_reply_names_what_each_tool_has_made() {
    let label = |plate: &BoxIds, name: &str| plate.labels[format!("base.{name}")].clone();
    type Wish = fn(&dyn Fn(&str) -> Value) -> Value;
    let cases: [(&str, Wish, [usize; 4], &[f64]); 6] = [
        ("slot", |_| json!({ "type": "slot", "from": [12, 15], "to": [28, 15], "width": 8 }), [6, 2, 2, 0], &[16., 8.]),
        (
            "polygon",
            |_| json!({ "type": "polygon", "center": [20, 15], "sides": 6, "across": 10 }),
            [7, 6, 0, 1],
            &[10.],
        ),
        (
            "round_corner",
            |id| json!({ "type": "round_corner", "point": id("top_right"), "radius": 5 }),
            [3, 0, 1, 0],
            &[5.],
        ),
        (
            "bevel_corner",
            |id| json!({ "type": "bevel_corner", "point": id("top_right"), "size": 4 }),
            [2, 1, 0, 0],
            &[4., 4.],
        ),
        (
            "offset",
            |id| json!({ "type": "offset", "curves": (["bottom", "right", "top", "left"].map(id)), "distance": -3 }),
            [4, 4, 0, 4],
            &[3.],
        ),
        (
            "mirror",
            |id| json!({ "type": "mirror", "entities": [id("top"), id("bottom")], "line": id("right") }),
            [2, 2, 0, 0],
            &[],
        ),
    ];
    for (name, tool, made, sizes) in cases {
        let bench = Bench::new();
        let plate = bench.add_box("Plate", [40.0, 30.0, 10.0]);
        let known = ids_in_sketch(&bench, &plate);
        let reply = bench.change("use_sketch_tool", draw(&plate, tool(&|id| label(&plate, id))));
        assert_eq!(kinds(&reply["made"]), made, "{name}: {reply}");
        assert_eq!(numbers(&reply["sizes"]), sizes, "{name}: {reply}");
        assert_eq!(reply["dropped"], json!([]), "{name}");
        assert_eq!(reply["changed"], json!([part_ref(&plate.part)]), "{name}");
        let new = ids_in_sketch(&bench, &plate).into_iter().filter(|id| !known.contains(id));
        let named = reply["made"]["first"].as_array().unwrap().iter().map(|entity| entity["id"].clone());
        assert_eq!(new.collect::<Vec<_>>(), named.collect::<Vec<_>>(), "{name}");
        assert_eq!(bench.snapshot().undo.as_ref().unwrap().actor, allsmith_session::Actor::Agent);
    }
}

#[test]
fn t_tools_105_trimming_names_the_constraints_that_went() {
    let bench = Bench::new();
    let plate = bench.add_box("Plate", [40.0, 30.0, 10.0]);
    let trim = json!({ "type": "trim", "curve": plate.labels["base.top"], "at": [20, 30] });
    let reply = bench.change("use_sketch_tool", draw(&plate, trim));
    assert_eq!(reply["made"]["total"], 0);
    let gone: Vec<_> = reply["dropped"]["first"].as_array().unwrap().iter().map(|rule| &rule["id"]).collect();
    assert_eq!(gone, [&plate.labels["base.top_horizontal"]]);
}

#[test]
fn t_tools_105_a_refusal_says_why() {
    let bench = Bench::new();
    let plate = bench.add_box("Plate", [40.0, 30.0, 10.0]);
    let corner = &plate.labels["base.top_right"];
    let refused = |tool| bench.refused("use_sketch_tool", draw(&plate, tool));

    let too_large = refused(json!({ "type": "round_corner", "point": corner, "radius": 31 }));
    assert_eq!(too_large.code, "INVALID_ARGS");
    assert!(too_large.message.contains("at most 29.999 mm"), "{}", too_large.message);
    let no_corner = refused(json!({ "type": "round_corner", "point": plate.labels["base.top"], "radius": 3 }));
    assert_eq!(no_corner.details["field"], "point");
    let unknown_tool = refused(json!({ "type": "star", "center": [0, 0] }));
    assert!(unknown_tool.message.contains("polygon"), "it lists what there is: {}", unknown_tool.message);
    let without_size = refused(json!({ "type": "slot", "from": [0, 0], "to": [9, 0] }));
    assert!(without_size.message.contains("width"), "{}", without_size.message);
}

#[test]
fn t_tools_105_a_script_can_round_all_corners_in_one_step() {
    let bench = Bench::new();
    let plate = bench.add_box("Plate", [40.0, 30.0, 10.0]);
    let before = bench.revision();
    let corners =
        ["bottom_left", "bottom_right", "top_right", "top_left"].map(|name| &plate.labels[format!("base.{name}")]);
    let code = format!(
        "for (const point of {}) design.use_sketch_tool({{ part: {}, sketch: {}, tool: {{ type: 'round_corner', point, radius: 2 }} }});",
        json!(corners),
        plate.part,
        plate.sketch,
    );
    bench.change("run_script", json!({ "code": code }));
    assert_eq!(bench.revision(), before + 1);
    assert_eq!(ids_in_sketch(&bench, &plate).len(), 8 + 4 * 4);
}
