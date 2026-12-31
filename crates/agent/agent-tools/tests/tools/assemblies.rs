use serde_json::{Value, json};

use crate::{
    electronics::{TwoResistors, two_resistors},
    support::{Bench, part_ref},
};

#[test]
fn t_tools_06_instances_interference_and_parts_list() {
    let bench = Bench::new();
    let cube = bench.add_box("Cube", [10.0, 10.0, 10.0]);
    let rod = bench.add_box("Rod", [2.0, 2.0, 50.0]);
    let assembly = bench.change("add_assembly", json!({ "name": "Stack" }))["assembly"].clone();
    let placed = |x: f64| json!({ "translation": [x, 0, 0], "rotation": [0, 0, 0, 1] });
    let edits = json!([
        { "type": "add_instance", "instance": { "id": "left", "part": cube.part, "grounded": true } },
        { "type": "add_instance", "instance": { "id": "right", "part": cube.part, "placement": placed(7.5) } },
        { "type": "add_instance", "instance": { "part": rod.part, "name": "Far rod", "placement": placed(100.0) } },
    ]);
    let edited = bench.change("edit_assembly", json!({ "assembly": assembly, "edits": edits }));
    let (left, right) = (edited["ids"]["left"].clone(), edited["ids"]["right"].clone());
    assert_eq!(edited["ids"].as_object().unwrap().len(), 2);
    assert_eq!(edited["changed"], json!([{ "type": "assembly", "id": assembly }]));

    let revision = bench.revision();
    let checked = bench.call("check_interference", json!({ "assembly": assembly })).unwrap();
    let overlaps = json!([{ "a": left, "b": right, "volume": 250.0 }]);
    let expected = json!({
        "revision": revision,
        "overlaps": overlaps,
        "total": 1,
        "unknown_heights": [],
        "uncertain_heights": [],
        "boxes": [],
        "without_body": {},
    });
    assert_eq!(checked, expected);
    let bom = bench.call("get_bom", json!({ "assembly": assembly })).unwrap();
    assert_eq!(bom["revision"], revision);
    let mut rows = bom["rows"].as_array().unwrap().clone();
    let numbers: Vec<_> = rows.iter_mut().map(|row| row.as_object_mut().unwrap().remove("number").unwrap()).collect();
    assert_eq!(numbers, [1, 2]);
    rows.sort_by_key(|row| row["name"].to_string());
    assert_eq!(
        rows,
        [
            json!({ "part": cube.part, "name": "Cube", "quantity": 2 }),
            json!({ "part": rod.part, "name": "Rod", "quantity": 1 })
        ]
    );

    let moved = json!([{ "type": "place_instance", "instance": right, "placement": placed(10.0), "grounded": false }]);
    bench.change("edit_assembly", json!({ "assembly": assembly, "edits": moved }));
    let checked = bench.call("check_interference", json!({ "assembly": assembly })).unwrap();
    assert_eq!(checked["overlaps"], json!([]), "touching is not interference");
}

