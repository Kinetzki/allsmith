//! Assemblies that are pulled apart.

use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::FRAC_1_SQRT_2,
    sync::{
        Arc, Barrier,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Instant,
};

use allsmith_doc_model::{
    AssemblyId, BodyOperation, Command, DrawingId, DrawingView, FrameRef, Instance, InstanceId, Joint, JointFrame,
    JointId, JointMotion, Member, ModelRef, PartId, PlaneRef, Point3, ShapeKind, ShapeRef, Transform, ViewDirection,
    ViewId, ViewKind,
};
use allsmith_kernel_proto::SurfaceKind;
use allsmith_mesh_data::SceneBody;
use allsmith_session::{
    Actor, ErrorCode, ExportFormat, ExportRequest, ExportTarget, SessionError, Transaction,
    testing::samples::{BoxPart, electronics, extrude, sketch},
};
use allsmith_sheet_model::{RenderedSheet, ViewOutcome};

use crate::{
    board_bodies::sample,
    common::{Rig, add, cap, code, resize},
};

struct Bench {
    rig: Rig,
    assembly: AssemblyId,
}

impl Bench {
    fn new() -> Self {
        let (rig, assembly) = (Rig::app(), AssemblyId::new());
        rig.user(vec![Command::AddAssembly { id: assembly, name: "Box".into() }]).unwrap();
        Self { rig, assembly }
    }

    /// Both 100 by 60 mm, the base 10 mm high and the lid 5 mm.
    fn base_and_lid(&self) -> [BoxPart; 2] {
        [("Base", 10.0), ("Lid", 5.0)].map(|(name, height)| self.rig.add_box(name, [100.0, 60.0, height]))
    }

    /// The first one that is put in is the one that stays.
    fn put(&self, member: impl Into<Member>, placement: Transform) -> InstanceId {
        let id = InstanceId::new();
        let grounded = self.rig.session.snapshot().project.assembly(self.assembly).unwrap().instances.is_empty();
        let instance = Instance { id, name: String::new(), member: member.into(), grounded, placement };
        self.rig.user(vec![Command::AddInstance { assembly: self.assembly, instance }]).unwrap();
        id
    }

    /// Turns the child so that both sides look at each other.
    fn join(&self, parent: (InstanceId, ShapeRef), child: (InstanceId, ShapeRef)) -> JointId {
        let id = JointId::new();
        let side = |(instance, shape)| JointFrame { instance, at: FrameRef::Shape { shape } };
        let (name, motion) = (String::new(), JointMotion::Rigid);
        let joint = Joint { id, name, parent: side(parent), child: side(child), flip: true, motion };
        self.rig.user(vec![Command::AddJoint { assembly: self.assembly, joint }]).unwrap();
        id
    }

    fn joint(&self, id: JointId) -> Joint {
        let project = &self.rig.session.snapshot().project;
        project.assembly(self.assembly).unwrap().joints.iter().find(|joint| joint.id == id).unwrap().clone()
    }

    /// To within a micrometre.
    fn ways(&self) -> BTreeMap<InstanceId, Point3> {
        let ways = self.rig.session.view().ways_apart(self.assembly).unwrap();
        ways.iter().map(|(id, way)| (*id, way.map(|along| (along * 1e3).round() / 1e3))).collect()
    }

    fn scene(&self, exploded: f64) -> Result<Vec<SceneBody>, SessionError> {
        self.rig.session.view().exploded_scene(self.assembly, exploded)
    }
}

fn at(translation: Point3) -> Transform {
    Transform { translation, ..Transform::IDENTITY }
}

