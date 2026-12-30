use allsmith_doc_model::{
    AssemblyId, Command, FrameRef, Instance, InstanceId, Joint, JointFrame, JointId, JointMotion, Member, ModelRef,
    PartId, ShapeRef, Transform,
};
use allsmith_kernel_proto::{Datum, DatumDistance, KernelError, Measurement};
use allsmith_session::{
    Actor, ChangedItem, ErrorCode, Interference, LARGEST_GAP, MeasuredPair, MeasuredThing, testing::samples::BoxPart,
};
use serde_json::json;

use crate::common::{Rig, cap, code, resize};

struct Bench {
    rig: Rig,
    base: BoxPart,
    lid: BoxPart,
    assembly: AssemblyId,
    /// Two of the base, one of the lid. Only the first is grounded.
    instances: [InstanceId; 3],
}

fn moved(translation: [f64; 3]) -> Transform {
    Transform { translation, ..Transform::IDENTITY }
}

fn bench() -> Bench {
    let rig = Rig::app();
    let base = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let lid = rig.add_box("Lid", [30.0, 20.0, 2.0]);
    let assembly = AssemblyId::new();
    let instance = |part, grounded, x| {
        let id = InstanceId::new();
        let (name, member, placement) = (String::new(), Member::Part(part), moved([x, 0.0, 0.0]));
        let instance = Instance { id, name, member, grounded, placement };
        (id, Command::AddInstance { assembly, instance })
    };
    let (a, add_a) = instance(base.part, true, 0.0);
    let (b, add_b) = instance(base.part, false, 100.0);
    let (c, add_c) = instance(lid.part, false, 200.0);
    let add = Command::AddAssembly { id: assembly, name: "Box".into() };
    rig.user(vec![add, add_a, add_b, add_c]).unwrap();
    Bench { rig, base, lid, assembly, instances: [a, b, c] }
}

impl Bench {
    /// Puts the lid's underside on top of the instance at `parent`.
    fn cover(&self, parent: usize) -> (JointId, Command) {
        self.joint(self.instances[parent], self.instances[2])
    }

    fn joint(&self, parent: InstanceId, child: InstanceId) -> (JointId, Command) {
        let id = JointId::new();
        let side = |instance, shape| JointFrame { instance, at: FrameRef::Shape { shape } };
        let below = if child == self.instances[2] { self.lid.extrude } else { self.base.extrude };
        let joint = Joint {
            id,
            name: String::new(),
            parent: side(parent, cap(self.base.extrude, "end")),
            child: side(child, cap(below, "start")),
            flip: true,
            motion: JointMotion::Rigid,
        };
        (id, Command::AddJoint { assembly: self.assembly, joint })
    }

    fn place(&self, instance: usize) -> [f64; 3] {
        self.rig.session.snapshot().assemblies[&self.assembly].placements[&self.instances[instance]].translation
    }

    fn put(&self, instance: usize, at: [f64; 3]) {
        let (instance, placement) = (self.instances[instance], moved(at));
        let put = Command::PlaceInstance { assembly: self.assembly, instance, placement, grounded: false };
        self.rig.user(vec![put]).unwrap();
    }

    /// An instance, or a face of it.
    fn thing(&self, instance: usize, shape: Option<ShapeRef>) -> MeasuredThing {
        MeasuredThing { instance: Some(self.instances[instance]), component: None, shape }
    }
}

/// The distance of two flat faces that lie across from each other.
fn between_planes(distance: f64, points: [[f64; 3]; 2]) -> MeasuredPair {
    let between = vec![DatumDistance { from: Datum::Plane, to: Datum::Plane, distance }];
    let measurement = Measurement { distance, points: Some(points), shares_space: false, angle: Some(0.0), between };
    MeasuredPair { measurement, boxes: vec![] }
}

