//! Text on bodies, and real threads.

use std::collections::BTreeSet;

use allsmith_doc_model::*;
use serde_json::{Value, json};

use crate::{
    common::*,
    validation::{add, invalid_field},
};

/// A step that says no more than it has to, with some fields in addition or instead.
fn step(mut usual: Value, other: Value) -> FeatureKind {
    usual.as_object_mut().unwrap().extend(other.as_object().unwrap().clone());
    serde_json::from_value(usual).unwrap()
}

fn text(other: Value) -> FeatureKind {
    let usual = json!({ "type": "text", "plane": { "type": "xy" }, "text": "M6", "height": 5.0, "depth": 0.5 });
    step(usual, other)
}

fn thread(other: Value) -> FeatureKind {
    step(json!({ "type": "thread", "face": face(EXTRUDE), "pitch": 1.0 }), other)
}

fn of_height(height: f64) -> FeatureKind {
    let FeatureKind::Text { plane, text, depth, x, y, align, angle, reverse, operation, .. } = text(json!({})) else {
        unreachable!()
    };
    FeatureKind::Text { plane, text, height, depth, x, y, align, angle, reverse, operation }
}

#[test]
fn t_doc_50_texts_and_threads_that_make_sense_are_kept() {
    for kind in [
        text(json!({})),
        text(json!({ "text": "x".repeat(100) })),
        text(json!({ "text": "Ü".repeat(100), "height": 1.0, "angle": -360.0 })),
        text(json!({ "height": 1000.0, "x": -1e6, "y": 1e6, "align": "right", "reverse": true })),
        text(json!({ "plane": { "type": "face", "face": face(EXTRUDE) }, "operation": { "type": "cut" } })),
        // The font is asked when the step is built.
        text(json!({ "text": "東京" })),
        thread(json!({})),
        thread(json!({ "pitch": 0.2, "play": 0.05 })),
        thread(json!({ "pitch": 10.0, "play": 2.5, "length": 1e6, "from_end": true, "left_handed": true })),
    ] {
        let project = apply(&full_project(), &add(kind.clone())).unwrap();
        assert_eq!(project.parts[0].features.last().unwrap().kind, kind);
    }
}

#[test]
fn t_doc_50_texts_that_make_no_sense_are_refused_with_the_field() {
    let edge = json!({ "type": "face", "face": edge(EXTRUDE) });
    for (other, field) in [
        (json!({ "text": "" }), "text"),
        (json!({ "text": "  \u{a0}" }), "text"),
        (json!({ "text": "x".repeat(101) }), "text"),
        (json!({ "text": "two\nlines" }), "text"),
        (json!({ "text": "a\ttab" }), "text"),
        (json!({ "height": 0.9 }), "height"),
        (json!({ "height": 1001.0 }), "height"),
        (json!({ "depth": 0.0 }), "depth"),
        (json!({ "depth": 1e7 }), "depth"),
        (json!({ "x": 1e7 }), "x"),
        (json!({ "y": -1e7 }), "y"),
        (json!({ "angle": 360.1 }), "angle"),
        (json!({ "plane": edge }), "plane.face"),
        (json!({ "operation": { "type": "join", "target": body(FILLET) } }), "operation.target"),
    ] {
        assert_eq!(invalid_field(add(text(other.clone()))), format!("feature.kind.{field}"), "{other}");
    }
    for height in [f64::NAN, f64::INFINITY, -5.0] {
        assert_eq!(invalid_field(add(of_height(height))), "feature.kind.height");
    }
}

#[test]
fn t_doc_50_threads_that_make_no_sense_are_refused_with_the_field() {
    for (other, field) in [
        (json!({ "pitch": 0.19 }), "pitch"),
        (json!({ "pitch": 10.1 }), "pitch"),
        (json!({ "pitch": -1.0 }), "pitch"),
        (json!({ "play": -0.01 }), "play"),
        (json!({ "play": 0.26 }), "play"),
        (json!({ "length": 0.0 }), "length"),
        (json!({ "face": edge(EXTRUDE) }), "face"),
    ] {
        assert_eq!(invalid_field(add(thread(other.clone()))), format!("feature.kind.{field}"), "{other}");
    }
}

