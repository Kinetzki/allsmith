//! Steps that are switched off, and what needs them.

use std::collections::BTreeMap;

use allsmith_doc_model::{
    AxisRef, BodyId, BodyOperation, BooleanOperation, Feature, FeatureId, FeatureKind, Part, PlaneRef,
};
use allsmith_kernel_proto::KernelError;
use allsmith_rebuilder::{BuiltPart, FeatureStatus};

use crate::common::*;

const NAMES: [&str; 10] =
    ["outline", "block", "round", "on top", "tower", "tool outline", "tool", "joined", "pocket outline", "pocket"];

/// A block with a rounded edge and a tower on it. A second body is joined to it, and all of it gets a pocket.
fn ten_steps() -> Part {
    let [outline, block] = cube(0.0, [30.0, 20.0, 10.0]);
    let round = fillet(block.id, 2.0);
    let on_top = sketch(PlaneRef::on(top(block.id)), 5.0, 5.0);
    let tower = extrude(on_top.id, 5.0, BodyOperation::Join { target: Some(body(&block)) });
    let [tool_outline, tool] = cube(8.0, [4.0, 4.0, 4.0]);
    let (target, tools) = (body(&block), vec![body(&tool)]);
    let joined = feature(FeatureKind::Boolean { target, tools, operation: BooleanOperation::Union });
    let pocket_outline = sketch(PlaneRef::Xy { offset: 0.0 }, 3.0, 3.0);
    let pocket = extrude(pocket_outline.id, 1.0, BodyOperation::Cut { target: None });
    part([outline, block, round, on_top, tower, tool_outline, tool, joined, pocket_outline, pocket])
}

fn body(feature: &Feature) -> BodyId {
    BodyId { feature: feature.id, index: 0 }
}

fn at(name: &str) -> usize {
    NAMES.iter().position(|known| *known == name).unwrap()
}

fn switched(part: &Part, names: &[&str]) -> Part {
    let mut part = part.clone();
    names.iter().for_each(|name| part.features[at(name)].off = true);
    part
}

/// The steps that are off, each with the one it is off because of. All others have to be built.
fn off(part: &Part, built: &BuiltPart) -> BTreeMap<&'static str, &'static str> {
    let name = |id: FeatureId| NAMES[part.features.iter().position(|step| step.id == id).unwrap()];
    let off = part.features.iter().filter_map(|step| match &built.statuses[&step.id] {
        FeatureStatus::Off { because_of } => Some((name(step.id), name(*because_of))),
        FeatureStatus::Ok { .. } => None,
        other => panic!("{}: {other:?}", name(step.id)),
    });
    off.collect()
}

#[test]
fn t_rebuild_23_what_needs_a_step_is_off_with_it_and_says_so() {
    let original = ten_steps();
    for (switched_off, expected) in [
        (vec!["round"], vec!["round"]),
        (vec!["pocket outline"], vec!["pocket outline", "pocket"]),
        (vec!["on top"], vec!["on top", "tower"]),
        (vec!["tower"], vec!["tower"]),
        (vec!["joined"], vec!["joined", "pocket"]),
        (vec!["tool"], vec!["tool", "joined", "pocket"]),
        (vec!["block"], vec!["block", "round", "on top", "tower", "joined", "pocket"]),
        (vec!["outline"], vec!["outline", "block", "round", "on top", "tower", "joined", "pocket"]),
    ] {
        let rig = Rig::new();
        let before = rig.build(&original);
        assert!(off(&original, &before).is_empty());

        let part = switched(&original, &switched_off);
        let built = rig.edit_all(&part, &before, &[]).0.unwrap();
        let because_of = switched_off[0];
        assert_eq!(off(&part, &built), expected.iter().map(|name| (*name, because_of)).collect(), "{because_of}");
        assert!(built.failures.is_empty(), "{because_of}");
        assert_eq!(built.states.len(), NAMES.len() - expected.len(), "{because_of}");
        assert_eq!(rig.build(&part).statuses, built.statuses, "{because_of}: the same after loading");

        let again = rig.edit_all(&original, &built, &[]).0.unwrap();
        assert_eq!(again.statuses, before.statuses, "{because_of}");
        assert_eq!((again.final_state, &again.topology), (before.final_state, &before.topology), "{because_of}");
    }
}

#[test]
fn t_rebuild_23_a_step_that_is_switched_off_itself_says_so_and_all_can_be() {
    let original = ten_steps();
    let rig = Rig::new();
    let part = switched(&original, &["block", "tower"]);
    let built = rig.build(&part);
    let off_steps = off(&part, &built);
    assert_eq!((off_steps["on top"], off_steps["tower"]), ("block", "tower"));

    let none = switched(&original, &NAMES);
    let built = rig.edit_all(&none, &rig.build(&original), &[]).0.unwrap();
    assert_eq!(off(&none, &built), NAMES.iter().map(|name| (*name, *name)).collect());
    assert_eq!((built.final_state, built.topology.bodies.len(), built.bodies.len()), (None, 0, 0));
}

#[test]
fn t_rebuild_23_what_is_off_keeps_no_change_back() {
    let original = ten_steps();
    let rig = Rig::new();
    let broken = original.features[at("tower")].id;
    rig.kernel.fail(broken, KernelError::Rejected { reason: "too thin".into() });
    let part = switched(&original, &["on top", "round"]);
    let before = rig.build(&part);
    assert!(before.failures.is_empty(), "a broken step is no problem while it is off");

    let mut edited = part.clone();
    set_distance(&mut edited.features[at("tower")], 7.0);
    let (built, sent) = rig.edit(&edited, &before, broken);
    assert_eq!(off(&edited, &built.unwrap())["tower"], "on top");
    assert!(sent.is_empty());

    let refused = rig.edit(&switched(&original, &["round"]), &before, broken).0.unwrap_err();
    assert_eq!(refused.feature, broken);
}

#[test]
fn t_rebuild_23_a_step_that_is_off_hides_one_that_is_broken() {
    let [outline, block] = cube(0.0, [30.0, 20.0, 10.0]);
    let row = feature(FeatureKind::LinearPattern {
        source: vec![block.id],
        axis: AxisRef::X,
        spacing: 40.0,
        count: 2,
        second: None,
    });
    let ids = [&outline, &block, &row].map(|step| step.id);
    let rig = Rig::new();
    rig.kernel.fail(ids[1], KernelError::Rejected { reason: "too thin".into() });
    let mut part = part([outline, block, row]);
    assert_eq!(rig.build(&part).statuses[&ids[2]], FeatureStatus::Skipped { blocked_by: ids[1] });
    part.features[0].off = true;
    let built = rig.build(&part);
    assert!(ids.iter().all(|id| built.statuses[id] == FeatureStatus::Off { because_of: ids[0] }));
}

#[test]
fn t_rebuild_23_a_sketch_that_is_off_cannot_be_followed_and_says_why() {
    let original = ten_steps();
    let rig = Rig::new();
    let on_top = |part: &Part| rig.build(part).solved_sketch(&part.features[at("on top")]);
    assert!(on_top(&original).is_ok());
    assert_eq!(on_top(&switched(&original, &["on top"])).unwrap_err(), "it is switched off");
    assert_eq!(on_top(&switched(&original, &["block"])).unwrap_err(), "a step before it is switched off");
}