#[test]
fn t_tools_110_distances_are_told_with_four_decimals_and_both_points() {
    let bench = Bench::new();
    let cube = bench.add_box("Cube", [10.0, 10.0, 10.0]).part;
    let assembly = bench.change("add_assembly", json!({ "name": "Stack" }))["assembly"].clone();
    let placed = |x: f64| json!({ "translation": [x, 0, 0], "rotation": [0, 0, 0, 1] });
    let edits = json!([
        { "type": "add_instance", "instance": { "id": "left", "part": cube, "grounded": true } },
        { "type": "add_instance", "instance": { "id": "right", "part": cube, "placement": placed(10.123_456) } },
        { "type": "add_instance", "instance": { "id": "far", "part": cube, "placement": placed(50.0) } },
    ]);
    let ids = bench.change("edit_assembly", json!({ "assembly": assembly, "edits": edits }))["ids"].clone();
    let [east, west] = [1, -1].map(|x| bench.face(&cube, [x, 0, 0]));
    let of = |instance: &str, shape: &Value| json!({ "instance": ids[instance], "shape": shape });
    let in_assembly = json!({ "type": "assembly", "id": assembly });
    let points = json!([[10.0, 5.0, 5.0], [10.1235, 5.0, 5.0]]);
    let planes = |distance: f64| json!([{ "from": "plane", "to": "plane", "distance": distance }]);
    let expected = json!({
        "revision": bench.revision(),
        "distance": 0.1235,
        "points": points,
        "shares_space": false,
        "angle": 0.0,
        "between": planes(0.1235),
        "boxes": [],
    });
    let sides = json!({ "model": in_assembly, "a": of("left", &east), "b": of("right", &west) });
    assert_eq!(bench.call("measure", sides).unwrap(), expected);

    let shapes = [&east, &west].map(|shape| json!({ "shape": shape }));
    let in_part = json!({ "model": part_ref(&cube), "a": shapes[0], "b": shapes[1] });
    let across = bench.call("measure", in_part).unwrap();
    assert_eq!((&across["distance"], &across["between"]), (&json!(10.0), &planes(10.0)));

    let checked = bench.call("check_interference", json!({ "assembly": assembly, "gap": 0.2 })).unwrap();
    let close = json!({ "a": ids["left"], "b": ids["right"], "distance": 0.1235, "points": points });
    assert_eq!(checked["too_close"], json!({ "total": 1, "first": [close] }));
    let unasked = bench.call("check_interference", json!({ "assembly": assembly })).unwrap();
    assert_eq!((unasked.get("too_close"), &unasked["overlaps"]), (None, &json!([])));

    let gone = json!({ "kind": "face", "name": "gone", "neighbors": [] });
    let lost = json!({ "model": in_assembly, "a": of("left", &east), "b": of("right", &gone) });
    let refused = bench.call("measure", lost).unwrap_err();
    assert_eq!((&*refused.code, &refused.details["field"]), ("REF_LOST", &json!("b")), "{refused}");
    assert!(refused.message.contains("get_topology"), "{refused}");
    for wrong in [json!(-0.1), json!(1000)] {
        let refused = bench.call("check_interference", json!({ "assembly": assembly, "gap": wrong })).unwrap_err();
        assert_eq!((&*refused.code, &refused.details["field"]), ("INVALID_ARGS", &json!("gap")), "{refused}");
    }
}

#[test]
fn t_tools_06_joints_place_their_child() {
    let bench = Bench::new();
    let plate = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let pin = bench.add_box("Pin", [4.0, 4.0, 30.0]);
    let assembly = bench.change("add_assembly", json!({ "name": "Case" }))["assembly"].clone();
    let top = bench.face(&plate.part, [0, 0, 1]);
    let edits = json!([
        { "type": "add_instance", "instance": { "id": "plate", "part": plate.part, "grounded": true } },
        { "type": "add_instance", "instance": { "id": "pin", "part": pin.part } },
        {
            "type": "add_joint",
            "joint": {
                "id": "seat",
                "parent": { "instance": "plate", "at": { "type": "shape", "shape": top } },
                "child": { "instance": "pin", "at": { "type": "origin" } },
                "motion": { "type": "slider", "distance": 5 },
            },
        },
    ]);
    let edited = bench.change("edit_assembly", json!({ "assembly": assembly, "edits": edits }));
    let shown = bench.call("get_model", json!({ "item": { "type": "assembly", "id": assembly } })).unwrap();
    let pin_at = &shown["placements"][edited["ids"]["pin"].as_str().unwrap()]["translation"];
    // The middle of the plate's top, and 5 mm along its normal.
    let expected = [20.0, 10.0, 15.0];
    let near = |axis: usize| (pin_at[axis].as_f64().unwrap() - expected[axis]).abs() < 1e-6;
    assert!((0..3).all(near), "{pin_at}");

    let deleted = bench.change("delete_item", json!({ "item": part_ref(&pin.part) }));
    let reason = &deleted["problems"][0];
    assert_eq!((&reason["assembly"], &reason["instance"]), (&assembly, &edited["ids"]["pin"]), "{deleted}");
}

