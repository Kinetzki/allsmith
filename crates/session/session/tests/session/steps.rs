//! Steps that are switched off or moved, and parts that are duplicated (D145, A722 to A724).

use allsmith_doc_model::{
    AssemblyId, Command, Feature, FeatureId, FeatureKind, FrameRef, Instance, InstanceId, Joint, JointFrame, JointId,
    JointMotion, Member, ModelRef, PartId, ShapeKind, ShapeRef, Transform,
};
use allsmith_kernel_proto::KernelError;
use allsmith_session::{
    Actor, ChangedItem, ErrorCode, ExportFormat, ExportRequest, ExportTarget, Exported, FeatureStatus, SessionError,
    SwitchedOff, testing::samples::BoxPart,
};
use serde_json::{Value, json};

use crate::common::{Rig, add, cap, height, resize};

/// A block with a rounded edge and a tower on top of it.
struct Bench {
    rig: Rig,
    block: BoxPart,
    round: FeatureId,
    on_top: FeatureId,
    tower: FeatureId,
}

fn bench() -> Bench {
    let rig = Rig::app();
    let block = rig.add_box("Block", [30.0, 20.0, 10.0]);
    let solid = block.extrude;
    let name = format!("{solid}/cap/end|{solid}/side/1");
    let edges = vec![ShapeRef { kind: ShapeKind::Edge, name, neighbors: vec![] }];
    let round = Feature::new(FeatureKind::Fillet { edges, radius: 1.0 });
    let id = round.id;
    rig.user(vec![add(block.part, round)]).unwrap();
    let (on_top, tower) = rig.stack(&block);
    Bench { rig, block, round: id, on_top, tower }
}

impl Bench {
    fn switch(&self, feature: FeatureId, off: bool) -> Command {
        Command::SwitchFeature { part: self.block.part, feature, off }
    }

    fn mv(&self, feature: FeatureId, before: Option<FeatureId>) -> Command {
        Command::MoveFeature { part: self.block.part, feature, before }
    }

    fn status(&self, feature: FeatureId) -> FeatureStatus {
        self.rig.session.snapshot().parts[&self.block.part].features[&feature].clone()
    }

    fn order(&self) -> Vec<FeatureId> {
        let snapshot = self.rig.session.snapshot();
        snapshot.project.part(self.block.part).unwrap().features.iter().map(|step| step.id).collect()
    }

    /// The document and what came of it.
    fn state(&self) -> [Value; 3] {
        let snapshot = json!(*self.rig.session.snapshot());
        ["project", "parts", "assemblies"].map(|name| snapshot[name].clone())
    }

    fn export(&self, model: ModelRef, path: &str) -> Result<Exported, SessionError> {
        self.rig.session.export(ExportRequest {
            actor: Actor::User,
            target: ExportTarget::Model(model),
            format: ExportFormat::Step,
            path: path.into(),
            overwrite: false,
            despite_problems: false,
        })
    }

    fn undo(&self) {
        self.rig.session.undo(Actor::User, None).unwrap();
    }
}

#[test]
fn t_session_112_a_step_goes_off_and_on_in_one_undo_step_each() {
    let bench = bench();
    let (before, revision) = (bench.state(), bench.rig.revision());
    let outcome = bench.rig.user(vec![bench.switch(bench.on_top, true)]).unwrap();
    assert_eq!((outcome.revision, &*outcome.changed), (revision + 1, &[ChangedItem::Part(bench.block.part)][..]));
    assert!(outcome.failures.is_empty() && outcome.skipped.is_empty());
    let because_of = bench.on_top;
    assert_eq!(
        [bench.on_top, bench.tower].map(|step| bench.status(step)),
        [(); 2].map(|()| FeatureStatus::Off { because_of })
    );
    assert_eq!(height(&bench.rig.session, bench.block.part), 10.0);
    assert_eq!(bench.rig.session.snapshot().undo.as_ref().unwrap().label, "Switch feature off");

    let off = bench.state();
    bench.undo();
    assert_eq!(bench.state(), before);
    bench.rig.session.redo(Actor::User, None).unwrap();
    assert_eq!(bench.state(), off);
    bench.rig.user(vec![bench.switch(bench.on_top, false)]).unwrap();
    assert_eq!(bench.state(), before);
    assert_eq!(bench.rig.session.snapshot().undo.as_ref().unwrap().label, "Switch feature on");
}

