//! Planes, ends of extrusions, uneven chamfers and diameters, as agents ask for them.

use serde_json::{Value, json};

use crate::support::{Bench, BoxIds, part_ref};

/// A box with an outline of 10 by 10 on its top.
struct Plate {
    bench: Bench,
    made: BoxIds,
    outline: Value,
}

impl Plate {
    fn new() -> Self {
        let bench = Bench::new();
        let made = bench.add_box("Plate", [40.0, 20.0, 10.0]);
        let shapes = json!([{ "type": "rectangle", "label": "pad", "min": [5, 5], "max": [15, 15] }]);
        let plane = json!({ "type": "xy", "offset": 10 });
        let drawn = bench.change("add_sketch", json!({ "part": made.part, "plane": plane, "shapes": shapes }));
        Self { outline: drawn["sketch"].clone(), bench, made }
    }

    fn face(&self, direction: [i32; 3]) -> Value {
        self.bench.face(&self.made.part, direction)
    }

    /// The upper edge at one of the four sides.
    fn edge(&self, side: u8) -> Value {
        let solid = self.made.extrude.as_str().unwrap();
        json!({ "kind": "edge", "name": format!("{solid}/cap/end|{solid}/side/{side}") })
    }

    fn add(&self, kind: Value) -> Value {
        self.bench.change("add_feature", json!({ "part": self.made.part, "kind": kind }))["feature"].clone()
    }

    fn edit(&self, feature: &Value, kind: Value) {
        self.bench.change("edit_feature", json!({ "part": self.made.part, "feature": feature, "kind": kind }));
    }

    /// The volumes of all bodies.
    fn volumes(&self) -> Vec<f64> {
        let topology = self.bench.call("get_topology", json!({ "part": self.made.part })).unwrap();
        topology["bodies"].as_array().unwrap().iter().map(|body| body["volume"].as_f64().unwrap().round()).collect()
    }

    /// The parameters of a step, as an agent reads them.
    fn kind(&self, feature: &Value) -> Value {
        let shown = self.bench.call("get_model", json!({ "item": part_ref(&self.made.part) })).unwrap();
        let steps = shown["features"].as_array().unwrap();
        steps.iter().find(|step| step["id"] == *feature).unwrap()["kind"].clone()
    }
}

#[test]
fn t_tools_102_a_sketch_lies_on_every_kind_of_plane() {
    let plate = Plate::new();
    let [top, left, right] = [[0, 0, 1], [-1, 0, 0], [1, 0, 0]].map(|direction| plate.face(direction));
    let turned = |from: Value, around: Value, angle: i32, offset: i32| json!({ "type": "turned", "from": from, "around": around, "angle": angle, "offset": offset });
    let edge = json!({ "type": "edge", "edge": plate.edge(3) });
    for (plane, origin, normal) in [
        (json!({ "type": "face", "face": top, "offset": 5 }), [20, 10, 15], [0, 0, 1]),
        (json!({ "type": "face", "face": top, "offset": -2 }), [20, 10, 8], [0, 0, 1]),
        (json!({ "type": "middle", "first": right, "second": left }), [20, 10, 5], [1, 0, 0]),
        (turned(json!({ "type": "xy" }), json!({ "type": "y" }), 90, 3), [3, 0, 0], [1, 0, 0]),
        (turned(json!({ "type": "face", "face": top }), edge, 90, 0), [20, 0, 20], [0, -1, 0]),
    ] {
        let drawn = plate.bench.change("add_sketch", json!({ "part": plate.made.part, "plane": plane }));
        let lies = |what: &str| -> [f64; 3] { serde_json::from_value(drawn["sketch_plane"][what].clone()).unwrap() };
        for (what, expected) in [("origin", origin), ("normal", normal)] {
            let is_there = lies(what).iter().zip(expected).all(|(is, wanted)| (is - f64::from(wanted)).abs() < 1e-9);
            assert!(is_there, "{plane}: {what} {:?} instead of {expected:?}", lies(what));
        }
    }
}

#[test]
fn t_tools_102_an_extrusion_ends_where_it_is_asked_to() {
    let plate = Plate::new();
    let extrude = |more: Value| {
        let mut kind = json!({ "type": "extrude", "sketch": plate.outline, "operation": { "type": "new_body" } });
        kind.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        kind
    };
    let bottom = plate.face([0, 0, -1]);
    let until = |offset: i32| json!({ "type": "face", "face": bottom, "offset": offset });
    let tower = plate.add(extrude(json!({ "distance": 3, "other_side": 2 })));
    assert_eq!(plate.volumes(), [8000.0, 500.0]);
    plate.edit(&tower, extrude(json!({ "direction": "reverse", "until": until(4) })));
    assert_eq!(plate.volumes(), [8000.0, 1400.0]);
    plate.edit(&tower, extrude(json!({ "direction": "reverse", "until": until(-4) })));
    assert_eq!(plate.volumes(), [8000.0, 600.0]);
    assert_eq!(plate.kind(&tower)["until"]["offset"], -4.0);

    let cut = json!({ "direction": "reverse", "until": { "type": "through_all" }, "operation": { "type": "cut" } });
    plate.edit(&tower, extrude(cut));
    assert_eq!(plate.volumes(), [7000.0]);
    assert_eq!(plate.kind(&tower)["until"], json!({ "type": "through_all" }));
}

