//! Boards that follow a sketch of a part and stand in assemblies.

use serde_json::{Value, json};

use crate::{
    electronics::{TwoResistors, two_resistors},
    support::{Bench, BoxIds},
};

fn follow(case: &BoxIds) -> Value {
    json!({ "type": "follow_sketch", "part": case.part, "sketch": case.sketch })
}

fn outline(bench: &Bench, board: &Value) -> Value {
    bench.call("get_board", json!({ "board": board, "list": "outline" })).unwrap()["outline"].clone()
}

#[test]
fn a_board_follows_the_sketch_of_a_part() {
    let bench = Bench::new();
    let TwoResistors { board, .. } = two_resistors(&bench);
    let case = bench.add_box("Case", [60.0, 40.0, 10.0]);
    let area = json!({ "type": "add_area", "net": "MID", "layers": ["F.Cu"] });
    let both = json!({ "board": board, "edits": [follow(&case), area] });
    assert_eq!(bench.refused("edit_board", both).code, "NO_OUTLINE", "the sketch is only looked at afterwards");

    let edited = bench.change("edit_board", json!({ "board": board, "edits": [follow(&case)] }));
    assert_eq!(edited["changed"], json!([{ "type": "board", "id": board }]));
    assert_eq!(outline(&bench, &board), json!([{ "type": "sketch", "part": case.part, "sketch": case.sketch }]));
    bench.change("edit_board", json!({ "board": board, "edits": [area] }));
    let areas = bench.call("get_board", json!({ "board": board, "list": "areas" })).unwrap();
    assert_eq!(areas["areas"][0]["outline"], json!([[0.0, 0.0], [60.0, 0.0], [60.0, 40.0], [0.0, 40.0]]));

    let extrusion = json!({ "type": "follow_sketch", "part": case.part, "sketch": case.extrude });
    let refused = bench.refused("edit_board", json!({ "board": board, "edits": [extrusion] }));
    assert_eq!((&*refused.code, refused.message.contains("must be a sketch")), ("INVALID_ARGS", true), "{refused}");
}

#[test]
fn a_board_stands_in_an_assembly_like_a_part() {
    let bench = Bench::new();
    let TwoResistors { board, .. } = two_resistors(&bench);
    let case = bench.add_box("Case", [60.0, 40.0, 10.0]);
    let assembly = bench.change("add_assembly", json!({ "name": "Lamp" }))["assembly"].clone();
    let edits = json!([
        { "type": "add_instance", "instance": { "part": case.part, "grounded": true } },
        { "type": "add_instance", "instance": { "id": "lamp", "board": board } },
    ]);
    let edited = bench.change("edit_assembly", json!({ "assembly": assembly, "edits": edits }));
    let read = || bench.call("get_model", json!({ "item": { "type": "assembly", "id": assembly } })).unwrap();
    let lamp = &read()["instances"][1];
    assert_eq!((&lamp["id"], &lamp["board"], lamp.get("part")), (&edited["ids"]["lamp"], &board, None));
    let bill = bench.call("get_bom", json!({ "assembly": assembly })).unwrap();
    let rows = json!([
        { "number": 1, "part": case.part, "name": "Case", "quantity": 1 },
        { "number": 2, "board": board, "name": "Divider", "quantity": 1 },
    ]);
    assert_eq!(bill["rows"], rows);

    let nothing = json!({ "assembly": assembly, "edits": [{ "type": "add_instance", "instance": { "name": "?" } }] });
    let refused = bench.refused("edit_assembly", nothing);
    assert_eq!((&*refused.code, refused.message.contains("`board`")), ("INVALID_ARGS", true), "{refused}");

    let deleted = bench.change("delete_item", json!({ "item": { "type": "board", "id": board } }));
    let problem = deleted["problems"].as_array().unwrap().iter().find(|problem| problem["assembly"] == assembly);
    let problem = problem.unwrap_or_else(|| panic!("{deleted}"));
    assert_eq!((&problem["instance"], &read()["missing_instances"]), (&edited["ids"]["lamp"], &json!([lamp["id"]])));
    assert!(problem.to_string().contains("its board was deleted"), "{problem}");
}