#[test]
fn t_session_112_what_is_off_can_be_edited_and_is_flagged_if_it_cannot_come_back() {
    let bench = bench();
    bench.rig.kernel.fail(bench.tower, KernelError::Rejected { reason: "too thin".into() });
    bench.rig.user(vec![bench.switch(bench.tower, true)]).unwrap();
    let kind = FeatureKind::Extrude {
        sketch: bench.on_top,
        distance: 9.0,
        direction: Default::default(),
        until: None,
        other_side: None,
        operation: Default::default(),
    };
    let edit = Command::EditFeature { part: bench.block.part, feature: bench.tower, kind, formulas: None };
    let edited = bench.rig.user(vec![edit.clone()]).unwrap();
    assert!(edited.failures.is_empty(), "nobody has tried to build it");

    let back = bench.rig.user(vec![bench.switch(bench.tower, false)]).unwrap();
    assert_eq!(back.failures.iter().map(|failure| failure.feature).collect::<Vec<_>>(), [bench.tower]);
    assert_eq!(bench.rig.user(vec![edit]).unwrap_err().code, ErrorCode::BuildFailed, "now it has to build");
}

#[test]
fn t_session_112_a_joint_on_a_face_that_is_off_is_flagged_and_works_again() {
    let bench = bench();
    let lid = bench.rig.add_box("Lid", [5.0, 5.0, 2.0]);
    let (assembly, joint) = (AssemblyId::new(), JointId::new());
    let [below, above] = [InstanceId::new(), InstanceId::new()];
    let place = |id, part, grounded| {
        let (name, member, placement) = (String::new(), Member::Part(part), Transform::IDENTITY);
        Command::AddInstance { assembly, instance: Instance { id, name, member, grounded, placement } }
    };
    let side = |instance, shape| JointFrame { instance, at: FrameRef::Shape { shape } };
    let on_tower = Joint {
        id: joint,
        name: String::new(),
        parent: side(below, cap(bench.tower, "end")),
        child: side(above, cap(lid.extrude, "start")),
        flip: true,
        motion: JointMotion::Rigid,
    };
    bench
        .rig
        .user(vec![
            Command::AddAssembly { id: assembly, name: "Box".into() },
            place(below, bench.block.part, true),
            place(above, lid.part, false),
            Command::AddJoint { assembly, joint: on_tower },
        ])
        .unwrap();
    let state = || bench.rig.session.snapshot().assemblies[&assembly].clone();
    let before = state();
    assert_eq!((before.placements[&above].translation[2], before.broken_joints.len()), (15.0, 0));

    bench.rig.user(vec![bench.switch(bench.tower, true)]).unwrap();
    let broken = state().broken_joints;
    assert_eq!(broken.keys().collect::<Vec<_>>(), [&joint]);
    assert!(!broken[&joint].is_empty());

    let exported = bench.export(ModelRef::Assembly(assembly), "box.step").unwrap();
    assert_eq!(exported.switched_off, [SwitchedOff { part: "Block".into(), feature: "Extrude 2".into() }]);
    assert_eq!(bench.export(ModelRef::Part(lid.part), "lid.step").unwrap().switched_off, []);

    bench.rig.user(vec![bench.switch(bench.tower, false)]).unwrap();
    assert_eq!(state(), before);
}

#[test]
fn t_session_112_an_export_says_which_steps_are_off() {
    let bench = bench();
    let part = ModelRef::Part(bench.block.part);
    assert_eq!(bench.export(part, "whole.step").unwrap().switched_off, []);
    bench.rig.user(vec![bench.switch(bench.on_top, true), bench.switch(bench.round, true)]).unwrap();
    let off = ["Fillet 1", "Sketch 2"].map(|feature| SwitchedOff { part: "Block".into(), feature: feature.into() });
    assert_eq!(bench.export(part, "without.step").unwrap().switched_off, off, "not what is off because of them");
    bench.rig.user(vec![bench.switch(bench.block.extrude, true)]).unwrap();
    assert_eq!(bench.export(part, "nothing.step").unwrap_err().code, ErrorCode::InvalidArgs);
}