#[test]
fn t_seam_03_a_joint_moves_its_child_and_a_loop_is_refused() {
    let bench = bench();
    assert_eq!(bench.place(2), [200.0, 0.0, 0.0]);
    let (first, command) = bench.cover(0);
    let outcome = bench.rig.user(vec![command]).unwrap();
    assert_eq!(outcome.changed, [ChangedItem::Assembly(bench.assembly)]);
    assert_eq!(bench.place(2), [0.0, 0.0, 10.0]);

    let scene = bench.rig.session.view().assembly_scene(bench.assembly).unwrap();
    assert_eq!(scene.len(), 3);
    assert_eq!(scene[2].id, format!("{}/{}:0", bench.instances[2], bench.lid.extrude));
    assert_eq!(scene[2].transform[12..], [0.0, 0.0, 10.0, 1.0]);
    assert_eq!(scene[1].transform[12..], [100.0, 0.0, 0.0, 1.0]);

    let before = bench.rig.fingerprint();
    let (second, command) = bench.cover(0);
    let error = bench.rig.user(vec![command]).unwrap_err();
    assert_eq!((error.code, error.details), (ErrorCode::JointCycle, json!({ "joints": [first, second] })));
    assert_eq!(bench.rig.fingerprint(), before);
}

#[test]
fn t_seam_14_a_child_follows_its_face_and_a_lost_face_breaks_only_that_joint() {
    let bench = bench();
    let (stacked, stack) = bench.joint(bench.instances[0], bench.instances[1]);
    let (covered, cover) = bench.cover(1);
    bench.rig.user(vec![stack, cover]).unwrap();
    assert_eq!((bench.place(1), bench.place(2)), ([0.0, 0.0, 10.0], [0.0, 0.0, 20.0]));
    let outcome = bench.rig.user(vec![resize(&bench.base, 25.0)]).unwrap();
    let both = [ChangedItem::Part(bench.base.part), ChangedItem::Assembly(bench.assembly)];
    assert_eq!(outcome.changed, both);
    assert_eq!((bench.place(1), bench.place(2)), ([0.0, 0.0, 25.0], [0.0, 0.0, 50.0]));

    let delete = Command::DeleteFeature { part: bench.lid.part, feature: bench.lid.extrude };
    bench.rig.user(vec![delete]).unwrap();
    let snapshot = bench.rig.session.snapshot();
    let state = &snapshot.assemblies[&bench.assembly];
    assert_eq!(state.broken_joints.keys().collect::<Vec<_>>(), [&covered]);
    assert!(!state.broken_joints.contains_key(&stacked));
    assert_eq!((bench.place(1), bench.place(2)), ([0.0, 0.0, 25.0], [200.0, 0.0, 0.0]));
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.place(2), [0.0, 0.0, 50.0]);
}

#[test]
fn t_session_17_the_bill_of_materials_counts_each_part_once() {
    let bench = bench();
    let rows = |assembly| {
        let rows = bench.rig.session.view().bill_of_materials(assembly).unwrap();
        assert!((1..).zip(&rows).all(|(number, row)| row.number == number), "{rows:?}");
        rows.into_iter().map(|row| (row.name, row.quantity)).collect::<Vec<_>>()
    };
    assert_eq!(rows(bench.assembly), [("Base".to_owned(), 2), ("Lid".to_owned(), 1)]);
    let many = (0..197).map(|_| {
        let id = InstanceId::new();
        let placement = Transform::IDENTITY;
        let member = Member::Part(bench.lid.part);
        let instance = Instance { id, name: String::new(), member, grounded: false, placement };
        Command::AddInstance { assembly: bench.assembly, instance }
    });
    bench.rig.user(many.collect()).unwrap();
    assert_eq!(rows(bench.assembly), [("Base".to_owned(), 2), ("Lid".to_owned(), 198)]);

    let empty = AssemblyId::new();
    bench.rig.user(vec![Command::AddAssembly { id: empty, name: "Empty".into() }]).unwrap();
    assert_eq!(rows(empty), []);
    assert_eq!(code(bench.rig.session.view().bill_of_materials(AssemblyId::new())), ErrorCode::NotFound);
}

#[test]
fn t_session_18_deleting_a_part_flags_its_instances() {
    let bench = bench();
    let (covered, cover) = bench.cover(0);
    bench.rig.user(vec![cover]).unwrap();
    let outcome = bench.rig.user(vec![Command::DeletePart { part: bench.lid.part }]).unwrap();
    let expected = [ChangedItem::Part(bench.lid.part), ChangedItem::Assembly(bench.assembly)];
    assert_eq!(outcome.changed, expected);
    let snapshot = bench.rig.session.snapshot();
    let state = &snapshot.assemblies[&bench.assembly];
    assert_eq!(state.missing_parts, [bench.instances[2]]);
    assert_eq!(state.broken_joints.keys().collect::<Vec<_>>(), [&covered]);
    let session = &bench.rig.session;
    assert_eq!(session.view().assembly_scene(bench.assembly).unwrap().len(), 2);
    assert_eq!(session.view().bill_of_materials(bench.assembly).unwrap().len(), 1);
    assert_eq!(code(session.view().topology(PartId::new())), ErrorCode::NotFound);
}

