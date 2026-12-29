//! Joints at the holes and edges of a board. They keep to the same hole, and are marked when it is gone.

use std::sync::Arc;

use allsmith_board_surface::colors;
use allsmith_doc_model::{
    AssemblyId, Command, EntityId, FeatureKind, FrameRef, Instance, InstanceId, Joint, JointFrame, JointId,
    JointMotion, Member, ShapeRef, SketchEdit, SketchEntity, SketchGeometry, Transform,
};
use allsmith_electronics_model::{
    Angle, BoardEdit, BoardId, BoardOutline, ComponentId, Footprint, FootprintId, LooseFootprint, LooseId, PadKind,
    Placement, Point, Presence, Shape, Side, testing::Sample,
};
use allsmith_kernel_proto::{CurveKind, EdgeInfo, FaceInfo, SurfaceKind, Topology};
use allsmith_mesh_data::IndexRange;
use allsmith_session::{
    Actor,
    testing::samples::{BoxPart, electronics},
};

use crate::common::Rig;

/// The board has the pins J1 in the middle and a hole for a screw at the lower left. A case of the same size has its
/// outline as a sketch. Whatever is joined to the board stands aside until then.
struct Bench {
    rig: Rig,
    case: BoxPart,
    board: BoardId,
    pins: ComponentId,
    screw: LooseId,
    assembly: AssemblyId,
    board_instance: InstanceId,
    post: InstanceId,
}

const ASIDE: [f64; 3] = [200.0, 0.0, 0.0];

impl Bench {
    fn new() -> Self {
        let mut sample = Sample::new().with("R", &["J1"]);
        let mut hole = Footprint::clone(sample.footprint("Pins_1x02"));
        hole.id = FootprintId::new();
        hole.name = "MountingHole".into();
        hole.source = None;
        hole.pads.truncate(1);
        hole.pads[0].kind = PadKind::Hole;
        hole.pads[0].number = "".into();
        hole.pads[0].at = Point::ORIGIN;
        let mounting_hole = hole.id;
        let pins = Arc::make_mut(&mut sample.circuit.components[0]);
        pins.footprint = Some(sample.footprints.iter().find(|part| part.name == "Pins_1x02").unwrap().id);
        sample.footprints.push(Arc::new(hole));
        let pins = sample.id_of("J1");
        let mut board = sample.board();
        Arc::make_mut(&mut board.placements[0]).at = Point::um(25_000, 15_000);
        let screw = LooseFootprint {
            id: LooseId::new(),
            reference: "H1".into(),
            value: String::new(),
            footprint: mounting_hole,
            at: Point::um(4_000, 4_000),
            angle: Angle::ZERO,
            side: Side::Front,
            locked: false,
            fitted: true,
            presence: Presence { on_board: true, in_bill: false, in_placement: false },
            pads: Default::default(),
            reference_text: None,
            value_text: None,
        };
        let (id, screw_id) = (board.id, screw.id);
        board.loose.push(Arc::new(screw));

        let rig = Rig::app();
        let case = rig.add_box("Case", [50.0, 30.0, 10.0]);
        let post = rig.add_box("Post", [4.0, 4.0, 10.0]);
        rig.user(electronics(&sample, board)).unwrap();
        let assembly = AssemblyId::new();
        let instance = |member, grounded, translation| {
            let (id, placement) = (InstanceId::new(), Transform { translation, ..Transform::IDENTITY });
            let instance = Instance { id, name: String::new(), member, grounded, placement };
            (id, Command::AddInstance { assembly, instance })
        };
        let (board_instance, add_board) = instance(Member::Board(id), true, [0.0; 3]);
        let (post, add_post) = instance(Member::Part(post.part), false, ASIDE);
        rig.user(vec![Command::AddAssembly { id: assembly, name: "Lamp".into() }, add_board, add_post]).unwrap();
        Self { rig, case, board: id, pins, screw: screw_id, assembly, board_instance, post }
    }

    fn topology(&self) -> Arc<Topology> {
        self.rig.session.view().topology(self.board).unwrap()
    }

    /// The wall of the hole around this place.
    fn hole(&self, x: f64, y: f64) -> ShapeRef {
        let is_there = |face: &&FaceInfo| {
            face.surface == SurfaceKind::Cylinder && is_near(face.origin[0], x) && is_near(face.origin[1], y)
        };
        self.topology().bodies[0].faces.iter().find(is_there).expect("there is a hole").reference.clone()
    }

