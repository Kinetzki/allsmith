//! Another part in the place of one, and one part at all places that are like its own.

use allsmith_doc_model::{
    AssemblyId, BodyOperation, Command, FrameRef, Instance, InstanceId, Joint, JointFrame, JointId, JointMotion,
    Member, PartId, ShapeRef, Transform,
};
use allsmith_electronics_model::{BoardId, BoardOutline, Length, Point, Shape, testing::Sample};
use allsmith_kernel_proto::CurveKind;
use allsmith_session::{
    Actor, ChangedItem, ErrorCode, ExchangeRequest, Exchanged, LostJoint, RepeatRequest, Repeated, Repetition,
    SessionError,
    testing::samples::{BoxPart, electronics, extrude},
};
use serde_json::json;

use crate::common::{Rig, add, cap, code};

const QUARTER_TURN_Z: [f64; 4] = [0.0, 0.0, std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2];

fn moved(translation: [f64; 3]) -> Transform {
    Transform { translation, ..Transform::IDENTITY }
}

fn at_shape(instance: InstanceId, shape: ShapeRef) -> JointFrame {
    JointFrame { instance, at: FrameRef::Shape { shape } }
}

/// An empty assembly to fill.
struct Bench {
    rig: Rig,
    assembly: AssemblyId,
}

impl Bench {
    fn new() -> Self {
        let (rig, assembly) = (Rig::app(), AssemblyId::new());
        rig.user(vec![Command::AddAssembly { id: assembly, name: "Lamp".into() }]).unwrap();
        Self { rig, assembly }
    }

    fn put(&self, member: impl Into<Member>, grounded: bool, placement: Transform) -> InstanceId {
        let (id, assembly) = (InstanceId::new(), self.assembly);
        let instance = Instance { id, name: String::new(), member: member.into(), grounded, placement };
        self.rig.user(vec![Command::AddInstance { assembly, instance }]).unwrap();
        id
    }

    fn join(&self, parent: JointFrame, child: JointFrame, flip: bool, motion: JointMotion) -> JointId {
        let (id, assembly) = (JointId::new(), self.assembly);
        let joint = Joint { id, name: String::new(), parent, child, flip, motion };
        self.rig.user(vec![Command::AddJoint { assembly, joint }]).unwrap();
        id
    }

    fn places(&self) -> Vec<[f64; 3]> {
        let snapshot = self.rig.session.snapshot();
        let placements = &snapshot.assemblies[&self.assembly].placements;
        let instances = &snapshot.project.assembly(self.assembly).unwrap().instances;
        let round = |value: f64| (value * 1e6).round() / 1e6 + 0.0;
        instances.iter().map(|instance| placements[&instance.id].translation.map(round)).collect()
    }

    fn broken(&self) -> Vec<JointId> {
        self.rig.session.snapshot().assemblies[&self.assembly].broken_joints.keys().copied().collect()
    }

    fn names(&self) -> Vec<String> {
        let snapshot = self.rig.session.snapshot();
        let instances = &snapshot.project.assembly(self.assembly).unwrap().instances;
        instances.iter().map(|instance| instance.name.clone()).collect()
    }
}

/// A lid lies on a base and carries a knob, and a clip goes by the origin of the lid. All but the base were somewhere
/// else before they had their joints.
struct Covered {
    bench: Bench,
    lid: BoxPart,
    /// The base, the lid, the knob and the clip.
    instances: [InstanceId; 4],
    /// Below the lid, on top of it, and at its origin.
    joints: [JointId; 3],
}

const STANDS: [[f64; 3]; 4] = [[0.0; 3], [0.0, 0.0, 10.0], [12.5, 7.5, 12.0], [0.0, 0.0, 50.0]];

impl Covered {
    fn new() -> Self {
        let bench = Bench::new();
        let base = bench.rig.add_box("Base", [30.0, 20.0, 10.0]);
        let lid = bench.rig.add_box("Lid", [30.0, 20.0, 2.0]);
        let small = bench.rig.add_box("Knob", [5.0, 5.0, 5.0]);
        let on = bench.put(base.part, true, Transform::IDENTITY);
        let [cover, knob, clip] =
            [lid.part, small.part, small.part].map(|part| bench.put(part, false, moved([300.0; 3])));
        let face = |instance, part: &BoxPart, end| at_shape(instance, cap(part.extrude, end));
        let origin = |instance| JointFrame { instance, at: FrameRef::Origin };
        let joints = [
            bench.join(face(on, &base, "end"), face(cover, &lid, "start"), true, JointMotion::Rigid),
            bench.join(face(cover, &lid, "end"), face(knob, &small, "start"), true, JointMotion::Rigid),
            bench.join(origin(cover), origin(clip), false, JointMotion::Slider { distance: 40.0 }),
        ];
        assert_eq!(bench.places(), STANDS);
        Self { bench, lid, instances: [on, cover, knob, clip], joints }
    }

