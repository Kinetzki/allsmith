//! Steps that are repeated together and bodies that are moved or split, as agents ask for them.

use serde_json::{Value, json};

use crate::support::{Bench, BoxIds, part_ref};

/// A box with a peg of 5 by 5 by 5 on its top.
struct Pegged {
    bench: Bench,
    made: BoxIds,
    peg: Value,
}

impl Pegged {
    fn new() -> Self {
        let bench = Bench::new();
        let made = bench.add_box("Plate", [100.0, 50.0, 10.0]);
        let shapes = json!([{ "type": "rectangle", "label": "peg", "min": [5, 5], "max": [10, 10] }]);
        let plane = json!({ "type": "xy", "offset": 10 });
        let drawn = bench.change("add_sketch", json!({ "part": made.part, "plane": plane, "shapes": shapes }));
        let mut pegged = Self { bench, made, peg: Value::Null };
        let kind = json!({ "type": "extrude", "sketch": drawn["sketch"], "distance": 5 });
        pegged.peg = pegged.add(kind)["feature"].clone();
        pegged
    }

    /// The answer to a new step.
    fn add(&self, kind: Value) -> Value {
        self.bench.change("add_feature", json!({ "part": self.made.part, "kind": kind }))
    }

    /// The first body of each of these steps.
    fn bodies(&self, features: [&Value; 2]) -> Value {
        features.map(|feature| json!({ "feature": feature, "index": 0 })).into()
    }

    /// Where these bodies begin and end, as an agent reads it.
    fn ends(&self, bodies: &Value) -> Vec<Value> {
        let topology = self.bench.call("get_topology", json!({ "part": self.made.part })).unwrap();
        let all = topology["bodies"].as_array().unwrap();
        let found = bodies.as_array().unwrap().iter().map(|id| all.iter().find(|body| body["body"] == *id).unwrap());
        found.map(|body| json!([body["bounds_min"], body["bounds_max"]])).collect()
    }

    /// The parameters of a step, as an agent reads them.
    fn kind(&self, feature: &Value) -> Value {
        let shown = self.bench.call("get_model", json!({ "item": part_ref(&self.made.part) })).unwrap();
        let steps = shown["features"].as_array().unwrap();
        steps.iter().find(|step| step["id"] == *feature).unwrap()["kind"].clone()
    }
}

#[test]
fn t_tools_103_steps_are_repeated_together_and_in_two_directions() {
    let pegged = Pegged::new();
    let source = json!([pegged.made.extrude, pegged.peg]);
    let second = json!({ "axis": { "type": "y" }, "spacing": 60, "count": 2 });
    let row =
        json!({ "type": "linear_pattern", "source": source, "axis": { "type": "x" }, "spacing": 110, "count": 2 });
    let mut grid = row.clone();
    grid["second"] = second.clone();
    let made = pegged.add(grid);
    assert_eq!(made["bodies"].as_array().unwrap().len(), 6);
    assert_eq!(pegged.ends(&made["bodies"])[5], json!([[115.0, 65.0, 10.0], [120.0, 70.0, 15.0]]));
    let shown = pegged.kind(&made["feature"]);
    assert_eq!((&shown["source"], &shown["second"]["count"]), (&source, &json!(2)));

    let edit = json!({ "part": pegged.made.part, "feature": made["feature"], "kind": row });
    assert_eq!(pegged.bench.change("edit_feature", edit)["bodies"].as_array().unwrap().len(), 2);
}

#[test]
fn t_tools_103_a_single_step_can_stand_in_a_list() {
    let pegged = Pegged::new();
    let mirror = |source: Value| json!({ "type": "mirror", "source": source, "plane": { "type": "yz" } });
    for source in [pegged.peg.clone(), json!([pegged.peg])] {
        let made = pegged.add(mirror(source));
        assert_eq!(pegged.kind(&made["feature"])["source"], pegged.peg);
        assert_eq!(pegged.ends(&made["bodies"]), [json!([[-10.0, 5.0, 10.0], [-5.0, 10.0, 15.0]])]);
    }
}

#[test]
fn t_tools_103_bodies_are_moved_and_copied() {
    let pegged = Pegged::new();
    let both = pegged.bodies([&pegged.made.extrude, &pegged.peg]);
    let lift = json!({ "type": "move_bodies", "bodies": both, "motion": { "type": "move", "z": 20 } });
    let moved = pegged.add(lift.clone());
    assert_eq!(moved["bodies"], json!([]), "a moved body is no new one");
    assert_eq!(pegged.ends(&both)[0], json!([[0.0, 0.0, 20.0], [100.0, 50.0, 30.0]]));

    let mut copied = lift;
    copied["copies"] = json!(2);
    let made = pegged.add(copied);
    assert_eq!(made["bodies"].as_array().unwrap().len(), 4);
    assert_eq!(pegged.ends(&made["bodies"])[1], json!([[0.0, 0.0, 60.0], [100.0, 50.0, 70.0]]));
}

#[test]
fn t_tools_103_a_body_is_split() {
    let pegged = Pegged::new();
    let plate = json!({ "feature": pegged.made.extrude, "index": 0 });
    let split = |keep: &str, offset: i32| json!({ "type": "split_body", "body": plate, "plane": { "type": "yz", "offset": offset }, "keep": keep });
    let made = pegged.add(split("both", 30));
    assert_eq!(made["bodies"], json!([{ "feature": made["feature"], "index": 0 }]));
    assert_eq!(pegged.ends(&made["bodies"]), [json!([[0.0, 0.0, 0.0], [30.0, 50.0, 10.0]])]);
    assert_eq!(pegged.ends(&json!([plate])), [json!([[30.0, 0.0, 0.0], [100.0, 50.0, 10.0]])]);

    let kept = pegged.add(split("back", 80));
    assert_eq!(kept["bodies"], json!([]));
    assert_eq!(pegged.ends(&json!([plate])), [json!([[30.0, 0.0, 0.0], [80.0, 50.0, 10.0]])]);

    let beside = json!({ "part": pegged.made.part, "kind": split("both", 90) });
    let refused = pegged.bench.refused("add_feature", beside);
    assert_eq!(refused.code, "BUILD_FAILED");
    assert!(refused.message.contains("does not go through"), "{refused}");
}

#[test]
fn t_tools_103_what_cannot_be_repeated_or_moved_is_refused_with_its_place() {
    let pegged = Pegged::new();
    let sketch = &pegged.made.sketch;
    let pattern = |source: Value| json!({ "type": "circular_pattern", "source": source, "axis": { "type": "z" }, "angle": 360, "count": 3 });
    let scale = |factor: f64, copies: u32| json!({ "type": "move_bodies", "bodies": pegged.bodies([&pegged.made.extrude, &pegged.peg]), "motion": { "type": "scale", "factor": factor }, "copies": copies });
    for (kind, expected) in [
        (pattern(json!([pegged.peg, sketch])), "kind.source[1]"),
        (pattern(json!([pegged.peg, pegged.peg])), "kind.source"),
        (pattern(json!([])), "kind.source: must name at least one step"),
        (pattern(json!(7)), "expected the id of a step or a list of them"),
        (scale(0.0, 0), "kind.motion.factor: must be a number from 0.001 to 1000"),
        (scale(2.0, 3), "kind.copies: only a move or a turn can make more than one copy"),
    ] {
        let refused = pegged.bench.refused("add_feature", json!({ "part": pegged.made.part, "kind": kind }));
        assert_eq!(refused.code, "INVALID_ARGS");
        assert!(refused.message.contains(expected), "{} does not contain {expected}", refused.message);
    }
}