#[test]
fn t_tools_102_a_chamfer_is_uneven_and_walls_grow_outward() {
    let plate = Plate::new();
    let top = plate.face([0, 0, 1]);
    let second = json!({ "distance": 3.0, "on": { "kind": "face", "name": top["name"], "neighbors": [] } });
    let kind = json!({ "type": "chamfer", "edges": [plate.edge(1)], "distance": 1, "second": second });
    let chamfer = plate.add(kind);
    assert_eq!(plate.kind(&chamfer)["second"], second);
    plate.edit(&chamfer, json!({ "type": "chamfer", "edges": [plate.edge(1)], "distance": 1 }));
    assert_eq!(plate.kind(&chamfer)["second"], Value::Null);

    plate.add(json!({ "type": "shell", "openings": [plate.face([0, 0, -1])], "thickness": 2, "outward": true }));
    assert_eq!(plate.volumes(), [44.0 * 24.0 * 14.0 - 8000.0]);
}

#[test]
fn t_tools_102_a_circle_gets_a_diameter() {
    let plate = Plate::new();
    let entities = json!([
        { "id": "middle", "geometry": { "type": "point", "at": [30, 10] } },
        { "id": "ring", "geometry": { "type": "circle", "center": "middle", "radius": 2 } },
    ]);
    let diameter =
        |value: i32| json!({ "id": "size", "rule": { "type": "diameter", "curve": "ring", "value": value } });
    let plane = json!({ "type": "xy", "offset": 10 });
    let sketch = json!({ "part": plate.made.part, "plane": plane, "entities": entities, "constraints": [diameter(6)] });
    let drawn = plate.bench.change("add_sketch", sketch);
    let radius = || {
        let shown = plate.bench.call("get_model", json!({ "item": part_ref(&plate.made.part) })).unwrap();
        shown["features"][3]["solved"]["radii"][drawn["ids"]["ring"].as_str().unwrap()].as_f64().unwrap()
    };
    assert!((radius() - 3.0).abs() < 1e-9);

    let sized = |edits: Value| json!({ "part": plate.made.part, "sketch": drawn["sketch"], "edits": edits });
    let size = &drawn["ids"]["size"];
    plate
        .bench
        .change("edit_sketch", sized(json!([{ "type": "set_constraint_value", "constraint": size, "value": 9 }])));
    assert!((radius() - 4.5).abs() < 1e-9);
    let ring = &drawn["ids"]["ring"];
    let rule = json!({ "type": "radius", "curve": ring, "value": 9 });
    let refused = plate
        .bench
        .refused("edit_sketch", sized(json!([{ "type": "add_constraint", "constraint": { "rule": rule } }])));
    assert_eq!(refused.code, "SKETCH_CONFLICT");
}

#[test]
fn t_tools_102_a_word_that_is_not_known_is_refused_with_those_that_are() {
    let plate = Plate::new();
    let (part, sketch) = (&plate.made.part, &plate.outline);
    let extrude =
        |until: Value| json!({ "part": part, "kind": { "type": "extrude", "sketch": sketch, "until": until } });
    let chamfer = |second: Value| json!({ "part": part, "kind": { "type": "chamfer", "edges": [plate.edge(1)], "distance": 1, "second": second } });
    let rule = json!({ "type": "diametre", "curve": plate.made.part, "value": 4 });
    for (tool, arguments, expected) in [
        (
            "add_sketch",
            json!({ "part": part, "plane": { "type": "tilted" } }),
            "unknown variant `tilted`, expected one of `xy`, `xz`, `yz`, `face`, `middle`, `turned`",
        ),
        ("add_feature", extrude(json!({ "type": "next" })), "unknown variant `next`, expected `through_all` or `face`"),
        (
            "add_feature",
            chamfer(json!({ "distance": 1, "face": 1 })),
            "unknown field `face`, expected `distance` or `on`",
        ),
        (
            "edit_sketch",
            json!({ "part": part, "sketch": sketch, "edits": [{ "type": "add_constraint", "constraint": { "rule": rule } }] }),
            "`radius`, `diameter`",
        ),
    ] {
        let error = plate.bench.refused(tool, arguments);
        assert_eq!(error.code, "INVALID_ARGS");
        assert!(error.message.contains(expected), "{} does not contain {expected}", error.message);
    }
}

#[test]
fn t_tools_102_what_holds_anyway_can_be_said_as_well() {
    let plate = Plate::new();
    let top = plate.face([0, 0, 1]);
    let plane = json!({ "type": "face", "face": top, "offset": 0 });
    plate.bench.change("add_sketch", json!({ "part": plate.made.part, "plane": plane }));
    let shown = [
        json!({ "type": "extrude", "sketch": plate.outline, "distance": 3, "until": null, "other_side": null }),
        json!({ "type": "chamfer", "edges": [plate.edge(1)], "distance": 1, "second": null }),
        json!({ "type": "shell", "openings": [top], "thickness": 2, "outward": false }),
    ]
    .map(|kind| plate.kind(&plate.add(kind)));
    for (kind, field) in shown.iter().zip(["until", "second", "outward"]) {
        assert_eq!(kind.get(field), None, "{kind}");
    }
}