    fn exchange(&self, instances: &[InstanceId], part: PartId) -> Result<Exchanged, SessionError> {
        let (actor, assembly) = (Actor::User, self.bench.assembly);
        let request = ExchangeRequest { actor, base_revision: None, assembly, instances: instances.to_vec(), part };
        self.bench.rig.session.exchange_part(request)
    }

    fn lost(&self, joint: usize, reason: &str) -> LostJoint {
        LostJoint { joint: self.joints[joint], reason: reason.into() }
    }
}

#[test]
fn t_session_118_the_joints_go_over_to_a_part_of_the_same_size() {
    let covered = Covered::new();
    let Covered { bench, instances: [_, cover, ..], joints, .. } = &covered;
    let before = bench.rig.session.snapshot().project.clone();
    let twin = bench.rig.add_box("Twin", [30.0, 20.0, 2.0]);
    let Exchanged { outcome, kept, lost } = covered.exchange(&[*cover], twin.part).unwrap();
    assert_eq!(outcome.changed, [ChangedItem::Assembly(bench.assembly)]);
    assert_eq!((&kept[..], &lost[..]), (&joints[..], &[][..]));
    assert_eq!((bench.places(), bench.broken()), (STANDS.to_vec(), vec![]));

    let snapshot = bench.rig.session.snapshot();
    let assembly = snapshot.project.assembly(bench.assembly).unwrap();
    let exchanged = &assembly.instances[1];
    assert_eq!((exchanged.id, exchanged.member, &*exchanged.name), (*cover, Member::Part(twin.part), "Twin 1"));
    let name = |side: &JointFrame| match &side.at {
        FrameRef::Shape { shape } => shape.name.clone(),
        FrameRef::Origin => unreachable!(),
    };
    assert_eq!(name(&assembly.joints[0].child), cap(twin.extrude, "start").name);
    assert_eq!(name(&assembly.joints[1].parent), cap(twin.extrude, "end").name);
    assert_eq!(assembly.joints[2], before.assembly(bench.assembly).unwrap().joints[2]);
    assert_eq!(snapshot.undo.as_ref().unwrap().label, "Exchange part");

    bench.rig.session.undo(Actor::User, None).unwrap();
    let back = bench.rig.session.snapshot();
    assert_eq!(back.project.assembly(bench.assembly), before.assembly(bench.assembly), "one undo brings all back");
}

#[test]
fn t_session_118_a_joint_without_one_fitting_shape_is_named_and_nothing_falls_off() {
    let covered = Covered::new();
    let Covered { bench, instances: [_, cover, ..], joints, .. } = &covered;
    let thicker = bench.rig.add_box("Thicker", [30.0, 20.0, 2.02]);
    let Exchanged { kept, lost, .. } = covered.exchange(&[*cover], thicker.part).unwrap();
    assert_eq!(kept, [joints[0], joints[2]]);
    assert_eq!(lost, [covered.lost(1, "the new part has no such face there")]);
    assert_eq!((bench.places(), bench.broken()), (STANDS.to_vec(), vec![joints[1]]));
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!((bench.places(), bench.broken()), (STANDS.to_vec(), vec![]));

    // Two bodies on the same ground, so two faces lie where there was one.
    let twice = bench.rig.add_box("Twice", [30.0, 20.0, 2.0]);
    let second = extrude(twice.sketch, 1.0, BodyOperation::NewBody);
    bench.rig.user(vec![add(twice.part, second)]).unwrap();
    let Exchanged { kept, lost, .. } = covered.exchange(&[*cover], twice.part).unwrap();
    assert_eq!(kept, [joints[1], joints[2]]);
    assert_eq!(lost, [covered.lost(0, "the new part has 2 such faces there, and only one can be meant")]);
    assert_eq!((bench.places(), bench.broken()), (STANDS.to_vec(), vec![joints[0]]));
}

