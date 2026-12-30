//! Boards that somebody looks at by themselves, whether or not they stand in an assembly.

use std::{
    collections::BTreeSet,
    f64::consts::TAU,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use allsmith_doc_model::{AssemblyId, Command, Instance, InstanceId, Member, Transform};
use allsmith_electronics_model::{
    Angle, Board, BoardEdit, BoardId, BoardOutline, CopperThickness, FootprintEdit, FootprintId, Length,
    LooseFootprint, LooseId, Placement, Point, Presence, Shape, Side, testing::Sample,
};
use allsmith_mesh_data::SceneBody;
use allsmith_session::{
    Actor, BoardView, ErrorCode, HostMode, SceneRequest, SessionError, SessionEvent, testing::samples::electronics,
};

use crate::{
    board_bodies::sample,
    common::{Rig, code, wait_until},
};

const RESISTOR: &str = "Resistors.3dshapes/R_0603.step";
const HEADER: &str = "Pins.3dshapes/Pins_1x02.step";
/// The kernel that is played gives every 3D shape this colour. Neither a plate nor a simple body has it.
const KERNELS_GREY: [u8; 3] = [153; 3];

/// The board "Main" with R1 on its front, R2 on its back, the pins J1, and a jumper that is in no circuit.
struct Bench {
    rig: Rig,
    sample: Sample,
    board: BoardId,
    jumper: LooseId,
}

fn loose(footprint: FootprintId, at: Point) -> LooseFootprint {
    LooseFootprint {
        id: LooseId::new(),
        reference: String::new(),
        value: String::new(),
        footprint,
        at,
        angle: Angle::ZERO,
        side: Side::Front,
        locked: false,
        fitted: true,
        presence: Presence::default(),
        pads: Default::default(),
        reference_text: None,
        value_text: None,
    }
}

/// Without a circuit, and with this footprint only.
fn another_board(footprint: FootprintId) -> Board {
    let mut board = Board::new(BoardId::new(), "Other", None);
    let edge = Shape::Rectangle { from: Point::ORIGIN, to: Point::um(20_000, 20_000) };
    board.outline = BoardOutline::Own { shapes: vec![edge] };
    board.loose.push(Arc::new(loose(footprint, Point::um(10_000, 10_000))));
    board
}

impl Bench {
    fn new(resistor: Option<&str>, header: Option<&str>) -> Self {
        let rig = Rig::app();
        for file in [RESISTOR, HEADER] {
            rig.library.add_shape(file, file.as_bytes());
        }
        let (sample, mut board) = sample(resistor, header);
        Arc::make_mut(&mut board.placements[1]).side = Side::Back;
        let jumper = loose(sample.footprint("Pins_1x02").id, Point::um(40_000, 5_000));
        let (id, jumper_id) = (board.id, jumper.id);
        board.loose.push(Arc::new(jumper));
        rig.user(electronics(&sample, board)).unwrap();
        Self { rig, sample, board: id, jumper: jumper_id }
    }

    fn scene_of(&self, board: BoardId) -> Result<Vec<SceneBody>, SessionError> {
        Ok(self.rig.session.view().board_scene(board)?.unwrap())
    }

    fn scene(&self) -> Vec<SceneBody> {
        self.scene_of(self.board).unwrap()
    }

    /// Why the board has no body.
    fn reason(&self) -> String {
        self.rig.session.view().board_scene(self.board).unwrap().unwrap_err()
    }

    /// Whether a box is there only for now, and whether its height is known, by what the pictures call the component.
    fn boxes(&self) -> Vec<(String, bool, bool)> {
        let boxes = self.rig.session.view().boxes_on_board(self.board).unwrap();
        assert!(boxes.iter().all(|boxed| boxed.instance.is_none()), "{boxes:?}");
        boxes.into_iter().map(|boxed| (boxed.component.item, boxed.is_loading, boxed.is_height_known)).collect()
    }

    fn undo(&self) {
        self.rig.session.undo(Actor::User, None).unwrap();
    }

    fn component(&self, reference: &str) -> String {
        format!("component:{}", self.sample.id_of(reference))
    }

    fn edit(&self, edit: BoardEdit) {
        self.rig.user(vec![Command::EditBoard { board: self.board, edits: vec![edit] }]).unwrap();
    }

    fn put(&self, footprint: FootprintId) -> String {
        let loose = loose(footprint, Point::um(20_000, 25_000));
        let name = format!("loose:{}:0", loose.id);
        self.edit(BoardEdit::Draw { areas: vec![], texts: vec![], drawings: vec![], loose: vec![loose] });
        name
    }

    /// The boards that were named with each 3D shape that was loaded.
    fn announced(events: &[SessionEvent]) -> Vec<BTreeSet<BoardId>> {
        let boards = events.iter().filter_map(|event| match event {
            SessionEvent::ShapesLoaded { boards } => Some(boards.iter().copied().collect()),
            _ => None,
        });
        boards.collect()
    }
}

fn names(scene: &[SceneBody]) -> Vec<&str> {
    scene.iter().map(|body| body.id.as_str()).collect()
}

/// Those that look different in the second scene, or are only there.
fn changed(before: &[SceneBody], after: &[SceneBody]) -> Vec<String> {
    after.iter().filter(|body| !before.contains(body)).map(|body| body.id.clone()).collect()
}

/// From the lowest to the highest place of a body, in millimetres above the underside of the plate.
fn heights(body: &SceneBody) -> [f64; 2] {
    let [x, y, z, up] = [2, 6, 10, 14].map(|index| body.transform[index]);
    let (corners, _) = body.shape.mesh().positions.as_chunks::<3>();
    let ends = corners.iter().fold([f32::MAX, f32::MIN], |[low, high], at| {
        let height = x * at[0] + y * at[1] + z * at[2] + up;
        [low.min(height), high.max(height)]
    });
    ends.map(|height| (f64::from(height) * 1e3).round() / 1e3)
}

#[test]
fn t_session_69_a_board_is_seen_by_itself_with_the_names_that_it_has_in_2d() {
    let bench = Bench::new(None, None);
    let before = bench.rig.fingerprint();
    let scene = bench.scene();
    let on_board =
        [bench.component("R1"), bench.component("R2"), bench.component("J1"), format!("loose:{}", bench.jumper)];
    let expected: Vec<String> =
        [bench.board.to_string()].iter().chain(&on_board).map(|name| format!("{name}:0")).collect();
    assert_eq!(names(&scene), expected);
    assert_eq!(heights(&scene[0]), [0.0, 1.6]);
    assert_eq!((heights(&scene[1]), heights(&scene[2])), ([1.6, 2.05], [-0.45, 0.0]), "R2 is on the back");
    assert_eq!(bench.rig.fingerprint(), before);

    let view: BoardView = serde_json::from_str(r#"{ "layers": ["*.Cu", "*.Fab", "*.CrtYd"] }"#).unwrap();
    let flat = bench.rig.session.view().scene(&SceneRequest::Board { board: bench.board, view }).unwrap();
    let in_2d: BTreeSet<&String> = flat.pieces.iter().flat_map(|piece| &piece.items).collect();
    assert!(on_board.iter().all(|name| in_2d.contains(name)), "{in_2d:?}");
}

#[test]
fn t_session_69_the_bodies_are_those_that_the_board_has_in_an_assembly() {
    let bench = Bench::new(None, None);
    let alone = bench.scene();
    let (assembly, instance) = (AssemblyId::new(), InstanceId::new());
    let member = Member::Board(bench.board);
    let put = Instance { id: instance, name: String::new(), member, grounded: true, placement: Transform::IDENTITY };
    let add = Command::AddAssembly { id: assembly, name: "Lamp".into() };
    bench.rig.user(vec![add, Command::AddInstance { assembly, instance: put }]).unwrap();
    let in_assembly = || -> Vec<SceneBody> {
        let scene = bench.rig.session.view().assembly_scene(assembly).unwrap();
        let own_name = |id: &str| id.strip_prefix(&format!("{instance}/")).unwrap().to_owned();
        scene.into_iter().map(|body| SceneBody { id: own_name(&body.id), ..body }).collect()
    };
    assert_eq!(in_assembly(), alone);
    assert_eq!(bench.scene(), alone, "it makes no difference that it stands in an assembly now");

    let placement = Transform { translation: [5.0, 0.0, 10.0], ..Transform::IDENTITY };
    bench.rig.user(vec![Command::PlaceInstance { assembly, instance, placement, grounded: true }]).unwrap();
    assert_ne!(in_assembly(), alone);
    assert_eq!(bench.scene(), alone, "by itself it lies at the origin");
}

#[test]
fn t_session_69_a_board_that_is_gone_is_not_found() {
    let bench = Bench::new(None, None);
    let view = bench.rig.session.view();
    bench.rig.user(vec![Command::DeleteBoard { board: bench.board }]).unwrap();
    assert_eq!(code(bench.scene_of(bench.board)), ErrorCode::NotFound);
    assert_eq!(view.board_scene(bench.board).unwrap().unwrap().len(), 5, "an earlier version still has it");
}

#[test]
fn t_session_70_a_board_that_cannot_have_a_body_says_why() {
    let bench = Bench::new(None, None);
    let scene = bench.scene();
    let set = |outline| bench.edit(BoardEdit::SetOutline { outline });
    set(BoardOutline::None);
    assert!(bench.reason().contains("none has been drawn yet"), "{}", bench.reason());
    assert_eq!(bench.boxes(), []);
    bench.undo();
    assert_eq!(bench.scene(), scene, "undo brings the edge back");

    let drawn = bench.rig.add_box("Drawn", [40.0, 30.0, 2.0]);
    set(BoardOutline::Sketch { part: drawn.part, sketch: drawn.sketch });
    assert_eq!(names(&bench.scene()), names(&scene));
    bench.rig.user(vec![Command::DeletePart { part: drawn.part }]).unwrap();
    assert!(bench.reason().contains("was deleted"), "{}", bench.reason());

    // A circle in so many straight pieces that the kernel would need minutes for them.
    let corner = |index: u32| {
        let angle = f64::from(index) / 20_001.0 * TAU;
        Point::um((angle.cos() * 200_000.0) as i64, (angle.sin() * 200_000.0) as i64)
    };
    set(BoardOutline::Own { shapes: vec![Shape::Polygon { points: (0..20_001).map(corner).collect() }] });
    assert!(bench.reason().contains("more than 20000"), "{}", bench.reason());
}

#[test]
fn t_session_71_a_change_is_seen_and_what_looks_as_before_has_the_same_shape() {
    let bench = Bench::new(None, None);
    let [r1, j1] = ["R1", "J1"].map(|reference| format!("{}:0", bench.component(reference)));
    let (plate, jumper) = (format!("{}:0", bench.board), format!("loose:{}:0", bench.jumper));
    let placed = bench.rig.session.snapshot().project.boards[0].placements[0].clone();
    let place = |change: fn(&mut Placement)| {
        let mut placement = Placement::clone(&placed);
        change(&mut placement);
        BoardEdit::Place { placement }
    };
    let edge = Shape::Rectangle { from: Point::ORIGIN, to: Point::um(60_000, 40_000) };
    let changes = [
        // The pads of a component are painted onto the plate.
        ("moved", place(|placement| placement.at = Point::um(12_000, 21_000)), vec![&plate, &r1]),
        ("flipped", place(|placement| placement.side = Side::Back), vec![&plate, &r1]),
        ("taken off", BoardEdit::TakeOff { components: vec![placed.component] }, vec![&plate]),
        ("larger", BoardEdit::SetOutline { outline: BoardOutline::Own { shapes: vec![edge] } }, vec![&plate]),
        (
            "thinner",
            BoardEdit::SetLayers {
                copper_layers: 2,
                thickness: Length::from_um(800),
                copper_thickness: CopperThickness::USUAL,
            },
            vec![&plate, &r1, &j1, &jumper],
        ),
    ];
    for (name, edit, expected) in changes {
        let before = bench.scene();
        bench.edit(edit);
        let after = bench.scene();
        assert_eq!(changed(&before, &after).iter().collect::<Vec<_>>(), expected, "{name}");
        assert_eq!(after.iter().any(|body| body.id == r1), name != "taken off");
        for body in after.iter().filter(|body| body.id != plate) {
            let old = before.iter().find(|old| old.id == body.id).unwrap();
            assert!(Arc::ptr_eq(&old.shape, &body.shape), "{name}: {} was made again", body.id);
        }
        bench.undo();
        assert_eq!(bench.scene(), before, "{name}, and taken back");
    }
}

#[test]
fn t_session_72_a_board_that_nobody_looks_at_loads_nothing() {
    let bench = Bench::new(Some(RESISTOR), Some(HEADER));
    bench.edit(BoardEdit::SetOutline { outline: BoardOutline::None });
    bench.undo();
    bench.rig.session.save().unwrap();
    let again = Rig::reopen(HostMode::App, Arc::clone(&bench.rig.repository)).unwrap();
    thread::sleep(Duration::from_millis(50));
    assert_eq!((bench.rig.kernel.calls(), again.kernel.calls()), (0, 0));

    let events = bench.rig.events();
    let (assembly, id) = (AssemblyId::new(), InstanceId::new());
    let member = Member::Board(bench.board);
    let instance = Instance { id, name: String::new(), member, grounded: true, placement: Transform::IDENTITY };
    let add = Command::AddAssembly { id: assembly, name: "Lamp".into() };
    bench.rig.user(vec![add, Command::AddInstance { assembly, instance }]).unwrap();
    wait_until(|| Bench::announced(&events.lock().unwrap()).len() == 2);
}

#[test]
fn t_session_72_nothing_is_worked_out_before_somebody_looks_again() {
    let bench = Bench::new(None, None);
    let plate = bench.scene().swap_remove(0).shape;
    let kept = Arc::strong_count(&plate);
    assert!(kept > 1, "the session keeps the last bodies");
    let edge = Shape::Rectangle { from: Point::ORIGIN, to: Point::um(60_000, 40_000) };
    bench.edit(BoardEdit::SetOutline { outline: BoardOutline::Own { shapes: vec![edge] } });
    assert_eq!(Arc::strong_count(&plate), kept, "a change makes no other plate");
    bench.scene();
    assert_eq!(Arc::strong_count(&plate), 1, "whoever looks gets another one");
}

#[test]
fn t_session_74_the_boxes_on_a_board_by_itself_say_why_they_are_there() {
    let bench = Bench::new(Some(RESISTOR), None);
    let [r1, r2, j1] = ["R1", "R2", "J1"].map(|reference| bench.component(reference));
    let jumper = format!("loose:{}", bench.jumper);
    let held = bench.rig.kernel.hold_next_shape();
    let shapeless = |is_known: bool| [(j1.clone(), false, is_known), (jumper.clone(), false, is_known)];
    let loading = [(r1, true, true), (r2, true, true)];
    assert_eq!(bench.boxes(), [loading, shapeless(false)].concat());
    held.wait();
    held.release();
    wait_until(|| bench.boxes() == shapeless(false));
    let boxes = bench.rig.session.view().boxes_on_board(bench.board).unwrap();
    assert_eq!(boxes[0].reason, "its footprint has no 3D shape");
    assert_eq!(boxes[0].component.reference, "J1");

    let footprint = bench.sample.footprint("Pins_1x02").id;
    let edits = vec![FootprintEdit::SetHeight { height: Some(Length::from_um(8_500)) }];
    bench.rig.user(vec![Command::EditFootprint { footprint, edits }]).unwrap();
    assert_eq!(bench.boxes(), shapeless(true));
    assert_eq!(heights(&bench.scene()[3]), [-1.4, 10.1], "the pins go through the board");

    let other = another_board(bench.sample.footprint("R_0603").id);
    let id = other.id;
    bench.rig.user(vec![Command::AddBoard { board: Arc::new(other) }]).unwrap();
    let view = bench.rig.session.view();
    assert_eq!(view.boxes_on_board(id).unwrap(), []);
    assert_eq!(code(view.boxes_on_board(BoardId::new())), ErrorCode::NotFound);
}

#[test]
fn t_session_73_shapes_of_a_board_that_is_looked_at_come_one_after_the_other() {
    let bench = Bench::new(Some(RESISTOR), Some(HEADER));
    let events = bench.rig.events();
    let announced = || Bench::announced(&events.lock().unwrap());
    let first = bench.rig.kernel.hold_next_shape();
    let boxes = bench.scene();
    first.wait();
    let before = bench.rig.fingerprint();
    assert_eq!((bench.scene(), announced().len()), (boxes.clone(), 0));

    let second = bench.rig.kernel.hold_next_shape();
    first.release();
    second.wait();
    let own = [BTreeSet::from([bench.board])];
    assert_eq!(announced(), own);
    let half = bench.scene();
    let resistors = [bench.component("R1"), bench.component("R2")].map(|name| format!("{name}:0"));
    assert_eq!(changed(&boxes, &half), resistors);
    assert!(Arc::ptr_eq(&half[1].shape, &half[2].shape));

    second.release();
    wait_until(|| announced().len() == 2);
    assert_eq!(announced()[1..], own);
    let pins = [format!("{}:0", bench.component("J1")), format!("loose:{}:0", bench.jumper)];
    assert_eq!(changed(&half, &bench.scene()), pins);
    assert_eq!(bench.rig.fingerprint(), before, "that is no change of the project");
}

#[test]
fn t_session_73_a_change_brings_its_shapes_along() {
    let bench = Bench::new(Some(RESISTOR), None);
    let events = bench.rig.events();
    let count = || Bench::announced(&events.lock().unwrap()).len();
    bench.scene();
    wait_until(|| count() == 1);
    let file = "Resistors.3dshapes/R_0805.step";
    bench.rig.library.add_shape(file, file.as_bytes());
    let (larger, _) = sample(Some(file), None);
    let footprint = larger.footprint("R_0603").clone();
    bench.rig.user(vec![Command::AddFootprint { footprint: Arc::clone(&footprint) }]).unwrap();
    let held = bench.rig.kernel.hold_next_shape();
    let name = bench.put(footprint.id);
    held.wait();
    let boxed = bench.scene();
    held.release();
    wait_until(|| count() == 2);
    assert_eq!(changed(&boxed, &bench.scene()), [name]);
}

#[test]
fn t_session_73_a_shape_on_two_boards_is_loaded_once_and_announced_with_both() {
    let bench = Bench::new(Some(RESISTOR), None);
    let other = another_board(bench.sample.footprint("R_0603").id);
    let id = other.id;
    bench.rig.user(vec![Command::AddBoard { board: Arc::new(other) }]).unwrap();
    let events = bench.rig.events();
    let held = bench.rig.kernel.hold_next_shape();
    bench.scene();
    held.wait();
    let box_only = bench.scene_of(id).unwrap();
    held.release();
    let announced = || Bench::announced(&events.lock().unwrap());
    wait_until(|| !announced().is_empty());
    assert_eq!(announced(), [BTreeSet::from([bench.board, id])]);
    assert_eq!(changed(&box_only, &bench.scene_of(id).unwrap()).len(), 1);
}

#[test]
fn t_session_73_nothing_is_said_about_a_board_that_was_deleted_meanwhile() {
    let bench = Bench::new(Some(RESISTOR), Some(HEADER));
    let other = another_board(bench.sample.footprint("Pins_1x02").id);
    let id = other.id;
    bench.rig.user(vec![Command::AddBoard { board: Arc::new(other) }]).unwrap();
    let events = bench.rig.events();
    let held = bench.rig.kernel.hold_next_shape();
    bench.scene();
    held.wait();
    bench.rig.user(vec![Command::DeleteBoard { board: bench.board }]).unwrap();
    held.release();
    bench.scene_of(id).unwrap();
    let announced = || Bench::announced(&events.lock().unwrap());
    wait_until(|| !announced().is_empty());
    assert_eq!(announced(), [BTreeSet::from([id])]);
}

#[test]
fn t_session_73_an_agent_can_look_at_a_board_that_its_transaction_has_just_made() {
    let bench = Bench::new(Some(RESISTOR), None);
    let events = bench.rig.events();
    let announced = || Bench::announced(&events.lock().unwrap());
    let other = another_board(bench.sample.footprint("R_0603").id);
    let id = other.id;
    let session = &bench.rig.session;
    let look = |is_kept: bool| {
        session.transaction(Actor::Agent, bench.rig.base(), "Look", |transaction| {
            transaction.apply(vec![Command::AddBoard { board: Arc::new(other.clone()) }])?;
            let calls = bench.rig.kernel.calls();
            assert_eq!(transaction.view().board_scene(id)?.unwrap().len(), 2);
            thread::sleep(Duration::from_millis(20));
            assert_eq!(bench.rig.kernel.calls(), calls, "the change goes first");
            if is_kept { Ok(()) } else { transaction.apply(vec![]).map(drop) }
        })
    };
    assert_eq!(code(look(false)), ErrorCode::InvalidArgs);
    assert_eq!(code(bench.scene_of(id)), ErrorCode::NotFound);
    look(true).unwrap();
    wait_until(|| !announced().is_empty());
    assert_eq!(announced(), [BTreeSet::from([id])]);
}

/// The components that are shown with their own 3D shape.
fn shapes(scene: &[SceneBody]) -> Vec<&str> {
    let is_shape = |body: &&SceneBody| body.shape.colors().first().is_some_and(|run| run.color == KERNELS_GREY);
    scene.iter().filter(is_shape).map(|body| body.id.as_str()).collect()
}

#[test]
fn t_session_75_a_picture_waits_for_the_shapes_that_are_loading() {
    let bench = Bench::new(Some(RESISTOR), None);
    let before = bench.rig.fingerprint();
    let held = bench.rig.kernel.hold_next_shape();
    thread::scope(|scope| {
        let picture = scope.spawn(|| bench.rig.session.view().loaded_board_scene(bench.board).unwrap());
        held.wait();
        thread::sleep(Duration::from_millis(100));
        assert!(!picture.is_finished());
        held.release();
        let resistors = ["R1", "R2"].map(|reference| format!("{}:0", bench.component(reference)));
        let scene = picture.join().unwrap();
        assert_eq!(shapes(&scene), resistors);
        assert_eq!(scene, bench.scene());
    });
    assert_eq!(bench.rig.fingerprint(), before);
}

#[test]
fn t_session_75_what_does_not_load_in_time_is_a_box() {
    let bench = Bench::new(Some(RESISTOR), None);
    bench.rig.session.wait_for_shapes_at_most(Duration::from_millis(20));
    let held = bench.rig.kernel.hold_next_shape();
    let scene = bench.rig.session.view().loaded_board_scene(bench.board).unwrap();
    held.wait();
    assert_eq!((scene.len(), shapes(&scene).len()), (5, 0));
}

#[test]
fn t_session_75_a_board_without_a_body_is_refused_with_the_reason() {
    let bench = Bench::new(Some(RESISTOR), None);
    bench.edit(BoardEdit::SetOutline { outline: BoardOutline::None });
    let loaded = |board| bench.rig.session.view().loaded_board_scene(board).unwrap_err();
    let refused = loaded(bench.board);
    assert_eq!((refused.code, refused.message), (ErrorCode::InvalidArgs, bench.reason()));
    assert_eq!(loaded(BoardId::new()).code, ErrorCode::NotFound);
}

#[test]
fn t_session_75_a_transaction_waits_for_its_own_board_until_it_is_out_of_time() {
    let bench = Bench::new(Some(RESISTOR), None);
    let look = |stop_after: Option<Duration>| {
        let other = another_board(bench.sample.footprint("R_0603").id);
        let id = other.id;
        bench.rig.session.transaction(Actor::Agent, bench.rig.base(), "Look", |transaction| {
            transaction.apply(vec![Command::AddBoard { board: Arc::new(other) }])?;
            if let Some(rest) = stop_after {
                transaction.stop_at(Instant::now() + rest);
            }
            Ok(shapes(&transaction.view().loaded_board_scene(id)?).len())
        })
    };
    let held = bench.rig.kernel.hold_next_shape();
    let asked = Instant::now();
    assert_eq!(code(look(Some(Duration::from_millis(50)))), ErrorCode::Cancelled);
    assert!(asked.elapsed() < Duration::from_secs(10), "it did not wait for the shape");
    held.release();
    assert_eq!(look(None).unwrap().0, 1);
}