#[test]
fn a_refusal_says_which_edit_it_is_about() {
    let bench = Bench::new();
    let cube = bench.add_box("Cube", [10.0, 10.0, 10.0]);
    let assembly = bench.change("add_assembly", json!({ "name": "Stack" }))["assembly"].clone();
    let add = |id: &str, w: f64| {
        let placement = json!({ "translation": [0, 0, 0], "rotation": [0, 0, 0, w] });
        json!({ "type": "add_instance", "instance": { "id": id, "part": cube.part, "placement": placement } })
    };
    let missing = json!({ "type": "delete_instance", "instance": "00000000-0000-4000-8000-000000000000" });
    let frame = json!({ "instance": "a", "at": { "type": "origin" } });
    let nameless = json!({ "parent": frame, "child": frame, "motion": { "type": "rigid" } });
    for (second, code, expected) in [
        (add("b", 2.0), "INVALID_ARGS", "invalid value for edits[1].instance.placement.rotation: "),
        (missing, "NOT_FOUND", "edits[1]: instance 00000000-0000-4000-8000-000000000000 does not exist"),
        (json!({ "type": "edit_joint", "joint": nameless }), "INVALID_ARGS", "joint.id: is missing"),
    ] {
        let edits = json!([add("a", 1.0), second]);
        let error = bench.refused("edit_assembly", json!({ "assembly": assembly, "edits": edits }));
        assert_eq!(error.code, code);
        assert!(error.message.starts_with(expected), "{} does not begin with {expected}", error.message);
    }
}

#[test]
fn t_tools_06_a_loop_of_joints_is_refused() {
    let bench = Bench::new();
    let cube = bench.add_box("Cube", [10.0, 10.0, 10.0]);
    let assembly = bench.change("add_assembly", json!({ "name": "Loop" }))["assembly"].clone();
    let instance = |id: &str| json!({ "type": "add_instance", "instance": { "id": id, "part": cube.part } });
    let frame = |id: &str| json!({ "instance": id, "at": { "type": "origin" } });
    let joint = |parent: &str, child: &str| {
        let joint = json!({ "parent": frame(parent), "child": frame(child), "motion": { "type": "rigid" } });
        json!({ "type": "add_joint", "joint": joint })
    };
    let edits = json!([instance("a"), instance("b"), joint("a", "b"), joint("b", "a")]);
    let error = bench.refused("edit_assembly", json!({ "assembly": assembly, "edits": edits }));
    assert_eq!(error.code, "JOINT_CYCLE");
}

#[test]
fn t_tools_112_an_exchange_names_the_joints_that_went_over_and_those_that_did_not() {
    let bench = Bench::new();
    let base = bench.add_box("Base", [30.0, 20.0, 10.0]);
    let lid = bench.add_box("Lid", [30.0, 20.0, 2.0]);
    let knob = bench.add_box("Knob", [5.0, 5.0, 5.0]);
    let thicker = bench.add_box("Thicker", [30.0, 20.0, 3.0]);
    let assembly = bench.change("add_assembly", json!({ "name": "Tin" }))["assembly"].clone();
    let put = |id: &str, part: &Value| json!({ "type": "add_instance", "instance": { "id": id, "part": part } });
    let on_top = |below: (&str, &Value), above: (&str, &Value)| {
        let frame = |(instance, part), direction| json!({ "instance": instance, "at": { "type": "shape", "shape": bench.face(part, direction) } });
        let (parent, child) = (frame(below, [0, 0, 1]), frame(above, [0, 0, -1]));
        json!({ "type": "add_joint", "joint": { "id": format!("under_{}", above.0), "parent": parent, "child": child, "flip": true, "motion": { "type": "rigid" } } })
    };
    let ids = bench.change(
        "edit_assembly",
        json!({ "assembly": assembly, "edits": [
            put("base", &base.part), put("lid", &lid.part), put("knob", &knob.part),
            on_top(("base", &base.part), ("lid", &lid.part)), on_top(("lid", &lid.part), ("knob", &knob.part)),
        ] }),
    )["ids"]
        .clone();

    let exchange = json!({ "type": "exchange_part", "instances": [ids["lid"]], "part": thicker.part });
    let done = bench.change("edit_assembly", json!({ "assembly": assembly, "edits": [exchange] }));
    assert_eq!(done["kept"], json!({ "total": 1, "first": [ids["under_lid"]] }));
    let lost = json!({ "joint": ids["under_knob"], "reason": "the new part has no such face there" });
    assert_eq!(done["lost"], json!({ "total": 1, "first": [lost] }));
    assert_eq!(done["changed"], json!([{ "type": "assembly", "id": assembly }]));
    assert_eq!(done["problems"][0]["joint"], ids["under_knob"], "{done}");
    let read = bench.call("get_model", json!({ "item": { "type": "assembly", "id": assembly } })).unwrap();
    assert_eq!((&read["instances"][1]["id"], &read["instances"][1]["part"]), (&ids["lid"], &thicker.part));

    let back = json!({ "type": "exchange_part", "instances": [ids["lid"]], "part": lid.part });
    let refused =
        bench.refused("edit_assembly", json!({ "assembly": assembly, "edits": [put("more", &lid.part), back] }));
    let expected = "edits[1] has to be the only edit in its call";
    assert_eq!((&*refused.code, &*refused.message), ("INVALID_ARGS", expected));
    let same = json!({ "type": "exchange_part", "instances": [ids["lid"]], "part": thicker.part });
    let refused = bench.refused("edit_assembly", json!({ "assembly": assembly, "edits": [same] }));
    assert_eq!(refused.code, "INVALID_ARGS", "{refused}");
}

