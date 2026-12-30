use serde_json::json;

use crate::support::{Bench, part_ref};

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
        "boxes": [],
        "without_body": {},
    });
    assert_eq!(checked, expected);
    let bom = bench.call("get_bom", json!({ "assembly": assembly })).unwrap();
    assert_eq!(bom["revision"], revision);
    let mut rows = bom["rows"].as_array().unwrap().clone();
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
    let of = |instance: &str, shape: &serde_json::Value| json!({ "instance": ids[instance], "shape": shape });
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
