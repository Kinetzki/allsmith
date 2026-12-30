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
    for known in ["polygon", "take_edges"] {
        assert!(unknown_tool.message.contains(known), "it lists what there is: {}", unknown_tool.message);
    }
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

/// A plate of 40 x 30 x 10 mm, and what takes edges of it over into a sketch at the height of its top.
fn sketch_on_plate(bench: &Bench) -> (BoxIds, Value, impl Fn(Value) -> Value + use<>) {
    let plate = bench.add_box("Plate", [40.0, 30.0, 10.0]);
    let empty = json!({ "part": plate.part, "plane": { "type": "xy", "offset": 10 } });
    let sketch = bench.change("add_sketch", empty)["sketch"].clone();
    let (part, drawn) = (plate.part.clone(), sketch.clone());
    let take = move |shapes: Value| json!({ "part": part, "sketch": drawn, "tool": { "type": "take_edges", "shapes": shapes } });
    (plate, sketch, take)
}

#[test]
fn t_tools_106_edges_are_taken_by_their_references_and_those_that_cannot_be_are_named() {
    let bench = Bench::new();
    let (plate, sketch, take) = sketch_on_plate(&bench);
    let edges = |direction: [i32; 3]| bench.shapes(&plate.part, json!({ "kind": "edge", "direction": direction }));
    let upright = edges([0, 0, 1])[0]["reference"].clone();
    let face = bench.face(&plate.part, [0, 0, 1]);

    let reply = bench.change("use_sketch_tool", take(json!([upright, face])));
    assert_eq!(kinds(&reply["made"]), [4, 4, 0, 0], "{reply}");
    let lines = reply["made"]["first"].as_array().unwrap().iter().filter(|entity| entity.get("follows").is_some());
    assert_eq!(lines.count(), 4);
    let left_out = json!([{ "edge": upright, "reason": "stands at a right angle to the sketch" }]);
    assert_eq!((&reply["left_out"]["first"], &reply["under_constrained"]), (&left_out, &json!([])));

    let again = bench.refused("use_sketch_tool", take(json!([face])));
    assert_eq!(again.code, "INVALID_ARGS");
    assert!(again.message.contains("is followed already"), "{}", again.message);
    let line = reply["made"]["first"].as_array().unwrap().last().unwrap()["id"].clone();
    let trim = json!({ "part": plate.part, "sketch": sketch, "tool": { "type": "trim", "curve": line, "at": [0, 5] } });
    let held = bench.refused("use_sketch_tool", trim);
    assert!(held.message.contains("let go of the edge first"), "{}", held.message);
    let let_go = json!({ "part": plate.part, "sketch": sketch, "edits": [{ "type": "let_go", "entity": line }] });
    bench.change("edit_sketch", let_go);
    let taken_again = bench.change("use_sketch_tool", take(json!([face])));
    assert_eq!(kinds(&taken_again["made"]), [0, 1, 0, 0], "its corners are still there: {taken_again}");
}

#[test]
fn t_tools_106_an_old_reference_and_a_mistake_are_refused() {
    let bench = Bench::new();
    let (plate, _, take) = sketch_on_plate(&bench);
    let mut old = bench.shapes(&plate.part, json!({ "kind": "edge" }))[0]["reference"].clone();
    old["name"] = json!(old["name"].as_str().unwrap().replace("/side/", "/side/9"));
    let lost = bench.refused("use_sketch_tool", take(json!([old])));
    assert_eq!((&*lost.code, &lost.details["reference"]), ("REF_LOST", &old));

    let nothing = bench.refused("use_sketch_tool", take(json!([])));
    assert_eq!(nothing.details["field"], "shapes");
    let mut without = take(json!([]));
    without["tool"].as_object_mut().unwrap().remove("shapes");
    let without = bench.refused("use_sketch_tool", without);
    assert!(without.message.contains("tool: missing field `shapes`"), "{}", without.message);
    let mut with_more = take(json!([old]));
    with_more["tool"]["radius"] = json!(3);
    let with_more = bench.refused("use_sketch_tool", with_more);
    assert!(with_more.message.contains("unknown field `radius`"), "{}", with_more.message);
}

#[test]
fn t_tools_106_a_script_takes_edges_and_draws_beside_them_in_one_step() {
    let bench = Bench::new();
    let (plate, sketch, _) = sketch_on_plate(&bench);
    let face = bench.face(&plate.part, [0, 0, 1]);
    let before = bench.revision();
    let code = format!(
        "const at = {{ part: {part}, sketch: {sketch} }};
        const taken = design.use_sketch_tool({{ ...at, tool: {{ type: 'take_edges', shapes: [{face}], construction: true }} }});
        const curves = taken.made.first.filter((entity) => entity.follows).map((entity) => entity.id);
        return design.use_sketch_tool({{ ...at, tool: {{ type: 'offset', curves, distance: -3 }} }}).made.total;",
        part = plate.part,
    );
    let ran = bench.change("run_script", json!({ "code": code }));
    assert_eq!((bench.revision(), &ran["result"]), (before + 1, &json!(12)), "{ran}");
}