#[test]
fn t_session_49_every_instance_has_a_way_in_the_version_that_was_asked() {
    let bench = Bench::new();
    assert!(bench.ways().is_empty());
    let [base, lid] = bench.base_and_lid();
    let (base, lid) = (bench.put(base.part, at([0.0; 3])), bench.put(lid.part, at([0.0, 0.0, 10.0])));
    let expected = BTreeMap::from([(base, [0.0; 3]), (lid, [0.0, 0.0, 5.0])]);
    assert_eq!(bench.ways(), expected);

    let view = bench.rig.session.view();
    bench.rig.user(vec![Command::DeleteInstance { assembly: bench.assembly, instance: lid }]).unwrap();
    assert_eq!(*view.ways_apart(bench.assembly).unwrap(), expected);
    assert_eq!(bench.ways(), BTreeMap::from([(base, [0.0; 3])]));
    assert_eq!(code(bench.rig.session.view().ways_apart(AssemblyId::new())), ErrorCode::NotFound);
}

#[test]
fn t_session_50_the_direction_follows_the_joints_as_the_parts_lie() {
    let bench = Bench::new();
    let [base, lid] = bench.base_and_lid();
    let upright = Transform { rotation: [0.0, FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2], ..Transform::IDENTITY };
    let (stands, joined) = (bench.put(base.part, upright), bench.put(lid.part, Transform::IDENTITY));
    bench.join((stands, cap(base.extrude, "end")), (joined, cap(lid.extrude, "start")));
    assert_eq!(bench.ways(), BTreeMap::from([(stands, [0.0; 3]), (joined, [5.0, 0.0, 0.0])]));
}

#[test]
fn t_session_50_a_joint_at_a_hole_of_a_board_counts_for_the_direction() {
    let bench = Bench::new();
    let (sample, board) = sample(None, None);
    let id = board.id;
    bench.rig.user(electronics(&sample, board)).unwrap();
    let upright = Transform { rotation: [FRAC_1_SQRT_2, 0.0, 0.0, FRAC_1_SQRT_2], ..Transform::IDENTITY };
    let board = bench.put(id, upright);
    let behind = bench.rig.add_box("Cover", [40.0, 2.0, 30.0]);
    let behind = bench.put(behind.part, at([0.0; 3]));
    let nowhere = BTreeMap::from([(board, [0.0; 3]), (behind, [0.0; 3])]);
    assert_eq!(bench.ways(), nowhere, "it only stands beside the board");

    let topology = bench.rig.session.view().topology(id).unwrap();
    let hole = topology.bodies[0].faces.iter().find(|face| face.surface == SurfaceKind::Cylinder).unwrap();
    let pin = bench.rig.add_box("Pin", [1.0, 1.0, 10.0]);
    let joined = bench.put(pin.part, Transform::IDENTITY);
    bench.join((board, hole.reference.clone()), (joined, cap(pin.extrude, "start")));
    let ways = bench.ways();
    let [x, y, z] = ways[&joined];
    assert!(x == 0.0 && y != 0.0 && z == 0.0, "{ways:?}");
    let [x, y, z] = ways[&behind];
    assert!(x == 0.0 && y > 0.0 && z == 0.0, "{ways:?}");
}

#[test]
fn t_session_50_a_joint_with_a_lost_reference_still_links_its_parts() {
    // The first sign is the largest joined part, so its joint says where all go. The second one leaves along it alone.
    for (is_lost_on_child, size) in [(false, [40.0; 3]), (true, [40.0, 20.0, 20.0])] {
        let bench = Bench::new();
        let [base, lid] = bench.base_and_lid();
        let sign = bench.rig.add_box("Sign", size);
        let with_tower = if is_lost_on_child { &sign } else { &lid };
        let (_, tower) = bench.rig.stack(with_tower);
        let (below, above) = (bench.put(base.part, at([0.0; 3])), bench.put(lid.part, at([0.0; 3])));
        let far = bench.put(sign.part, at([300.0, 0.0, 10.0]));
        bench.join((below, cap(base.extrude, "end")), (above, cap(lid.extrude, "start")));
        let side = |feature| ShapeRef { kind: ShapeKind::Face, name: format!("{feature}/side/2"), neighbors: vec![] };
        let (of_parent, of_child) = if is_lost_on_child {
            (side(lid.extrude), cap(tower, "end"))
        } else {
            (side(tower), cap(sign.extrude, "start"))
        };
        let joint = bench.join((above, of_parent), (far, of_child));
        assert!(bench.ways()[&far][0] > 0.0, "lost on the child: {is_lost_on_child}");

        bench.rig.user(vec![Command::DeleteFeature { part: with_tower.part, feature: tower }]).unwrap();
        let broken = &bench.rig.session.snapshot().assemblies[&bench.assembly].broken_joints;
        assert_eq!(broken.keys().collect::<Vec<_>>(), [&joint]);
        let expected = BTreeMap::from([(below, [0.0; 3]), (above, [0.0, 0.0, 17.0]), (far, [0.0, 0.0, 17.0])]);
        assert_eq!(bench.ways(), expected, "lost on the child: {is_lost_on_child}");
    }
}