    /// The upper edge of the side whose middle is there.
    fn edge(&self, x: f64, y: f64) -> ShapeRef {
        let is_there = |edge: &&EdgeInfo| {
            edge.curve == CurveKind::Line
                && [x, y, 1.6].iter().zip(edge.origin).all(|(wanted, found)| is_near(*wanted, found))
        };
        self.topology().bodies[0].edges.iter().find(is_there).expect("there is an edge").reference.clone()
    }

    fn join(&self, shape: ShapeRef) -> JointId {
        let id = JointId::new();
        let joint = Joint {
            id,
            name: String::new(),
            parent: JointFrame { instance: self.board_instance, at: FrameRef::Shape { shape } },
            child: JointFrame { instance: self.post, at: FrameRef::Origin },
            flip: false,
            motion: JointMotion::Rigid,
        };
        self.rig.user(vec![Command::AddJoint { assembly: self.assembly, joint }]).unwrap();
        id
    }

    fn edit(&self, edit: BoardEdit) {
        self.rig.user(vec![Command::EditBoard { board: self.board, edits: vec![edit] }]).unwrap();
    }

    fn put_pins(&self, x: i64, y: i64, degrees: i32, side: Side) {
        let (at, angle) = (Point::um(x, y), Angle::from_degrees(degrees));
        let (component, locked) = (self.pins, false);
        let placement = Placement { component, at, angle, side, locked, reference_text: None, value_text: None };
        self.edit(BoardEdit::Place { placement });
    }

    /// Where the post stands, unless its joint is marked as broken.
    fn post(&self, joint: JointId) -> Option<[f64; 2]> {
        let snapshot = self.rig.session.snapshot();
        let state = &snapshot.assemblies[&self.assembly];
        let [x, y, z] = state.placements[&self.post].translation;
        if state.broken_joints.contains_key(&joint) {
            assert_eq!([x, y, z], ASIDE);
            return None;
        }
        Some([x, y].map(|value| (value * 1e6).round() / 1e6))
    }
}

fn is_near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn t_joint_05_a_joint_keeps_to_the_hole_of_a_component_wherever_it_goes() {
    let bench = Bench::new();
    let joint = bench.join(bench.hole(25.0, 16.27));
    assert_eq!(bench.post(joint), Some([25.0, 16.27]));
    bench.put_pins(30_000, 15_000, 90, Side::Front);
    assert_eq!(bench.post(joint), Some([28.73, 15.0]), "pin 1, not pin 2");
    bench.put_pins(30_000, 15_000, 90, Side::Back);
    assert_eq!(bench.post(joint), Some([31.27, 15.0]), "seen from above, it lies on the other side now");

    bench.edit(BoardEdit::TakeOff { components: vec![bench.pins] });
    assert_eq!(bench.post(joint), None);
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.post(joint), Some([31.27, 15.0]));
}

#[test]
fn t_joint_05_another_hole_in_the_old_place_is_not_the_same_hole() {
    let bench = Bench::new();
    let joint = bench.join(bench.hole(4.0, 4.0));
    let snapshot = bench.rig.session.snapshot();
    let mut screw = LooseFootprint::clone(&snapshot.project.boards[0].loose[0]);
    screw.at = Point::um(5_000, 6_000);
    let draw = |loose| BoardEdit::Draw { areas: vec![], texts: vec![], drawings: vec![], loose: vec![loose] };
    bench.edit(draw(screw.clone()));
    assert_eq!(bench.post(joint), Some([5.0, 6.0]));

    let another = LooseFootprint { id: LooseId::new(), ..screw };
    let delete = BoardEdit::Delete {
        tracks: vec![],
        vias: vec![],
        areas: vec![],
        texts: vec![],
        drawings: vec![],
        loose: vec![bench.screw],
    };
    let edits = vec![delete, draw(another)];
    bench.rig.user(vec![Command::EditBoard { board: bench.board, edits }]).unwrap();
    assert_eq!(bench.hole(5.0, 6.0).kind, allsmith_doc_model::ShapeKind::Face, "there is a hole");
    assert_eq!(bench.post(joint), None);
}