#[test]
fn t_session_112_a_step_moves_in_one_undo_step_and_not_across_what_it_needs() {
    let bench = bench();
    let before = bench.state();
    let steps = bench.order();
    assert_eq!(steps[2..], [bench.round, bench.on_top, bench.tower]);
    let outcome = bench.rig.user(vec![bench.mv(bench.round, None)]).unwrap();
    assert!(outcome.failures.is_empty());
    assert_eq!(bench.order()[2..], [bench.on_top, bench.tower, bench.round]);
    assert_eq!(bench.rig.session.snapshot().undo.as_ref().unwrap().label, "Move feature");
    bench.undo();
    assert_eq!(bench.state(), before);

    let print = bench.rig.fingerprint();
    let refused = bench.rig.user(vec![bench.mv(bench.tower, Some(bench.round))]).unwrap_err();
    assert_eq!((refused.code, refused.details), (ErrorCode::InvalidArgs, json!({ "field": "before" })));
    assert!(refused.message.ends_with("it has to stay behind Sketch 2, which it needs"), "{}", refused.message);
    assert_eq!(bench.rig.fingerprint(), print);
}

#[test]
fn t_session_112_a_step_that_was_built_has_to_be_built_at_its_new_place() {
    let bench = bench();
    let reason = "too thin";
    bench.rig.kernel.fail(bench.round, KernelError::Rejected { reason: reason.into() });
    let print = bench.rig.fingerprint();
    let refused = bench.rig.user(vec![bench.mv(bench.round, None)]).unwrap_err();
    assert_eq!((refused.code, &*refused.message), (ErrorCode::BuildFailed, reason));
    assert_eq!(bench.rig.fingerprint(), print);

    bench.rig.user(vec![bench.switch(bench.round, true)]).unwrap();
    bench.rig.user(vec![bench.mv(bench.round, None)]).unwrap();
    bench.rig.kernel.repair(bench.round);
    bench.rig.kernel.fail(bench.tower, KernelError::Rejected { reason: reason.into() });
    let on = [bench.switch(bench.round, false), bench.mv(bench.round, Some(bench.on_top))];
    let outcome = bench.rig.user(on.to_vec()).unwrap();
    assert_eq!(outcome.failures.iter().map(|failure| failure.feature).collect::<Vec<_>>(), [bench.tower]);
    assert!(matches!(bench.status(bench.round), FeatureStatus::Ok { .. }));
}

#[test]
fn t_session_112_a_copy_of_a_part_is_built_and_stands_on_its_own() {
    let bench = bench();
    bench.rig.user(vec![bench.switch(bench.round, true)]).unwrap();
    let before = bench.state();
    let copy = PartId::new();
    let duplicate = Command::DuplicatePart { part: bench.block.part, id: copy, name: String::new() };
    let outcome = bench.rig.user(vec![duplicate]).unwrap();
    assert_eq!(outcome.changed, [ChangedItem::Part(copy)]);
    assert_eq!(bench.rig.session.snapshot().undo.as_ref().unwrap().label, "Duplicate part");

    let snapshot = bench.rig.session.snapshot();
    let part = snapshot.project.part(copy).unwrap();
    assert_eq!(part.name, "Block copy");
    let sizes = |part| {
        let bodies = bench.rig.session.view().topology(part).unwrap().bodies.clone();
        bodies.iter().map(|body| (body.bounds_min, body.bounds_max)).collect::<Vec<_>>()
    };
    assert_eq!(sizes(copy), sizes(bench.block.part));
    let round = part.features[2].id;
    assert_eq!(snapshot.parts[&copy].features[&round], FeatureStatus::Off { because_of: round });

    let of_copy = BoxPart { part: copy, sketch: part.features[0].id, extrude: part.features[1].id, commands: vec![] };
    bench.rig.user(vec![resize(&of_copy, 25.0)]).unwrap();
    assert_eq!((height(&bench.rig.session, copy), height(&bench.rig.session, bench.block.part)), (30.0, 15.0));
    bench.undo();
    bench.undo();
    assert_eq!(bench.state(), before);
}