#[test]
fn t_doc_50_text_is_repeated_like_a_hole_and_a_thread_is_not() {
    let mut project = full_project();
    let features = &mut project.parts[0].features;
    features.extend([feature(30, "Text", text(json!({}))), feature(31, "Thread", thread(json!({})))]);
    let mirrored = |source: &[u128]| {
        let source = source.iter().copied().map(feature_id).collect();
        add(FeatureKind::Mirror { source, plane: PlaneRef::Yz { offset: 0.0 } })
    };
    validate(&project, &mirrored(&[EXTRUDE, 30])).unwrap();
    let refused = validate(&project, &mirrored(&[30, 31])).unwrap_err().to_string();
    assert!(refused.contains("source[1]") && refused.contains("hole or text"), "{refused}");
}

/// Later steps can name the body of a step only if it makes one.
#[test]
fn t_doc_50_letters_are_a_body_unless_they_change_one() {
    let around = |operation: &str| text(json!({ "operation": { "type": operation } }));
    for (kind, makes_a_body) in [
        (text(json!({})), true),
        (around("new_body"), true),
        (around("join"), false),
        (around("cut"), false),
        (thread(json!({})), false),
    ] {
        let mut project = full_project();
        project.parts[0].features.push(feature(60, "Step", kind.clone()));
        let motion = BodyMotion::Scale { factor: 2.0 };
        let uses_it = add(FeatureKind::MoveBodies { bodies: vec![body(60)], motion, copies: 0 });
        assert_eq!(validate(&project, &uses_it).is_ok(), makes_a_body, "{kind:?}");
    }
}

#[test]
fn t_doc_50_both_need_what_they_stand_on() {
    let on_a_face = json!({ "type": "face", "face": face(4) });
    let cut_out_of = |target: Option<BodyId>| {
        let operation = json!({ "type": "cut", "target": target });
        text(json!({ "plane": on_a_face, "operation": operation }))
    };
    for (kind, needed) in [
        (text(json!({})), &[][..]),
        (text(json!({ "plane": on_a_face })), &[4]),
        (cut_out_of(Some(body(EXTRUDE))), &[EXTRUDE, 4]),
        (thread(json!({ "face": face(4) })), &[4]),
    ] {
        let found: BTreeSet<_> = kind.references().into_iter().collect();
        assert_eq!(found, needed.iter().copied().map(feature_id).collect(), "{kind:?}");
    }
    // Without a target it needs whatever makes the latest body.
    let features = [feature(EXTRUDE, "Block", extrude(5.0)), feature(30, "Text", cut_out_of(None))];
    assert!(needs(&features, 1).contains(&feature_id(EXTRUDE)));
}

#[test]
fn t_doc_50_the_sizes_of_both_follow_numbers() {
    let named = NamedNumber { name: "size".into(), formula: "2".into(), note: String::new(), value: 2.0 };
    let project = Project { numbers: vec![named], ..full_project() };
    for (kind, places) in [
        (text(json!({})), &["height", "depth", "x", "y", "angle", "plane.offset"][..]),
        (thread(json!({ "pitch": 8.0, "length": 9.0 })), &["pitch", "length"]),
        (thread(json!({ "pitch": 8.0 })), &["play"]),
    ] {
        let formulas = places.iter().map(|place| ((*place).to_owned(), "size".to_owned())).collect();
        let feature = Feature { formulas, ..Feature::new(kind) };
        let added = apply(&project, &Command::AddFeature { part: PART, feature, after: None }).unwrap();
        let step = serde_json::to_value(&added.parts[0].features.last().unwrap().kind).unwrap();
        for place in places {
            let at = format!("/{}", place.replace('.', "/"));
            assert_eq!(step.pointer(&at).and_then(Value::as_f64), Some(2.0), "{place} of {step}");
        }
    }
    // A thread as long as its face has no length that could follow one.
    let formulas = [("length".to_owned(), "size".to_owned())].into();
    let feature = Feature { formulas, ..Feature::new(thread(json!({}))) };
    let refused = validate(&project, &Command::AddFeature { part: PART, feature, after: None }).unwrap_err();
    assert!(refused.to_string().contains("only pitch, play"), "{refused}");
}