#[test]
fn overlapping_instances_are_reported_and_touching_ones_are_not() {
    let bench = bench();
    let (_, cover) = bench.cover(0);
    bench.rig.user(vec![cover]).unwrap();
    let session = &bench.rig.session;
    let overlaps = || session.view().interference(bench.assembly, 0.0).unwrap().overlaps;
    assert_eq!(overlaps(), [], "the lid only touches the base");
    let [a, b, _] = bench.instances;
    // Shifted by 25 of 30 in X, the two bases share 5 x 20 x 10.
    let placement = moved([25.0, 0.0, 0.0]);
    let move_b = Command::PlaceInstance { assembly: bench.assembly, instance: b, placement, grounded: false };
    bench.rig.user(vec![move_b]).unwrap();
    let expected = Interference { a, a_component: None, b, b_component: None, volume: 1000.0 };
    assert_eq!(overlaps(), std::slice::from_ref(&expected));
    bench.rig.kernel.restart();
    assert_eq!(overlaps(), [expected], "a restarted worker gets the parts again");
    bench.rig.kernel.fail_next(KernelError::Timeout);
    assert_eq!(code(session.view().interference(bench.assembly, 0.0)), ErrorCode::KernelTimeout);
}

#[test]
fn t_session_117_two_things_are_measured_as_the_assembly_stands() {
    let bench = bench();
    bench.put(2, [0.0, 0.0, 10.25]);
    let before = bench.rig.fingerprint();
    let measure = |a: &MeasuredThing, b: &MeasuredThing| {
        bench.rig.session.view().measure(ModelRef::Assembly(bench.assembly), a, b)
    };
    let top = bench.thing(0, Some(cap(bench.base.extrude, "end")));
    let bottom = bench.thing(2, Some(cap(bench.lid.extrude, "start")));
    let expected = between_planes(0.25, [[15.0, 10.0, 10.0], [15.0, 10.0, 10.25]]);
    assert_eq!(measure(&top, &bottom), Ok(expected.clone()));
    let whole = |a, b| measure(&bench.thing(a, None), &bench.thing(b, None)).unwrap().measurement;
    let apart = whole(0, 2);
    assert_eq!((apart.distance, apart.shares_space, apart.angle, apart.between), (0.25, false, None, vec![]));
    assert_eq!(whole(0, 1).distance, 70.0);
    assert_eq!(bench.rig.fingerprint(), before);
    bench.rig.kernel.restart();
    assert_eq!(measure(&top, &bottom), Ok(expected), "a restarted worker gets the parts again");

    let (_, cover) = bench.cover(0);
    bench.rig.user(vec![cover]).unwrap();
    let touching = whole(0, 2);
    assert_eq!((touching.distance, touching.shares_space), (0.0, false), "the joint wins over the placement");
    bench.put(1, [25.0, 0.0, 0.0]);
    let colliding = whole(0, 1);
    assert_eq!((colliding.distance, colliding.points, colliding.shares_space), (0.0, None, true));
}

#[test]
fn t_session_117_faces_and_edges_of_a_part_are_measured() {
    let bench = bench();
    let shape = |end| MeasuredThing { instance: None, component: None, shape: Some(cap(bench.base.extrude, end)) };
    let (start, end) = (shape("start"), shape("end"));
    let measure =
        |a: &MeasuredThing, b: &MeasuredThing| bench.rig.session.view().measure(ModelRef::Part(bench.base.part), a, b);
    let expected = between_planes(10.0, [[15.0, 10.0, 0.0], [15.0, 10.0, 10.0]]);
    assert_eq!(measure(&start, &end), Ok(expected));
    let in_an_assembly = bench.thing(0, end.shape.clone());
    let whole = MeasuredThing { shape: None, ..end.clone() };
    for (name, b) in [("an instance", &in_an_assembly), ("no shape", &whole), ("twice the same", &start)] {
        let error = measure(&start, b).unwrap_err();
        assert_eq!((error.code, &error.details["field"]), (ErrorCode::InvalidArgs, &json!("b")), "{name}");
    }

    let empty = PartId::new();
    bench.rig.user(vec![Command::AddPart { id: empty, name: "Nothing".into() }]).unwrap();
    let view = bench.rig.session.view();
    assert_eq!(code(view.measure(ModelRef::Part(empty), &start, &end)), ErrorCode::InvalidArgs);
    assert_eq!(code(view.measure(ModelRef::Part(PartId::new()), &start, &end)), ErrorCode::NotFound);
}