#[test]
fn t_session_118_several_are_exchanged_in_one_step() {
    let covered = Covered::new();
    let Covered { bench, lid, instances: [_, cover, knob, clip], joints } = &covered;
    let bigger = bench.rig.add_box("Bigger", [30.0, 20.0, 2.0]);
    let Exchanged { kept, lost, .. } = covered.exchange(&[*cover, *knob, *clip], bigger.part).unwrap();
    assert_eq!(kept, [joints[0], joints[2]]);
    assert_eq!(lost, [covered.lost(1, "the new part has no such face there")], "the knob was smaller");
    assert_eq!(bench.places(), STANDS);
    assert_eq!(bench.names(), ["Base 1", "Bigger 1", "Bigger 2", "Bigger 3"]);

    // A joint that was broken already is named as well.
    let again = covered.exchange(&[*knob], lid.part).unwrap();
    assert_eq!((again.kept, again.lost), (vec![], vec![covered.lost(1, "it was broken before")]));
    bench.rig.session.undo(Actor::User, None).unwrap();
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(
        (bench.names(), bench.broken()),
        (["Base 1", "Lid 1", "Knob 1", "Knob 2"].map(String::from).to_vec(), vec![])
    );
}

#[test]
fn t_session_118_a_joint_whose_other_side_is_gone_does_not_stop_the_exchange() {
    let covered = Covered::new();
    let Covered { bench, instances: [_, cover, ..], joints, .. } = &covered;
    let twin = bench.rig.add_box("Twin", [30.0, 20.0, 2.0]);
    let snapshot = bench.rig.session.snapshot();
    let base = &snapshot.project.parts[0];
    bench.rig.user(vec![Command::DeleteFeature { part: base.id, feature: base.features[1].id }]).unwrap();
    assert_eq!(bench.broken(), [joints[0]]);
    let Exchanged { kept, lost, .. } = covered.exchange(&[*cover], twin.part).unwrap();
    assert_eq!(kept, joints[1..]);
    assert_eq!(lost, [covered.lost(0, "it was broken before")]);
}

#[test]
fn t_session_118_what_cannot_be_exchanged_changes_nothing() {
    let covered = Covered::new();
    let Covered { bench, lid, instances: [_, cover, ..], .. } = &covered;
    let twin = bench.rig.add_box("Twin", [30.0, 20.0, 2.0]);
    let before = bench.rig.fingerprint();
    assert_eq!(code(covered.exchange(&[*cover], PartId::new())), ErrorCode::NotFound);
    assert_eq!(code(covered.exchange(&[*cover, InstanceId::new()], twin.part)), ErrorCode::NotFound);
    assert_eq!(code(covered.exchange(&[*cover], lid.part)), ErrorCode::InvalidArgs);
    assert_eq!(code(covered.exchange(&[], twin.part)), ErrorCode::InvalidArgs);
    let (assembly, instances) = (bench.assembly, vec![*cover]);
    let base_revision = Some(bench.rig.revision() - 1);
    let stale = ExchangeRequest { actor: Actor::Agent, base_revision, assembly, instances, part: twin.part };
    assert_eq!(code(bench.rig.session.exchange_part(stale)), ErrorCode::StaleRevision);
    assert_eq!(bench.rig.fingerprint(), before);
}

/// Two boards with four equal holes and a wider one. The second board stands upright on its own, turned. A screw is
/// held by the first hole of the first board, by the rim on top.
struct Drilled {
    bench: Bench,
    board: BoardId,
    boards: [InstanceId; 2],
    screw_part: PartId,
    screw: InstanceId,
    joint: JointId,
}

const HOLES: [[i64; 2]; 4] = [[4, 4], [46, 4], [46, 26], [4, 26]];

impl Drilled {
    fn new() -> Self {
        let bench = Bench::new();
        let sample = Sample::new().with("R", &["J1"]);
        let mut board = sample.board();
        let circle = |[x, y]: [i64; 2], radius| Shape::Circle {
            center: Point::um(x * 1000, y * 1000),
            radius: Length::from_um(radius),
        };
        let BoardOutline::Own { shapes } = &mut board.outline else { unreachable!() };
        shapes.extend(HOLES.map(|hole| circle(hole, 1600)));
        shapes.push(circle([25, 26], 1700));
        let id = board.id;
        bench.rig.user(electronics(&sample, board)).unwrap();
        let screw = bench.rig.add_box("Screw", [2.0, 2.0, 8.0]);
        let first = bench.put(id, true, Transform::IDENTITY);
        let second = bench.put(id, true, Transform { translation: [500.0, 0.0, 0.0], rotation: QUARTER_TURN_Z });
        let screw_part = screw.part;
        let screw = bench.put(screw_part, false, moved([300.0; 3]));
        let mut drilled = Self { bench, board: id, boards: [first, second], screw_part, screw, joint: JointId::new() };
        drilled.joint = drilled.hold(screw, first, drilled.rim(HOLES[0], 1.6), 0.0);
        drilled
    }

