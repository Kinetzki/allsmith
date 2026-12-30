//! Patterns of several steps, and bodies that are moved or split.

use std::collections::BTreeSet;

use allsmith_doc_model::*;
use serde_json::{Value, json};

use crate::{
    common::*,
    validation::{add, invalid_field},
};

const HOLE: u128 = 10;
const ROW: u128 = 11;
const BOTH: KeptHalves = KeptHalves::Both;

/// Each kind of step that repeats others.
fn repeating(source: &[u128]) -> [FeatureKind; 3] {
    let source: Vec<_> = source.iter().copied().map(feature_id).collect();
    let plane = PlaneRef::Yz { offset: 0.0 };
    [
        FeatureKind::LinearPattern { source: source.clone(), axis: AxisRef::X, spacing: 5.0, count: 2, second: None },
        FeatureKind::CircularPattern { source: source.clone(), axis: AxisRef::Z, angle: 90.0, count: 2 },
        FeatureKind::Mirror { source, plane },
    ]
}

fn grid(source: u128, count: u32, second: SecondRow) -> FeatureKind {
    let (source, second) = (vec![feature_id(source)], Some(second));
    FeatureKind::LinearPattern { source, axis: AxisRef::X, spacing: 5.0, count, second }
}

fn moving(bodies: &[u128], motion: BodyMotion, copies: u32) -> FeatureKind {
    FeatureKind::MoveBodies { bodies: bodies.iter().copied().map(body).collect(), motion, copies }
}

fn aside() -> BodyMotion {
    BodyMotion::Move { x: 1.0, y: 0.0, z: 0.0 }
}

fn splitting(of: u128, plane: PlaneRef, keep: KeptHalves) -> FeatureKind {
    FeatureKind::SplitBody { body: body(of), plane, keep }
}

#[test]
fn t_doc_47_up_to_20_steps_are_repeated_together() {
    let mut project = full_project();
    let features = &mut project.parts[0].features;
    features.truncate(1);
    features.extend((30..51).map(|id| feature(id, "Block", extrude(1.0))));
    let first = |count: u128| (30..30 + count).collect::<Vec<_>>();
    for kind in repeating(&first(20)) {
        validate(&project, &add(kind)).unwrap();
    }
    for kind in repeating(&first(21)) {
        let refused = validate(&project, &add(kind)).unwrap_err();
        assert!(refused.to_string().contains("must name at most 20 steps"), "{refused}");
    }
}

#[test]
fn t_doc_47_shapes_and_holes_are_repeated_and_each_only_once() {
    for (source, field) in [
        (&[][..], "source"),
        (&[EXTRUDE, EXTRUDE], "source"),
        (&[FILLET], "source"),
        (&[EXTRUDE, FILLET, HOLE], "source[1]"),
        (&[HOLE, SKETCH], "source[1]"),
        (&[HOLE, ROW], "source[1]"),
    ] {
        for kind in repeating(source) {
            assert_eq!(invalid_field(add(kind)), format!("feature.kind.{field}"), "{source:?}");
        }
    }
    let [repeats_itself, ..] = repeating(&[HOLE, ROW]);
    let edit = Command::EditFeature { part: PART, feature: feature_id(ROW), kind: repeats_itself, formulas: None };
    assert_eq!(invalid_field(edit), "kind.source[1]");
    for kind in repeating(&[HOLE, 4, EXTRUDE]) {
        validate(&full_project(), &add(kind)).unwrap();
    }
}

#[test]
fn t_doc_47_both_directions_make_at_most_1000_places() {
    let of = |count, second, spacing, axis| add(grid(HOLE, count, SecondRow { axis, spacing, count: second }));
    for (count, second) in [(40, 25), (1, 1000), (1000, 1)] {
        validate(&full_project(), &of(count, second, 5.0, AxisRef::Y)).unwrap();
    }
    for (command, field) in [
        (of(40, 30, 5.0, AxisRef::Y), "count"),
        (of(40, 0, 5.0, AxisRef::Y), "count"),
        (of(1, 1001, 5.0, AxisRef::Y), "count"),
        (of(2, 2, 0.0, AxisRef::Y), "spacing"),
        (of(2, 2, 5.0, AxisRef::Edge { edge: face(EXTRUDE) }), "axis.edge"),
    ] {
        assert_eq!(invalid_field(command), format!("feature.kind.second.{field}"));
    }
}