/// A floor of 200 x 60 x 4 mm and two walls, 30 mm high and 22 mm apart, each a body of its own.
fn channel(rig: &Rig) -> PartId {
    let part = rig.add_box("Channel", [200.0, 60.0, 4.0]).part;
    for offset in [0.0, 26.0] {
        let outline = sketch(PlaneRef::Yz { offset }, 60.0, 30.0);
        let wall = extrude(outline.id, 4.0, BodyOperation::NewBody);
        rig.user(vec![add(part, outline), add(part, wall)]).unwrap();
    }
    part
}

#[test]
fn t_session_51_all_bodies_of_a_part_count_and_equal_parts_leave_as_one() {
    let bench = Bench::new();
    let channel = bench.put(channel(&bench.rig), at([0.0; 3]));
    let block = bench.rig.add_box("Block", [10.0, 10.0, 8.0]);
    let between_walls = bench.put(block.part, at([10.0, 25.0, 4.0]));
    let others = [50.0, 100.0, 150.0].map(|x| bench.put(block.part, at([x, 25.0, 4.0])));
    let empty = PartId::new();
    bench.rig.user(vec![Command::AddPart { id: empty, name: "Empty".into() }]).unwrap();
    bench.put(empty, at([0.0; 3]));
    let blocks = [between_walls].into_iter().chain(others).map(|block| (block, [0.0, 0.0, 36.0]));
    assert_eq!(bench.ways(), blocks.chain([(channel, [0.0; 3])]).collect());
}

#[test]
fn t_session_52_ways_are_worked_out_anew_only_when_something_they_depend_on_has_changed() {
    let bench = Bench::new();
    let [base, lid] = bench.base_and_lid();
    let (below, above) = (bench.put(base.part, at([0.0; 3])), bench.put(lid.part, at([0.0, 0.0, 10.0])));
    let joint = bench.join((below, cap(base.extrude, "end")), (above, cap(lid.extrude, "start")));
    let assembly = bench.assembly;
    let ask = || bench.rig.session.view().ways_apart(assembly).unwrap();
    let first = ask();
    assert!(Arc::ptr_eq(&first, &ask()), "the same version");

    let (drawing, other) = (DrawingId::new(), AssemblyId::new());
    let of_no_concern = [
        Command::AddDrawing { id: drawing, name: "Sheet".into(), sheet: Default::default() },
        Command::RenameDrawing { drawing, name: "Case".into() },
        Command::RenamePart { part: lid.part, name: "Cover".into() },
        Command::AddAssembly { id: other, name: "Other".into() },
    ];
    for command in of_no_concern {
        bench.rig.user(vec![command.clone()]).unwrap();
        assert!(Arc::ptr_eq(&first, &ask()), "{command:?}");
    }
    assert!(bench.rig.session.view().ways_apart(other).unwrap().is_empty());
    assert!(Arc::ptr_eq(&first, &ask()), "each assembly has its own");

    let turned = |angle| Joint { motion: JointMotion::Revolute { angle }, ..bench.joint(joint) };
    let place =
        |grounded| Command::PlaceInstance { assembly, instance: above, placement: Transform::IDENTITY, grounded };
    let changes = [
        Command::EditJoint { assembly, joint: turned(90.0) },
        resize(&lid, 7.0),
        place(true),
        Command::DeleteJoint { assembly, joint },
        // It stays where it is, and is only not grounded any more.
        place(false),
        Command::DeleteInstance { assembly, instance: above },
    ];
    for command in changes {
        let before = ask();
        bench.rig.user(vec![command.clone()]).unwrap();
        assert!(!Arc::ptr_eq(&before, &ask()), "{command:?}");
    }
}

