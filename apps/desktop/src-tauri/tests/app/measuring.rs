//! What the window asks about two things, about parts that are too close to each other, and about weights.

use allsmith_doc_model::{AssemblyId, Command, Instance, InstanceId, Member, PartId, Transform};
use serde_json::{Value, json};

use crate::support::Rig;

fn cap(rig: &Rig, end: &str) -> Value {
    json!({ "shape": { "kind": "face", "name": format!("{}/cap/{end}", rig.sample.extrude), "neighbors": [] } })
}

#[test]
fn t_shell_61_the_window_measures_between_two_faces() {
    let rig = Rig::new();
    let before = rig.snapshot();
    let model = json!({ "type": "part", "id": rig.sample.part });
    let nobody = json!({ "type": "part", "id": PartId::new() });
    let (bottom, top, gone) = (cap(&rig, "start"), cap(&rig, "end"), cap(&rig, "gone"));
    let question = |model: &Value, a: &Value, b: &Value| json!({ "model": model, "a": a, "b": b });
    let expected = json!({
        "distance": 10.0,
        "points": [[15.0, 10.0, 0.0], [15.0, 10.0, 10.0]],
        "shares_space": false,
        "angle": 0.0,
        "between": [{ "from": "plane", "to": "plane", "distance": 10.0 }],
        "boxes": [],
    });
    assert_eq!(rig.window.call("query_measure", question(&model, &bottom, &top)), expected);

    for (name, arguments, code) in [
        ("a face that is gone", question(&model, &bottom, &gone), "REF_LOST"),
        ("the same face twice", question(&model, &top, &top), "INVALID_ARGS"),
        ("a part that is gone", question(&nobody, &bottom, &top), "NOT_FOUND"),
    ] {
        let error = rig.window.refusal("query_measure", arguments);
        assert_eq!(error["code"], code, "{name}: {error}");
    }
    rig.window.refusal("query_measure", json!({ "model": model, "a": bottom }));
    assert_eq!(rig.snapshot(), before);
}

#[test]
fn t_shell_61_the_window_asks_for_parts_that_are_too_close() {
    let rig = Rig::new();
    let assembly = AssemblyId::new();
    let at_height = |height: f64| Instance {
        id: InstanceId::new(),
        name: String::new(),
        member: Member::Part(rig.sample.part),
        placement: Transform { translation: [0.0, 0.0, height], ..Transform::IDENTITY },
        grounded: false,
    };
    let (lower, upper) = (at_height(0.0), at_height(10.25));
    let commands = [
        Command::AddAssembly { id: assembly, name: "Stack".to_owned() },
        Command::AddInstance { assembly, instance: lower.clone() },
        Command::AddInstance { assembly, instance: upper.clone() },
    ];
    rig.window.call("change_apply", json!({ "commands": commands, "label": null }));

    let question = |gap: f64| json!({ "assembly": assembly, "gap": gap });
    assert_eq!(rig.window.call("query_interference", question(0.0))["too_close"], json!([]));
    let close = &rig.window.call("query_interference", question(0.5))["too_close"][0];
    assert_eq!((&close["a"], &close["b"], &close["distance"]), (&json!(lower.id), &json!(upper.id), &json!(0.25)));
    let error = rig.window.refusal("query_interference", question(-1.0));
    assert_eq!((&error["code"], &error["details"]), (&json!("INVALID_ARGS"), &json!({ "field": "gap" })), "{error}");
    rig.window.refusal("query_interference", json!({ "assembly": assembly }));
}

#[test]
fn t_shell_61_the_window_asks_what_a_part_weighs() {
    let rig = Rig::new();
    let part = rig.sample.part;
    let question = json!({ "model": { "type": "part", "id": part } });
    let unknown = json!({ "grams": 0.0, "center": null, "without_material": [part], "boards": [] });
    assert_eq!(rig.window.call("query_weight", question.clone()), unknown);

    let material = json!({ "name": "Water", "density": 1000.0 });
    let look = json!({ "type": "set_part_look", "part": part, "color": "#1e90ff", "material": material });
    rig.window.call("change_apply", json!({ "commands": [look], "label": "Set material" }));
    let expected = json!({ "grams": 6.0, "center": [15.0, 10.0, 5.0], "without_material": [], "boards": [] });
    assert_eq!(rig.window.call("query_weight", question), expected);
    let nobody = json!({ "model": { "type": "part", "id": PartId::new() } });
    assert_eq!(rig.window.refusal("query_weight", nobody)["code"], "NOT_FOUND");
    rig.window.refusal("query_weight", json!({}));
}