    /// The rim of a hole on this level of the board.
    fn rim(&self, [x, y]: [i64; 2], level: f64) -> ShapeRef {
        let topology = self.bench.rig.session.view().topology(self.board).unwrap();
        let middle = [x as f64, y as f64, level];
        let mut rims = topology.bodies[0].edges.iter().filter(|edge| {
            edge.curve == CurveKind::Circle && edge.origin.iter().zip(middle).all(|(a, b)| (a - b).abs() < 1e-6)
        });
        rims.next().expect("there is a hole").reference.clone()
    }

    fn hold(&self, screw: InstanceId, board: InstanceId, at: ShapeRef, distance: f64) -> JointId {
        let own = JointFrame { instance: screw, at: FrameRef::Origin };
        self.bench.join(at_shape(board, at), own, false, JointMotion::Slider { distance })
    }

    fn wish(&self) -> Repetition {
        Repetition { instance: self.screw, joint: None, places: None, on_every_copy: false }
    }

    fn repeat(&self, repetition: Repetition) -> Result<Repeated, SessionError> {
        let (actor, assembly) = (Actor::User, self.bench.assembly);
        self.bench.rig.session.repeat_instance(RepeatRequest { actor, base_revision: None, assembly, repetition })
    }

    /// Those that are not boards, sorted by place.
    fn screws(&self) -> Vec<[f64; 3]> {
        let mut screws = self.bench.places().split_off(2);
        screws.sort_by(|a, b| a.partial_cmp(b).unwrap());
        screws
    }
}

#[test]
fn t_session_119_a_screw_is_repeated_at_all_equal_holes() {
    let drilled = Drilled::new();
    let bench = &drilled.bench;
    let before = bench.rig.session.snapshot();
    let Repeated { outcome, made, taken } = drilled.repeat(drilled.wish()).unwrap();
    assert_eq!((outcome.changed, made.len(), taken), (vec![ChangedItem::Assembly(bench.assembly)], 3, vec![]));
    let everywhere = [[4.0, 4.0, 1.6], [4.0, 26.0, 1.6], [46.0, 4.0, 1.6], [46.0, 26.0, 1.6]];
    assert_eq!((drilled.screws(), bench.broken()), (everywhere.to_vec(), vec![]));
    assert_eq!(bench.names()[2..], ["Screw 1", "Screw 2", "Screw 3", "Screw 4"]);

    let snapshot = bench.rig.session.snapshot();
    let assembly = snapshot.project.assembly(bench.assembly).unwrap();
    let new = &assembly.instances[3..];
    assert_eq!(new.iter().map(|instance| instance.id).collect::<Vec<_>>(), made);
    assert!(new.iter().all(|instance| instance.member == Member::Part(drilled.screw_part) && !instance.grounded));
    let joints: Vec<_> = assembly.joints.iter().map(|joint| (joint.child.instance, &*joint.name)).collect();
    let expected = [(drilled.screw, "Slider 1"), (made[0], "Slider 2"), (made[1], "Slider 3"), (made[2], "Slider 4")];
    assert_eq!(joints, expected, "each has its own joint");
    assert_eq!(snapshot.undo.as_ref().unwrap().label, "Repeat instance");

    bench.rig.session.undo(Actor::User, None).unwrap();
    let back = bench.rig.session.snapshot();
    assert_eq!(back.project, before.project, "one undo takes all of them away");
}

#[test]
fn t_session_119_a_hole_that_has_one_already_is_named() {
    let drilled = Drilled::new();
    let [first, _] = drilled.boards;
    let held = drilled.bench.put(drilled.screw_part, false, moved([0.0; 3]));
    drilled.hold(held, first, drilled.rim(HOLES[2], 1.6), 7.0);
    let loose = drilled.bench.put(drilled.screw_part, false, moved([46.0, 4.0, 1.6]));
    let Repeated { made, mut taken, .. } = drilled.repeat(drilled.wish()).unwrap();
    let mut both = [held, loose];
    taken.sort();
    both.sort();
    assert_eq!((made.len(), &taken[..]), (1, &both[..]));
    assert!(drilled.screws().contains(&[4.0, 26.0, 1.6]));

    let before = drilled.bench.rig.fingerprint();
    let error = drilled.repeat(drilled.wish()).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidArgs);
    assert_eq!(error.message, "there is one at every such place already");
    assert_eq!(error.details["taken"].as_array().unwrap().len(), 3);
    assert_eq!(drilled.bench.rig.fingerprint(), before);
}