#[test]
fn t_tools_112_an_instance_is_repeated_at_every_hole_like_its_own() {
    let bench = Bench::new();
    let TwoResistors { board, .. } = two_resistors(&bench);
    let hole = |center: [i32; 2], radius: f64| json!({ "type": "circle", "center": center, "radius": radius });
    let shapes = json!([
        { "type": "rectangle", "from": [0, 0], "to": [50, 30] },
        hole([4, 4], 1.6), hole([46, 4], 1.6), hole([4, 26], 1.6), hole([46, 26], 2.0),
    ]);
    bench.change("edit_board", json!({ "board": board, "edits": [{ "type": "set_outline", "shapes": shapes }] }));
    let screw = bench.add_box("Screw", [2.0, 2.0, 8.0]).part;
    let assembly = bench.change("add_assembly", json!({ "name": "Lamp" }))["assembly"].clone();
    let edit = |edits: Value| bench.change("edit_assembly", json!({ "assembly": assembly, "edits": edits }));
    let rim = |near: [f64; 3]| {
        let filters = json!({ "board": board, "kind": "edge", "near": near, "limit": 1 });
        bench.call("get_topology", filters).unwrap()["shapes"][0]["reference"].clone()
    };
    let mut ids = edit(json!([
        { "type": "add_instance", "instance": { "id": "board", "board": board, "grounded": true } },
        { "type": "add_instance", "instance": { "id": "screw", "part": screw } },
    ]))["ids"]
        .clone();
    let joint = json!({
        "id": "seat",
        "parent": { "instance": ids["board"], "at": { "type": "shape", "shape": rim([5.6, 4.0, 1.6]) } },
        "child": { "instance": ids["screw"], "at": { "type": "origin" } },
        "motion": { "type": "slider", "distance": 0 },
    });
    ids["seat"] = edit(json!([{ "type": "add_joint", "joint": joint }]))["ids"]["seat"].clone();

    let repeat = json!([{ "type": "repeat_instance", "instance": ids["screw"] }]);
    let done = edit(repeat.clone());
    assert_eq!((&done["made"]["total"], &done["taken"], &done["problems"]), (&json!(2), &json!([]), &json!([])));
    let shown = bench.call("get_model", json!({ "item": { "type": "assembly", "id": assembly } })).unwrap();
    let place = |id: &Value| shown["placements"][id.as_str().unwrap()]["translation"].clone();
    let mut places: Vec<_> = done["made"]["first"].as_array().unwrap().iter().map(place).collect();
    places.sort_by_key(Value::to_string);
    assert_eq!(places, [json!([4.0, 26.0, 1.6]), json!([46.0, 4.0, 1.6])], "the fourth hole is wider");
    let refused = bench.refused("edit_assembly", json!({ "assembly": assembly, "edits": repeat }));
    assert_eq!(refused.details["taken"].as_array().map(Vec::len), Some(2), "{refused}");

    let at_the_wide_one = json!({ "type": "repeat_instance", "instance": ids["screw"], "joint": ids["seat"], "places": [rim([48.0, 26.0, 1.6])] });
    assert_eq!(edit(json!([at_the_wide_one]))["made"]["total"], 1);
    let misspelt = json!([{ "type": "repeat_instance", "instance": ids["screw"], "place": [] }]);
    let refused = bench.refused("edit_assembly", json!({ "assembly": assembly, "edits": misspelt }));
    assert!(refused.message.contains("unknown field `place`"), "{refused}");
}