#[test]
fn t_session_52_two_that_ask_at_once_get_one_answer() {
    let bench = Bench::new();
    let [base, lid] = bench.base_and_lid();
    bench.put(base.part, at([0.0; 3]));
    bench.put(lid.part, at([0.0, 0.0, 10.0]));
    let start = Barrier::new(4);
    let ask = || {
        let view = bench.rig.session.view();
        start.wait();
        view.ways_apart(bench.assembly).unwrap()
    };
    let answers: Vec<_> = thread::scope(|scope| {
        let asked: Vec<_> = (0..4).map(|_| scope.spawn(ask)).collect();
        asked.into_iter().map(|asked| asked.join().unwrap()).collect()
    });
    assert!(answers.iter().all(|ways| Arc::ptr_eq(ways, &answers[0])));
}

#[test]
fn t_session_53_asking_for_ways_changes_nothing() {
    let bench = Bench::new();
    let [base, lid] = bench.base_and_lid();
    bench.put(base.part, at([0.0; 3]));
    bench.put(lid.part, at([0.0, 0.0, 10.0]));
    bench.rig.session.save().unwrap();
    let before = bench.rig.fingerprint();
    assert!(!bench.ways().is_empty());
    assert_eq!(bench.rig.fingerprint(), before);
    assert!(!bench.rig.session.has_unsaved_work());
}

#[test]
#[ignore = "slow"]
fn t_session_53_changes_go_on_while_ways_are_worked_out() {
    let bench = Bench::new();
    let (assembly, block) = (bench.assembly, bench.rig.add_box("Block", [10.0; 3]));
    let blocks: Vec<InstanceId> = (0..320).map(|_| InstanceId::new()).collect();
    let put = |(at, id): (usize, &InstanceId)| {
        let translation = [at % 4, at / 4 % 4, at / 16].map(|steps| steps as f64 * 10.0);
        let placement = Transform { translation, ..Transform::IDENTITY };
        let instance =
            Instance { id: *id, name: String::new(), member: block.part.into(), grounded: at == 0, placement };
        Command::AddInstance { assembly, instance }
    };
    bench.rig.user(blocks.iter().enumerate().map(put).collect()).unwrap();

    let (start, is_answered) = (Barrier::new(2), AtomicBool::new(false));
    let delete = |at: usize| vec![Command::DeleteInstance { assembly, instance: blocks[at] }];
    let ways = thread::scope(|scope| {
        let asked = scope.spawn(|| {
            let view = bench.rig.session.view();
            start.wait();
            let ways = view.ways_apart(assembly).unwrap();
            is_answered.store(true, Ordering::Release);
            ways
        });
        start.wait();
        bench.rig.user(delete(1)).unwrap();
        bench.rig.agent(bench.rig.base(), delete(2)).unwrap();
        bench.rig.session.undo(Actor::User, None).unwrap();
        assert!(!is_answered.load(Ordering::Acquire), "the changes had to wait for the answer");
        asked.join().unwrap()
    });
    assert_eq!(ways.keys().copied().collect::<BTreeSet<_>>(), blocks.iter().copied().collect());
    assert_eq!(bench.ways().len(), 319);
}

/// A board that stands on its edge between a floor and a roof, so its own axes are not those of the assembly.
fn framed_board() -> (Bench, [InstanceId; 3]) {
    let bench = Bench::new();
    let (sample, board) = sample(None, None);
    let id = board.id;
    bench.rig.user(electronics(&sample, board)).unwrap();
    let upright = Transform { rotation: [FRAC_1_SQRT_2, 0.0, 0.0, FRAC_1_SQRT_2], ..Transform::IDENTITY };
    let plate = bench.rig.add_box("Plate", [60.0, 40.0, 2.0]);
    let floor = bench.put(plate.part, at([0.0, -20.0, -2.0]));
    let board = bench.put(id, upright);
    let roof = bench.put(plate.part, at([0.0, -20.0, 30.0]));
    (bench, [floor, board, roof])
}