#[test]
fn t_session_119_other_copies_and_chosen_places_are_filled_on_request() {
    let drilled = Drilled::new();
    let on_all = Repetition { on_every_copy: true, ..drilled.wish() };
    assert_eq!(drilled.repeat(on_all).unwrap().made.len(), 7, "three on the first board and four on the second");
    let on_the_second = [[474.0, 4.0, 1.6], [474.0, 46.0, 1.6], [496.0, 4.0, 1.6], [496.0, 46.0, 1.6]];
    assert_eq!(drilled.screws()[4..], on_the_second);
    drilled.bench.rig.session.undo(Actor::User, None).unwrap();

    let chosen = vec![drilled.rim([25, 26], 1.6), drilled.rim(HOLES[1], 0.0)];
    let places = Some(chosen.clone());
    assert_eq!(drilled.repeat(Repetition { places, ..drilled.wish() }).unwrap().made.len(), 2);
    assert_eq!(drilled.screws(), [[4.0, 4.0, 1.6], [25.0, 26.0, 1.6], [46.0, 4.0, 0.0]]);
    let gone = ShapeRef { name: format!("{}/gone", drilled.board.0), ..chosen[0].clone() };
    let error = drilled.repeat(Repetition { places: Some(vec![gone]), ..drilled.wish() }).unwrap_err();
    assert_eq!(error.message, "the referenced shape no longer exists");
}

#[test]
fn t_session_119_the_joint_that_is_meant_has_to_be_clear() {
    let drilled = Drilled::new();
    let bench = &drilled.bench;
    let [first, second] = drilled.boards;
    let nut = bench.rig.add_box("Nut", [4.0, 4.0, 2.0]);
    let nut = bench.put(nut.part, false, moved([300.0; 3]));
    let without = drilled.repeat(Repetition { instance: nut, ..drilled.wish() }).unwrap_err();
    assert_eq!(without.message, "no joint holds it yet, so nothing tells where else it could be");

    // The joint by which the screw holds the nut does not count, because another one holds the screw.
    let origin = |instance| JointFrame { instance, at: FrameRef::Origin };
    let on_screw = bench.join(origin(drilled.screw), origin(nut), false, JointMotion::Rigid);
    let nowhere = drilled.repeat(Repetition { instance: nut, ..drilled.wish() }).unwrap_err();
    assert_eq!(
        nowhere.message,
        "no other place is like this one: round, with the same radius and direction, at the same level"
    );
    assert_eq!(drilled.repeat(drilled.wish()).unwrap().made.len(), 3);
    let on_all = Repetition { instance: nut, on_every_copy: true, ..drilled.wish() };
    assert_eq!(drilled.repeat(on_all).unwrap().made.len(), 3, "one on every other screw");

    let foreign = Repetition { joint: Some(on_screw), instance: second, ..drilled.wish() };
    assert_eq!(code(drilled.repeat(foreign)), ErrorCode::NotFound);
    let error = drilled.repeat(Repetition { instance: first, ..drilled.wish() }).unwrap_err();
    assert_eq!(error.message, "it has several joints; say which one is to be repeated");
    assert_eq!(error.details["joints"].as_array().unwrap().len(), 4);
    assert_eq!(error.details["joints"][0], json!(drilled.joint));
    let error = drilled.repeat(Repetition { instance: InstanceId::new(), ..drilled.wish() }).unwrap_err();
    assert_eq!(error.code, ErrorCode::NotFound);
}

#[test]
fn t_session_119_both_work_in_a_transaction() {
    let drilled = Drilled::new();
    let rig = &drilled.bench.rig;
    let pin = rig.add_box("Pin", [2.0, 2.0, 8.0]);
    let before = rig.session.snapshot().project.clone();
    let assembly = drilled.bench.assembly;
    let (made, _) = rig
        .session
        .transaction(Actor::User, None, "Pins", |transaction| {
            let Repeated { made, .. } = transaction.repeat_instance(assembly, &drilled.wish())?;
            let all: Vec<InstanceId> = [drilled.screw].into_iter().chain(made.clone()).collect();
            let Exchanged { kept, lost, .. } = transaction.exchange_part(assembly, &all, pin.part)?;
            assert_eq!((kept.len(), lost.len()), (4, 0));
            Ok(made)
        })
        .unwrap();
    assert_eq!(made.len(), 3);
    assert_eq!(drilled.bench.names()[2..], ["Pin 1", "Pin 2", "Pin 3", "Pin 4"]);
    rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(rig.session.snapshot().project, before);
}
