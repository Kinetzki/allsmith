//! T-TOOLS-107: text on bodies and real threads, as agents ask for them.

use serde_json::{Value, json};

use crate::support::{Bench, BoxIds, part_ref};

/// The parameters of a step, as an agent reads them.
fn kind(bench: &Bench, part: &Value, feature: &Value) -> Value {
    let shown = bench.call("get_model", json!({ "item": part_ref(part) })).unwrap();
    let steps = shown["features"].as_array().unwrap();
    steps.iter().find(|step| step["id"] == *feature).unwrap()["kind"].clone()
}

#[test]
fn t_tools_107_text_is_engraved_raised_and_stands_alone() {
    let bench = Bench::new();
    let BoxIds { part, .. } = bench.add_box("Plate", [40.0, 20.0, 10.0]);
    let plane = json!({ "type": "face", "face": bench.face(&part, [0, 0, 1]) });
    let text = |operation: &str| {
        json!({
            "type": "text", "plane": plane, "text": "V1", "height": 5, "depth": 0.5, "align": "center",
            "operation": { "type": operation },
        })
    };
    let add = |kind: Value| bench.change("add_feature", json!({ "part": part, "kind": kind }));

    let before = bench.volume(&part);
    let made = add(text("cut"));
    assert!(bench.volume(&part) < before);
    let shown = kind(&bench, &part, &made["feature"]);
    assert_eq!((&shown["text"], &shown["height"], &shown["align"]), (&json!("V1"), &json!(5.0), &json!("center")));
    assert_eq!((made["bodies"].clone(), made.get("remark")), (json!([]), None));

    let before = bench.volume(&part);
    add(text("join"));
    assert!(bench.volume(&part) > before);

    let made = add(json!({ "type": "text", "plane": { "type": "xz" }, "text": "V1", "height": 5, "depth": 1 }));
    assert_eq!(made["bodies"], json!([{ "feature": made["feature"], "index": 0 }]));
}

#[test]
fn t_tools_107_a_thread_is_cut_and_the_answer_says_that_it_takes_time() {
    let bench = Bench::new();
    let BoxIds { part, .. } = bench.add_box("Shaft", [6.0, 6.0, 20.0]);
    let thread = json!({ "type": "thread", "face": bench.face(&part, [1, 0, 0]), "pitch": 1, "play": 0.1 });
    let before = bench.volume(&part);
    let made = bench.change("add_feature", json!({ "part": part, "kind": thread }));
    assert!(bench.volume(&part) < before);
    assert!(made["remark"].as_str().unwrap().contains("takes time"), "{made}");
    let shown = kind(&bench, &part, &made["feature"]);
    assert_eq!((&shown["pitch"], &shown["play"], shown.get("length")), (&json!(1.0), &json!(0.1), None));
}

#[test]
fn t_tools_107_what_is_out_of_range_is_refused_with_its_place() {
    let bench = Bench::new();
    let BoxIds { part, .. } = bench.add_box("Shaft", [6.0, 6.0, 20.0]);
    let text = |text: &str, height: f64| {
        json!({
            "type": "text", "plane": { "type": "xy" }, "text": text, "height": height, "depth": 1,
        })
    };
    let face = bench.face(&part, [1, 0, 0]);
    let thread = |pitch: f64, play: f64| json!({ "type": "thread", "face": face, "pitch": pitch, "play": play });
    for (kind, expected) in [
        (text(" ", 5.0), "kind.text: must not be empty"),
        (text("A\nB", 5.0), "kind.text: must be a single line"),
        (text("A", 0.5), "kind.height: must be from 1 to 1000 mm"),
        (thread(12.0, 0.0), "kind.pitch: must be from 0.2 to 10 mm"),
        (thread(1.0, 0.3), "kind.play: must be from 0 to a quarter of the pitch"),
    ] {
        let refused = bench.refused("add_feature", json!({ "part": part, "kind": kind }));
        assert_eq!(refused.code, "INVALID_ARGS");
        assert!(refused.message.contains(expected), "{} does not contain {expected}", refused.message);
    }
}