#[test]
fn t_session_117_what_cannot_be_measured_is_named() {
    let bench = bench();
    let model = ModelRef::Assembly(bench.assembly);
    let refused = |a: &MeasuredThing, b: &MeasuredThing| {
        let error = bench.rig.session.view().measure(model, a, b).unwrap_err();
        (error.code, error.details["field"].clone())
    };
    let top = bench.thing(0, Some(cap(bench.base.extrude, "end")));
    let gone = bench.thing(2, Some(cap(bench.lid.extrude, "gone")));
    let (lost, wrong) = (ErrorCode::RefLost, ErrorCode::InvalidArgs);
    assert_eq!(refused(&gone, &top), (lost, json!("a")));
    assert_eq!(refused(&top, &gone), (lost, json!("b")));
    assert_eq!(refused(&top, &top), (wrong, json!("b")), "twice the same");
    let nowhere = MeasuredThing { instance: None, ..top.clone() };
    assert_eq!(refused(&nowhere, &top), (wrong, json!("a")), "without an instance");
    let on_a_board = MeasuredThing { component: Some("R1".into()), ..top.clone() };
    assert_eq!(refused(&top, &on_a_board), (wrong, json!("b")), "a face of a component");

    let stranger = MeasuredThing { instance: Some(InstanceId::new()), ..top.clone() };
    let component = MeasuredThing { shape: None, ..on_a_board };
    for unknown in [stranger, component] {
        assert_eq!(refused(&top, &unknown).0, ErrorCode::NotFound, "{unknown:?}");
    }
    let delete = Command::DeleteFeature { part: bench.lid.part, feature: bench.lid.extrude };
    bench.rig.user(vec![delete]).unwrap();
    assert_eq!(refused(&top, &bench.thing(2, None)), (wrong, json!("b")), "a part without a body");
}

#[test]
fn t_session_117_what_is_too_close_is_listed_closest_first() {
    let bench = bench();
    let [base, beside, lid] = bench.instances;
    bench.put(1, [30.5, 0.0, 0.0]);
    bench.put(2, [0.0, 0.0, 10.25]);
    let before = bench.rig.fingerprint();
    let compare = |gap| bench.rig.session.view().interference(bench.assembly, gap);
    let close = |gap| {
        let report = compare(gap).unwrap();
        let pairs = report.too_close.into_iter().map(|found| (found.a, found.b, found.distance)).collect::<Vec<_>>();
        (pairs, report.overlaps.len())
    };
    assert_eq!(close(0.0), (vec![], 0));
    assert_eq!(close(0.5), (vec![(base, lid, 0.25)], 0));
    assert_eq!(close(0.55), (vec![(base, lid, 0.25), (base, beside, 0.5)], 0));
    let found = &compare(0.5).unwrap().too_close[0];
    assert_eq!(found.points, [[15.0, 10.0, 10.0], [15.0, 10.0, 10.25]]);
    assert_eq!((&found.a_component, &found.b_component), (&None, &None));
    assert_eq!(bench.rig.fingerprint(), before);

    bench.put(2, [0.0, 0.0, 10.0]);
    assert_eq!(close(0.55), (vec![(base, beside, 0.5), (beside, lid, 0.5)], 0), "the lid touches the base");
    bench.put(1, [25.0, 0.0, 0.0]);
    assert_eq!(close(0.55), (vec![], 1), "the two bases collide");
    for gap in [-0.1, f64::NAN, LARGEST_GAP * 1.01] {
        let error = compare(gap).unwrap_err();
        assert_eq!((error.code, error.details), (ErrorCode::InvalidArgs, json!({ "field": "gap" })), "{gap}");
    }
}