#[test]
fn t_joint_05_an_edge_from_a_sketch_moves_with_its_line() {
    let bench = Bench::new();
    let BoxPart { part, sketch, .. } = bench.case;
    bench.edit(BoardEdit::SetOutline { outline: BoardOutline::Sketch { part, sketch } });
    let joint = bench.join(bench.edge(50.0, 15.0));
    assert_eq!(bench.post(joint), Some([50.0, 15.0]));

    let sketched = |is_wanted: &dyn Fn(&SketchGeometry) -> bool| {
        let project = bench.rig.session.snapshot().project.clone();
        let feature = project.part(part).unwrap().features.iter().find(|feature| feature.id == sketch).unwrap().clone();
        let FeatureKind::Sketch { sketch } = feature.kind else { panic!("it is a sketch") };
        sketch.entities.into_iter().filter(|entity| is_wanted(&entity.geometry)).collect::<Vec<_>>()
    };
    let corner = |at: [f64; 2]| {
        let is_there =
            |geometry: &SketchGeometry| matches!(geometry, SketchGeometry::Point { at: place } if *place == at);
        sketched(&is_there)[0].id
    };
    let edit = |edits| bench.rig.user(vec![Command::EditSketch { part, sketch, edits }]).unwrap();
    edit(vec![
        SketchEdit::MovePoint { point: corner([50.0, 0.0]), to: [60.0, 0.0] },
        SketchEdit::MovePoint { point: corner([50.0, 30.0]), to: [60.0, 40.0] },
    ]);
    assert_eq!(bench.post(joint), Some([60.0, 20.0]));

    let (from, to) = (corner([60.0, 0.0]), corner([60.0, 40.0]));
    let is_line = |geometry: &SketchGeometry| matches!(geometry, SketchGeometry::Line { start, end } if [*start, *end] == [from, to]);
    let line: SketchEntity = sketched(&is_line)[0].clone();
    let redrawn = SketchEntity { id: EntityId::new(), ..line.clone() };
    edit(vec![SketchEdit::RemoveEntity { entity: line.id }, SketchEdit::AddEntity { entity: redrawn }]);
    assert!(is_near(bench.topology().bodies[0].bounds_max[0], 60.0), "the board looks the same");
    assert_eq!(bench.post(joint), None, "but it is another line");
}

#[test]
fn t_joint_05_an_edge_drawn_on_the_board_keeps_its_name_while_it_lies_still() {
    let bench = Bench::new();
    let corners = |right: i64| [(0, 0), (right, 0), (right, 30_000), (0, 30_000)].map(|(x, y)| Point::um(x, y));
    let outline = |right: i64| {
        let points = corners(right);
        let side = |from: usize| Shape::Lines { points: vec![points[from], points[(from + 1) % 4]] };
        bench.edit(BoardEdit::SetOutline { outline: BoardOutline::Own { shapes: [0, 1, 2, 3].map(side).into() } });
    };
    outline(50_000);
    let left = bench.join(bench.edge(0.0, 15.0));
    outline(45_000);
    assert_eq!(bench.post(left), Some([0.0, 15.0]), "the left side has not changed");
    let delete = Command::DeleteJoint { assembly: bench.assembly, joint: left };
    bench.rig.user(vec![delete]).unwrap();
    let right = bench.join(bench.edge(45.0, 15.0));
    outline(50_000);
    assert_eq!(bench.post(right), None, "a changed side does not pass as the old one");
}

#[test]
fn t_session_77_a_hole_of_a_painted_board_is_the_face_that_it_was() {
    let bench = Bench::new();
    let scene = bench.rig.session.view().assembly_scene(bench.assembly).unwrap();
    let plate = scene.iter().find(|body| body.id.ends_with(&format!("{}:0", bench.board))).unwrap();
    let mesh = plate.shape.mesh();
    assert!(plate.shape.colors().iter().any(|run| run.color == colors::PRINTING), "it is painted");
    let hole = bench.hole(4.0, 4.0);
    let place = bench.topology().bodies[0].faces.iter().position(|face| face.reference == hole).unwrap();
    // A click finds the face by its number. This one lies around the hole.
    let IndexRange { start, count } = mesh.faces[place];
    let corners = mesh.indices[start as usize..][..count as usize].iter();
    let corners = corners.map(|corner| [0, 1].map(|axis| f64::from(mesh.positions[3 * *corner as usize + axis])));
    assert!(count > 0 && corners.clone().all(|[x, y]| (x - 4.0).hypot(y - 4.0) < 2.0));
    let joint = bench.join(hole);
    assert_eq!(bench.post(joint), Some([4.0, 4.0]));
}