#[test]
fn t_doc_47_a_motion_that_makes_no_sense_is_refused() {
    let moved = |motion, copies| add(moving(&[EXTRUDE], motion, copies));
    let shift = |x, y, z| BodyMotion::Move { x, y, z };
    let turn = |angle| BodyMotion::Turn { axis: AxisRef::Edge { edge: edge(EXTRUDE) }, angle };
    let mirror = || BodyMotion::Mirror { plane: PlaneRef::on(face(EXTRUDE)) };
    let scale = |factor| BodyMotion::Scale { factor };
    for (command, field) in [
        (moved(shift(f64::NAN, 0.0, 0.0), 0), "motion.x"),
        (moved(shift(0.0, 1e7, 0.0), 0), "motion.y"),
        (moved(shift(0.0, 0.0, f64::INFINITY), 0), "motion.z"),
        (moved(turn(360.1), 0), "motion.angle"),
        (moved(turn(f64::NAN), 0), "motion.angle"),
        (moved(BodyMotion::Turn { axis: AxisRef::Edge { edge: face(EXTRUDE) }, angle: 1.0 }, 0), "motion.axis.edge"),
        (moved(BodyMotion::Mirror { plane: PlaneRef::on(edge(EXTRUDE)) }, 0), "motion.plane.face"),
        (moved(scale(0.0), 0), "motion.factor"),
        (moved(scale(-1.0), 0), "motion.factor"),
        (moved(scale(f64::NAN), 0), "motion.factor"),
        (moved(scale(0.0009), 0), "motion.factor"),
        (moved(scale(1000.1), 0), "motion.factor"),
        (moved(shift(1.0, 0.0, 0.0), 101), "copies"),
        (moved(mirror(), 2), "copies"),
        (moved(scale(2.0), 2), "copies"),
    ] {
        assert_eq!(invalid_field(command), format!("feature.kind.{field}"));
    }
    for command in [
        moved(shift(0.0, -1e6, 0.0), 100),
        moved(turn(-360.0), 3),
        moved(mirror(), 1),
        moved(scale(0.001), 0),
        moved(scale(1000.0), 1),
    ] {
        validate(&full_project(), &command).unwrap();
    }
}

#[test]
fn t_doc_47_bodies_have_to_be_there() {
    let up = |offset| PlaneRef::Xy { offset };
    for (kind, field) in [
        (moving(&[], aside(), 0), "bodies"),
        (moving(&[EXTRUDE, EXTRUDE], aside(), 0), "bodies"),
        (moving(&[EXTRUDE, FILLET], aside(), 0), "bodies[1]"),
        (splitting(FILLET, up(1.0), BOTH), "body"),
        (splitting(EXTRUDE, PlaneRef::on(edge(EXTRUDE)), BOTH), "plane.face"),
        (splitting(EXTRUDE, up(f64::NAN), BOTH), "plane.offset"),
    ] {
        assert_eq!(invalid_field(add(kind)), format!("feature.kind.{field}"));
    }
}

/// Later steps can name the bodies of a step only if it makes some.
#[test]
fn t_doc_47_copies_and_the_half_behind_are_bodies_of_their_own() {
    let halves = |keep| splitting(EXTRUDE, PlaneRef::Xy { offset: 1.0 }, keep);
    let [a_cut_alone, ..] = repeating(&[HOLE]);
    let [with_a_body, ..] = repeating(&[HOLE, EXTRUDE]);
    for (kind, makes_bodies) in [
        (moving(&[EXTRUDE], aside(), 0), false),
        (moving(&[EXTRUDE], aside(), 2), true),
        (halves(BOTH), true),
        (halves(KeptHalves::Front), false),
        (halves(KeptHalves::Back), false),
        (a_cut_alone, false),
        (with_a_body, true),
    ] {
        let mut project = full_project();
        project.parts[0].features.push(feature(60, "Step", kind.clone()));
        let uses_them = validate(&project, &add(moving(&[60], aside(), 0)));
        assert_eq!(uses_them.is_ok(), makes_bodies, "{kind:?}");
    }
}

#[test]
fn t_doc_47_a_step_needs_all_that_it_names() {
    let along = |feature| AxisRef::Edge { edge: edge(feature) };
    let several = FeatureKind::LinearPattern {
        source: vec![feature_id(HOLE), feature_id(EXTRUDE)],
        axis: along(4),
        spacing: 5.0,
        count: 2,
        second: Some(SecondRow { axis: along(5), spacing: 5.0, count: 2 }),
    };
    for (kind, needed) in [
        (several, &[EXTRUDE, 4, 5, HOLE][..]),
        (moving(&[EXTRUDE, 4], aside(), 0), &[EXTRUDE, 4]),
        (moving(&[EXTRUDE], BodyMotion::Turn { axis: along(4), angle: 5.0 }, 0), &[EXTRUDE, 4]),
        (moving(&[EXTRUDE], BodyMotion::Mirror { plane: PlaneRef::on(face(4)) }, 0), &[EXTRUDE, 4]),
        (moving(&[4], BodyMotion::Scale { factor: 2.0 }, 0), &[4]),
        (splitting(4, PlaneRef::on(face(EXTRUDE)), BOTH), &[EXTRUDE, 4]),
    ] {
        let found: BTreeSet<_> = kind.references().into_iter().collect();
        assert_eq!(found, needed.iter().copied().map(feature_id).collect(), "{kind:?}");
    }
}