#[test]
fn t_session_54_every_body_has_gone_its_share_of_the_way_of_its_instance() {
    let (bench, [floor, board, roof]) = framed_board();
    let ways = BTreeMap::from([(floor, [0.0; 3]), (board, [0.0, 0.0, 3.0]), (roof, [0.0, 0.0, 6.0])]);
    assert_eq!(bench.ways(), ways);

    let together = bench.rig.session.view().assembly_scene(bench.assembly).unwrap();
    assert_eq!(together.len(), 6, "the floor, the plate, two resistors, the pins and the roof");
    assert_eq!(bench.scene(0.0).unwrap(), together);
    for share in [0.5, 1.0] {
        let scene = bench.scene(share).unwrap();
        assert_eq!(scene.len(), together.len());
        for (shown, before) in scene.iter().zip(&together) {
            let way = ways.iter().find(|(instance, _)| shown.id.starts_with(&format!("{instance}/"))).unwrap().1;
            let mut transform = before.transform;
            for (along, way) in transform[12..15].iter_mut().zip(way) {
                *along += (way * share) as f32;
            }
            let is_there = shown.transform.iter().zip(&transform).all(|(at, expected)| (at - expected).abs() < 1e-4);
            assert!(is_there, "{} at {share}: {:?} instead of {transform:?}", shown.id, shown.transform);
            assert_eq!(SceneBody { transform: before.transform, ..shown.clone() }, *before);
        }
    }
}

#[test]
fn t_session_54_bodies_and_ways_belong_to_the_version_that_was_asked() {
    let (bench, [_, board, roof]) = framed_board();
    let (view, apart) = (bench.rig.session.view(), bench.scene(1.0).unwrap());
    bench.rig.user(vec![Command::DeleteInstance { assembly: bench.assembly, instance: board }]).unwrap();
    assert_eq!(view.exploded_scene(bench.assembly, 1.0).unwrap(), apart);
    let now = bench.scene(1.0).unwrap();
    assert_eq!((now.len(), now[1].id.starts_with(&roof.to_string())), (2, true));
}

#[test]
fn t_session_54_no_ways_are_worked_out_for_an_assembly_put_together() {
    let (bench, [_, board, _]) = framed_board();
    let ways = || bench.rig.session.view().ways_apart(bench.assembly).unwrap();
    let last = ways();
    bench.rig.user(vec![Command::DeleteInstance { assembly: bench.assembly, instance: board }]).unwrap();
    assert_eq!(bench.scene(0.0).unwrap().len(), 2);
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert!(Arc::ptr_eq(&last, &ways()), "those without the board would have taken its place");
}

#[test]
fn t_session_54_what_cannot_be_shown_is_refused() {
    let (bench, _) = framed_board();
    for wrong in [-0.1, 1.1, f64::NAN] {
        let refused = bench.scene(wrong).unwrap_err();
        assert_eq!((refused.code, &refused.details["field"]), (ErrorCode::InvalidArgs, &"exploded".into()), "{wrong}");
    }
    for exploded in [0.0, 0.5] {
        let gone = bench.rig.session.view().exploded_scene(AssemblyId::new(), exploded);
        assert_eq!(code(gone), ErrorCode::NotFound);
    }

    let out_of_time = |ask: &dyn Fn(&Transaction<'_>) -> Result<usize, SessionError>| {
        let script = bench.rig.session.transaction(Actor::Agent, bench.rig.base(), "Script", |transaction| {
            transaction.stop_at(Instant::now());
            ask(transaction)
        });
        code(script)
    };
    let assembly = bench.assembly;
    let ways = out_of_time(&|script| script.view().ways_apart(assembly).map(|ways| ways.len()));
    let scene = out_of_time(&|script| script.view().exploded_scene(assembly, 1.0).map(|scene| scene.len()));
    assert_eq!([ways, scene], [ErrorCode::Cancelled; 2]);
}