#[test]
fn t_tools_15_a_board_is_joined_and_compared_with_the_case_around_it() {
    let bench = Bench::new();
    let TwoResistors { board, .. } = two_resistors(&bench);
    let edit_board = |edits: Value| bench.change("edit_board", json!({ "board": board, "edits": edits }));
    edit_board(json!([
        { "type": "set_outline", "shapes": [
            { "type": "rectangle", "from": [0, 0], "to": [50, 30] },
            { "type": "circle", "center": [4, 4], "radius": 1.6 },
        ] },
        { "type": "place", "component": "R1", "at": [15, 15] },
        { "type": "place", "component": "R2", "at": [35, 15] },
    ]));
    let set_height = |height: Value| json!([{ "type": "set_height", "component": "R1", "height": height }]);
    edit_board(set_height(Value::Null));

    let (lid, post) = (bench.add_box("Lid", [50.0, 30.0, 2.0]), bench.add_box("Post", [3.0, 3.0, 5.0]));
    let assembly = bench.change("add_assembly", json!({ "name": "Lamp" }))["assembly"].clone();
    let edit = |edits: Value| bench.change("edit_assembly", json!({ "assembly": assembly, "edits": edits }));
    let low = json!({ "translation": [0, 0, 1.8], "rotation": [0, 0, 0, 1] });
    let ids = edit(json!([
        { "type": "add_instance", "instance": { "id": "board", "board": board, "grounded": true } },
        { "type": "add_instance", "instance": { "id": "lid", "part": lid.part, "placement": low } },
        { "type": "add_instance", "instance": { "id": "hole", "part": post.part } },
        { "type": "add_instance", "instance": { "id": "edge", "part": post.part } },
    ]))["ids"]
        .clone();

    let nearest = |mut filters: Value| {
        (filters["board"], filters["limit"]) = (board.clone(), json!(1));
        bench.call("get_topology", filters).unwrap()["shapes"][0]["reference"].clone()
    };
    let hole = nearest(json!({ "surface": "cylinder", "near": [4, 4, 0] }));
    let edge = nearest(json!({ "kind": "edge", "near": [50, 15, 1.6] }));
    let join = |child: &str, shape: Value| {
        json!({ "type": "add_joint", "joint": {
            "parent": { "instance": ids["board"], "at": { "type": "shape", "shape": shape } },
            "child": { "instance": ids[child], "at": { "type": "origin" } },
            "motion": { "type": "rigid" },
        } })
    };
    edit(json!([join("hole", hole), join("edge", edge)]));
    let shown = bench.call("get_model", json!({ "item": { "type": "assembly", "id": assembly } })).unwrap();
    let place = |child: &str| {
        let found = shown["placements"][ids[child].as_str().unwrap()]["translation"].clone();
        [0, 1].map(|axis: usize| (found[axis].as_f64().unwrap() * 1e6).round() / 1e6)
    };
    assert_eq!((place("hole"), place("edge")), ([4.0, 4.0], [50.0, 15.0]), "{shown}");

    let compare = || bench.call("check_interference", json!({ "assembly": assembly })).unwrap();
    let with_lid = |checked: &Value| {
        let overlaps = checked["overlaps"].as_array().unwrap();
        let of_lid = overlaps.iter().filter(|hit| hit["a"] == ids["lid"] || hit["b"] == ids["lid"]);
        let on_board = of_lid.filter(|hit| hit["a"] == ids["board"] || hit["b"] == ids["board"]);
        let named = on_board.map(|hit| hit["a_component"].as_str().or(hit["b_component"].as_str()).unwrap().to_owned());
        named.collect::<Vec<_>>()
    };
    let checked = compare();
    let unknown = &checked["unknown_heights"];
    assert_eq!((&unknown[0]["instance"], &unknown[0]["components"]), (&ids["board"], &json!(["R1", "R2"])));
    assert_eq!((with_lid(&checked), &checked["boxes"]), (vec![], &json!([])));

    edit_board(set_height(json!(0.45)));
    let checked = compare();
    // They have no 3D shape, so nothing better than a box could have been compared.
    assert_eq!((&checked["unknown_heights"], &checked["boxes"]), (&json!([]), &json!([])));
    assert_eq!(with_lid(&checked), ["R1", "R2"], "one footprint, one height: {checked}");
    let from_lid = |component: &str| {
        let resistor = json!({ "instance": ids["board"], "component": component });
        let model = json!({ "type": "assembly", "id": assembly });
        bench.call("measure", json!({ "model": model, "a": { "instance": ids["lid"] }, "b": resistor }))
    };
    let measured = from_lid("R1").unwrap();
    let told = ["distance", "points", "shares_space"].map(|name| measured[name].clone());
    assert_eq!(json!(told), json!([0.0, null, true]), "{measured}");
    assert_eq!(from_lid("R9").unwrap_err().code, "NOT_FOUND");

    let refused = bench.refused("edit_board", json!({ "board": board, "edits": set_height(json!(-1)) }));
    assert_eq!((&*refused.code, refused.message.contains("height")), ("INVALID_ARGS", true), "{refused}");
    let nobody = json!([{ "type": "set_height", "component": "R9", "height": 1 }]);
    assert_eq!(bench.refused("edit_board", json!({ "board": board, "edits": nobody })).code, "NOT_FOUND");
}