#[test]
fn t_doc_47_a_single_step_is_written_as_in_the_files_of_before() {
    let (hole, block) = (feature_id(HOLE), feature_id(EXTRUDE));
    let written = |source: Value| json!({ "type": "linear_pattern", "source": source, "axis": { "type": "x" }, "spacing": 5.0, "count": 2 });
    let [one, ..] = repeating(&[HOLE]);
    let [two, ..] = repeating(&[HOLE, EXTRUDE]);
    assert_eq!(serde_json::to_value(&one).unwrap(), written(json!(hole)));
    assert_eq!(serde_json::to_value(&two).unwrap(), written(json!([hole, block])));

    let read = |source| serde_json::from_value::<FeatureKind>(written(source)).map_err(|error| error.to_string());
    assert_eq!(read(json!(hole)), Ok(one.clone()));
    assert_eq!(read(json!([hole])), Ok(one));
    assert_eq!(read(json!([hole, block])), Ok(two));
    for wrong in [json!(null), json!(5), json!("Hole 1"), json!([hole, 5]), json!({ "id": hole })] {
        assert_eq!(read(wrong).unwrap_err(), "expected the id of a step or a list of them");
    }

    let body = json!({ "feature": block, "index": 0 });
    let motion = json!({ "type": "move", "x": 1.0, "y": 0.0, "z": 0.0 });
    let moved = json!({ "type": "move_bodies", "bodies": [body], "motion": motion });
    assert_eq!(serde_json::to_value(moving(&[EXTRUDE], aside(), 0)).unwrap(), moved);
    let short = json!({ "type": "move_bodies", "bodies": [body], "motion": { "type": "move", "x": 1 } });
    assert_eq!(serde_json::from_value::<FeatureKind>(short).unwrap(), moving(&[EXTRUDE], aside(), 0));
    let plane = json!({ "type": "xy", "offset": 1.0 });
    let halves = json!({ "type": "split_body", "body": body, "plane": plane });
    let split = splitting(EXTRUDE, PlaneRef::Xy { offset: 1.0 }, BOTH);
    assert_eq!(serde_json::from_value::<FeatureKind>(halves).unwrap(), split);
}

#[test]
fn t_doc_47_the_sizes_of_the_new_steps_follow_numbers() {
    let named = NamedNumber { name: "gap".into(), formula: "4".into(), note: String::new(), value: 4.0 };
    let project = Project { numbers: vec![named], ..full_project() };
    let turn = BodyMotion::Turn { axis: AxisRef::Z, angle: 1.0 };
    let mirror = BodyMotion::Mirror { plane: PlaneRef::Yz { offset: 0.0 } };
    for (kind, places) in [
        (
            grid(HOLE, 2, SecondRow { axis: AxisRef::Y, spacing: 1.0, count: 2 }),
            &["spacing", "count", "second.spacing", "second.count"][..],
        ),
        (moving(&[EXTRUDE], aside(), 1), &["motion.x", "motion.y", "motion.z", "copies"]),
        (moving(&[EXTRUDE], turn, 1), &["motion.angle", "copies"]),
        (moving(&[EXTRUDE], mirror, 0), &["motion.plane.offset"]),
        (moving(&[EXTRUDE], BodyMotion::Scale { factor: 1.0 }, 0), &["motion.factor"]),
        (splitting(EXTRUDE, PlaneRef::Xy { offset: 1.0 }, BOTH), &["plane.offset"]),
    ] {
        let formulas = places.iter().map(|place| ((*place).to_owned(), "gap".to_owned())).collect();
        let feature = Feature { formulas, ..Feature::new(kind.clone()) };
        let added = apply(&project, &Command::AddFeature { part: PART, feature, after: None }).unwrap();
        let step = serde_json::to_value(&added.parts[0].features.last().unwrap().kind).unwrap();
        for place in places {
            let at = format!("/{}", place.replace('.', "/"));
            assert_eq!(step.pointer(&at).and_then(Value::as_f64), Some(4.0), "{place} of {step}");
        }

        let elsewhere = [("motion.radius".to_owned(), "gap".to_owned())].into();
        let feature = Feature { formulas: elsewhere, ..Feature::new(kind) };
        let refused = validate(&project, &Command::AddFeature { part: PART, feature, after: None }).unwrap_err();
        assert!(places.iter().all(|place| refused.to_string().contains(place)), "{refused}");
    }
}