/// A new drawing with a view of the assembly for each of these.
fn draw(bench: &Bench, exploded: &[f64]) -> DrawingId {
    let drawing = DrawingId::new();
    let view = |exploded: &f64| {
        let (model, direction) = (ModelRef::Assembly(bench.assembly), ViewDirection::Front);
        let kind = ViewKind::Base { model, direction, exploded: *exploded };
        let view = DrawingView { id: ViewId::new(), name: String::new(), position: [200.0, 150.0], kind };
        Command::AddView { drawing, view }
    };
    let sheet = Command::AddDrawing { id: drawing, name: "Sheet".into(), sheet: Default::default() };
    bench.rig.user([sheet].into_iter().chain(exploded.iter().map(view)).collect()).unwrap();
    drawing
}

/// How high each view of a sheet shows the instances, to within a micrometre.
fn heights(sheet: &RenderedSheet) -> Vec<BTreeMap<InstanceId, f64>> {
    let in_view = |outcome: &ViewOutcome| {
        let ViewOutcome::Drawn { placements, .. } = outcome else { panic!("{outcome:?}") };
        let height = |at: &Transform| (at.translation[2] * 1e3).round() / 1e3;
        placements.iter().map(|(instance, at)| (*instance, height(at))).collect()
    };
    sheet.views.iter().map(|view| in_view(&view.outcome)).collect()
}

#[test]
fn t_session_55_only_the_view_that_says_so_shows_the_parts_apart() {
    let (bench, [floor, board, roof]) = framed_board();
    let assembly = bench.assembly;
    let export = |format| {
        let (actor, target) = (Actor::User, ExportTarget::Model(ModelRef::Assembly(assembly)));
        let (path, overwrite, despite_problems) = ("lamp".into(), true, false);
        bench.rig.session.export(ExportRequest { actor, target, format, path, overwrite, despite_problems }).unwrap();
        bench.rig.repository.export("lamp").unwrap()
    };
    let others = || {
        let view = bench.rig.session.view();
        let (hits, bill) = (view.interference(assembly, 0.0).unwrap(), view.bill_of_materials(assembly).unwrap());
        let files = [ExportFormat::Step, ExportFormat::Stl].map(export);
        (format!("{hits:?} {bill:?}"), files, view.assembly_scene(assembly).unwrap())
    };
    let before = others();
    let at = |raised| BTreeMap::from([(floor, -2.0), (board, raised), (roof, 30.0 + 2.0 * raised)]);
    for share in [0.5, 1.0] {
        let drawing = draw(&bench, &[share, 0.0]);
        let sheet = bench.rig.session.view().render_drawing(drawing).unwrap();
        assert_eq!(heights(&sheet), [at(3.0 * share), at(0.0)], "at {share}");
        assert_eq!(others(), before, "at {share}");
    }

    let drawing = draw(&bench, &[1.0]);
    let view = bench.rig.session.view();
    bench.rig.user(vec![Command::DeleteInstance { assembly, instance: board }]).unwrap();
    assert_eq!(heights(&view.render_drawing(drawing).unwrap()), [at(3.0)], "an older version has its own ways");
}

#[test]
fn t_session_55_a_view_of_an_assembly_that_is_gone_says_so_and_a_script_out_of_time_ends() {
    let (bench, _) = framed_board();
    let [plain, drawing] = [0.0, 0.5].map(|exploded| draw(&bench, &[exploded]));
    for drawing in [plain, drawing] {
        let late = bench.rig.session.transaction(Actor::Agent, bench.rig.base(), "Script", |transaction| {
            transaction.stop_at(Instant::now());
            transaction.view().render_drawing(drawing)
        });
        assert_eq!(code(late), ErrorCode::Cancelled);
    }

    bench.rig.user(vec![Command::DeleteAssembly { assembly: bench.assembly }]).unwrap();
    let sheet = bench.rig.session.view().render_drawing(drawing).unwrap();
    let ViewOutcome::Failed { reason } = &sheet.views[0].outcome else { panic!("{sheet:?}") };
    assert_eq!(reason, "the assembly was deleted");
}
