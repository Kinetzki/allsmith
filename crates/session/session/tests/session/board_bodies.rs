//! What stands in an assembly for a board: its plate, and each component as a 3D shape or as a simple body.

use std::{sync::Arc, thread, time::Duration};

use allsmith_doc_model::{
    AssemblyId, Command, DrawingId, DrawingView, Instance, InstanceId, Member, ModelRef, Sheet, Transform,
    ViewDirection, ViewId, ViewKind,
};
use allsmith_electronics_model::{
    Board, BoardEdit, BoardId, BoardOutline, ComponentModel, Footprint, FootprintEdit, Length, LibraryRef, Point,
    Shape, ShapeOrigin, testing::Sample,
};
use allsmith_session::{
    Actor, BoxedComponent, ErrorCode, ExportFormat, ExportRequest, ExportTarget, HostMode, InterferenceReport,
    MeasuredPair, MeasuredThing, SessionError, SessionEvent,
    testing::samples::{BoxPart, electronics},
};
use allsmith_sheet_model::ViewOutcome;

use crate::common::{Rig, code, resize, wait_until};

const RESISTOR: &str = "Resistors.3dshapes/R_0603.step";
const HEADER: &str = "Pins.3dshapes/Pins_1x02.step";
const LOADING: &str = "its 3D shape is still loading";

/// The board "Main" with the resistors R1 and R2, which are 0.45 mm high, and the pins J1, of which nobody knows how
/// high they are. In the assembly, a lid of 50 by 30 by 2 mm hangs so low that the resistors stick 0.25 mm into it.
struct Bench {
    rig: Rig,
    lid: BoxPart,
    board: BoardId,
    assembly: AssemblyId,
    lid_instance: InstanceId,
    board_instance: InstanceId,
}

/// A resistor's footprint with this shape, and pins with that one.
pub fn sample(resistor: Option<&str>, header: Option<&str>) -> (Sample, Board) {
    let mut sample = Sample::new().with("R", &["R1", "R2", "J1"]);
    for (name, file) in [("R_0603", resistor), ("Pins_1x02", header)] {
        let footprint = sample.footprints.iter_mut().find(|footprint| footprint.name == name).unwrap();
        Arc::make_mut(footprint).models = file.map(ComponentModel::new).into_iter().collect();
    }
    let pins = sample.footprint("Pins_1x02").id;
    let last = Arc::make_mut(&mut sample.circuit.components[2]);
    last.footprint = Some(pins);
    let board = sample.board();
    (sample, board)
}

impl Bench {
    fn new() -> Self {
        let bench = Self::apart(sample(None, None));
        bench.put_together();
        bench
    }

    /// Without the assembly, so that nothing is loaded yet.
    fn apart((sample, board): (Sample, Board)) -> Self {
        let rig = Rig::app();
        for file in [RESISTOR, HEADER] {
            rig.library.add_shape(file, file.as_bytes());
        }
        let lid = rig.add_box("Lid", [50.0, 30.0, 2.0]);
        let id = board.id;
        rig.user(electronics(&sample, board)).unwrap();
        let (assembly, lid_instance, board_instance) = (AssemblyId::new(), InstanceId::new(), InstanceId::new());
        Self { rig, lid, board: id, assembly, lid_instance, board_instance }
    }

    fn put_together(&self) {
        let add = |id, name: &str, member, z| {
            let placement = Transform { translation: [0.0, 0.0, z], ..Transform::IDENTITY };
            let instance = Instance { id, name: name.into(), member, grounded: true, placement };
            Command::AddInstance { assembly: self.assembly, instance }
        };
        let commands = vec![
            Command::AddAssembly { id: self.assembly, name: "Lamp".into() },
            add(self.lid_instance, "Lid", Member::Part(self.lid.part), 1.8),
            add(self.board_instance, "Lamp board", Member::Board(self.board), 0.0),
        ];
        self.rig.user(commands).unwrap();
    }

    fn edit(&self, edit: BoardEdit) {
        self.rig.user(vec![Command::EditBoard { board: self.board, edits: vec![edit] }]).unwrap();
    }

    /// Moves the lid to this height above the board's lower side.
    fn hold_lid_at(&self, z: f64) {
        let placement = Transform { translation: [0.0, 0.0, z], ..Transform::IDENTITY };
        let (assembly, instance) = (self.assembly, self.lid_instance);
        self.rig.user(vec![Command::PlaceInstance { assembly, instance, placement, grounded: true }]).unwrap();
    }

    fn compare(&self) -> InterferenceReport {
        self.rig.session.view().interference(self.assembly, 0.0).unwrap()
    }

    /// The whole board, or something on it.
    fn on_board(&self, component: Option<&str>) -> MeasuredThing {
        MeasuredThing { instance: Some(self.board_instance), component: component.map(str::to_owned), shape: None }
    }

    /// From the lid.
    fn measure(&self, component: Option<&str>) -> Result<MeasuredPair, SessionError> {
        let lid = MeasuredThing { instance: Some(self.lid_instance), component: None, shape: None };
        self.rig.session.view().measure(ModelRef::Assembly(self.assembly), &lid, &self.on_board(component))
    }

    /// The components that stick into the lid, and how much of them.
    fn hits(&self) -> Vec<(String, f64)> {
        self.compare().overlaps.into_iter().map(|hit| self.hit(hit)).collect()
    }

    fn hit(&self, hit: allsmith_session::Interference) -> (String, f64) {
        assert_eq!((hit.a, hit.b, hit.a_component), (self.lid_instance, self.board_instance, None));
        (hit.b_component.unwrap().reference, (hit.volume * 1e6).round() / 1e6)
    }

    fn export(&self, format: ExportFormat) -> (Vec<String>, allsmith_session::Exported) {
        let target = ExportTarget::Model(ModelRef::Assembly(self.assembly));
        let (path, overwrite, despite_problems) = ("lamp".into(), true, false);
        let request = ExportRequest { actor: Actor::User, target, format, path, overwrite, despite_problems };
        let exported = self.rig.session.export(request).unwrap();
        let text = String::from_utf8(self.rig.repository.export("lamp").unwrap()).unwrap();
        let bodies = text.lines().skip(1).map(|line| line.split(" [").next().unwrap().to_owned());
        (bodies.collect(), exported)
    }

    fn footprint(&self, name: &str) -> Arc<Footprint> {
        let project = self.rig.session.snapshot().project.clone();
        project.footprints.iter().find(|footprint| footprint.name == name).unwrap().clone()
    }

    fn set_height(&self, name: &str, height: i64) {
        let edits = vec![FootprintEdit::SetHeight { height: Some(Length::from_um(height)) }];
        self.rig.user(vec![Command::EditFootprint { footprint: self.footprint(name).id, edits }]).unwrap();
    }

    fn boxes(&self) -> Vec<(String, String)> {
        named(&self.rig.session.view().boxed_components(self.assembly).unwrap())
    }
}

fn named(components: &[BoxedComponent]) -> Vec<(String, String)> {
    components.iter().map(|boxed| (boxed.component.reference.clone(), boxed.reason.clone())).collect()
}

fn owned(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

/// How much of a resistor's box is in the lid.
fn box_in_lid(depth: f64) -> f64 {
    (1.6 * 0.824 * depth * 1e6).round() / 1e6
}

#[test]
fn t_session_28_a_hit_names_the_component_and_nothing_is_compared_with_its_own_board() {
    let (sample, mut board) = sample(None, None);
    let at = board.placements[0].at;
    Arc::make_mut(&mut board.placements[1]).at = at;
    let bench = Bench::apart((sample, board));
    bench.put_together();
    let report = bench.compare();
    let depth = box_in_lid(0.25);
    let hits: Vec<_> = report.overlaps.iter().cloned().map(|hit| bench.hit(hit)).collect();
    assert_eq!(hits, [("R1".to_owned(), depth), ("R2".to_owned(), depth)]);
    let snapshot = bench.rig.session.snapshot();
    let resistor = snapshot.project.circuits[0].by_reference("R1").unwrap().id;
    assert_eq!(report.overlaps[0].b_component.as_ref().unwrap().item, format!("component:{resistor}"));
    assert_eq!(named(&report.unknown_heights), owned(&[("J1", "its footprint has no 3D shape")]));
    let pins = &report.unknown_heights[0];
    assert_eq!((pins.is_height_known, pins.is_loading), (false, false));
    assert_eq!((report.boxes.len(), report.without_body.len()), (0, 0));

    bench.hold_lid_at(2.11);
    assert_eq!(bench.hits(), []);
}

/// In whole micrometres.
fn um(length: f64) -> f64 {
    (length * 1e3).round()
}

#[test]
fn t_session_117_what_lies_on_a_board_is_measured_by_its_name() {
    let bench = Bench::new();
    bench.hold_lid_at(2.3);
    let resistor = bench.rig.session.snapshot().project.circuits[0].by_reference("R1").unwrap().id;
    let item = format!("component:{resistor}");
    let apart = |component| um(bench.measure(component).unwrap().measurement.distance);
    assert_eq!([Some("R1"), Some("r1"), Some(&*item), None].map(apart), [250.0, 250.0, 250.0, 700.0]);
    let side_by_side = bench.rig.session.view().measure(
        ModelRef::Assembly(bench.assembly),
        &bench.on_board(Some("R1")),
        &bench.on_board(Some("R2")),
    );
    assert_eq!(um(side_by_side.unwrap().measurement.distance), 8_400.0);
    let pins = bench.measure(Some("J1")).unwrap_err();
    assert_eq!(pins.code, ErrorCode::InvalidArgs);
    assert!(pins.message.contains("its footprint has no 3D shape"), "{pins}");
    assert_eq!([Some("X9"), Some("")].map(|name| code(bench.measure(name))), [ErrorCode::NotFound; 2]);

    let report = bench.rig.session.view().interference(bench.assembly, 9.0).unwrap();
    let close = report.too_close.iter().map(|found| {
        assert_eq!((found.a, found.b, &found.a_component), (bench.lid_instance, bench.board_instance, &None));
        (found.b_component.as_ref().map(|component| &*component.reference), um(found.distance))
    });
    let expected = [(Some("R1"), 250.0), (Some("R2"), 250.0), (None, 700.0)];
    assert_eq!(close.collect::<Vec<_>>(), expected, "nothing is compared with its own board");
    assert_eq!(named(&report.unknown_heights), owned(&[("J1", "its footprint has no 3D shape")]));
}

#[test]
fn t_session_117_the_closest_shape_of_a_component_counts_once_it_is_loaded() {
    let (mut sample, board) = sample(Some(RESISTOR), None);
    let footprint = sample.footprints.iter_mut().find(|footprint| footprint.name == "R_0603").unwrap();
    let models = &mut Arc::make_mut(footprint).models;
    let high = [Length::ZERO, Length::ZERO, Length::from_um(15_000)];
    models.push(ComponentModel { offset: high, ..models[0].clone() });
    let bench = Bench::apart((sample, board));
    let held = bench.rig.kernel.hold_next_shape();
    bench.put_together();
    bench.hold_lid_at(40.0);
    held.wait();
    thread::scope(|scope| {
        let measured = scope.spawn(|| bench.measure(Some("R1")).unwrap());
        thread::sleep(Duration::from_millis(100));
        assert!(!measured.is_finished());
        held.release();
        let measured = measured.join().unwrap();
        // The higher one of two cubes of 10 mm ends at 1.6 + 15 + 10 mm, and a model begins 0.05 mm above the board.
        assert_eq!((um(measured.measurement.distance), measured.boxes), (13_350.0, vec![]));
    });
}

#[test]
fn t_session_117_what_does_not_load_in_time_is_measured_as_a_box_and_named() {
    let bench = Bench::apart(sample(Some(RESISTOR), None));
    bench.rig.session.wait_for_shapes_at_most(Duration::from_millis(20));
    let held = bench.rig.kernel.hold_next_shape();
    bench.put_together();
    bench.hold_lid_at(2.3);
    held.wait();
    let measured = bench.measure(Some("R2")).unwrap();
    assert_eq!(um(measured.measurement.distance), 250.0);
    assert_eq!(named(&measured.boxes), owned(&[("R2", LOADING)]), "only of what is measured");
    held.release();
}

#[test]
fn t_solid_11_a_component_with_the_usual_height_of_its_kind_is_listed_and_not_compared() {
    let (mut sample, board) = sample(None, None);
    let pins = sample.footprints.iter_mut().find(|footprint| footprint.name == "Pins_1x02").unwrap();
    let name = "PinHeader_1x02_P2.54mm_Vertical";
    Arc::make_mut(pins).source = Some(LibraryRef::new("Connector_PinHeader_2.54mm", name));
    let bench = Bench::apart((sample, board));
    bench.put_together();
    let report = bench.compare();
    assert_eq!(named(&report.unknown_heights), owned(&[("J1", "its footprint has no 3D shape")]));
    let pins = &report.unknown_heights[0];
    assert_eq!((pins.is_height_known, pins.usual_height), (false, Some(Length::from_um(9_300))));
    assert_eq!(bench.hits().len(), 2, "the pins would stick into the lid, but nobody knows how high they are");
    bench.set_height("Pins_1x02", 8_500);
    assert_eq!((bench.hits().len(), bench.compare().unknown_heights), (3, Vec::new()));
    let boxes = bench.rig.session.view().boxed_components(bench.assembly).unwrap();
    assert!(boxes.iter().all(|boxed| boxed.is_height_known && boxed.usual_height.is_none()), "{boxes:?}");
}

#[test]
fn a_height_holds_for_every_component_with_the_footprint_and_is_one_step() {
    let bench = Bench::new();
    let before = bench.rig.session.snapshot().project.clone();
    bench.set_height("R_0603", 950);
    bench.set_height("Pins_1x02", 8_500);
    let [low, high] = [box_in_lid(0.75), 3.6 * 6.1 * 2.0];
    let hits = bench.hits();
    assert_eq!(hits[..2], [("R1".to_owned(), low), ("R2".to_owned(), low)]);
    assert_eq!((hits[2].0.as_str(), (hits[2].1 - high).abs() < 1e-5), ("J1", true), "{hits:?}");
    assert_eq!(bench.compare().unknown_heights, []);
    assert_eq!(bench.rig.session.snapshot().undo.as_ref().unwrap().label, "Edit footprint");
    for _ in 0..2 {
        bench.rig.session.undo(Actor::User, None).unwrap();
    }
    assert_eq!(bench.rig.session.snapshot().project, before);

    bench.set_height("R_0603", 0);
    assert_eq!(bench.hits(), [], "with a height of zero nothing stands there");
}

#[test]
fn t_session_33_a_question_waits_for_the_shapes_that_are_loading() {
    let bench = Bench::apart(sample(Some(RESISTOR), None));
    let held = bench.rig.kernel.hold_next_shape();
    bench.put_together();
    held.wait();
    assert_eq!(bench.boxes()[..2], owned(&[("R1", LOADING), ("R2", LOADING)]));
    thread::scope(|scope| {
        let comparison = scope.spawn(|| bench.compare());
        let file = scope.spawn(|| bench.export(ExportFormat::Step));
        let picture = scope.spawn(|| bench.rig.session.view().exploded_scene(bench.assembly, 1.0).unwrap());
        thread::sleep(Duration::from_millis(100));
        assert!(!comparison.is_finished() && !file.is_finished() && !picture.is_finished());
        held.release();
        let report = comparison.join().unwrap();
        let hits: Vec<_> = report.overlaps.iter().cloned().map(|hit| bench.hit(hit)).collect();
        assert_eq!(hits, [("R1".to_owned(), 200.0), ("R2".to_owned(), 200.0)], "every shape is a cube of 10 mm");
        assert_eq!((report.boxes.len(), named(&report.unknown_heights).len()), (0, 1));
        let (bodies, exported) = file.join().unwrap();
        assert_eq!(bodies, ["Lid", "Lamp board", "Lamp board/R1", "Lamp board/R2"]);
        assert_eq!((exported.boxes.len(), named(&exported.unknown_heights)[0].0.as_str()), (0, "J1"));
        let scene = picture.join().unwrap();
        let [first, second, pins] = [2, 3, 4].map(|index: usize| scene[index].shape.colors()[0].color);
        assert!(first == second && first != pins, "only the pins have a body that was made up");
    });
}

#[test]
fn t_session_35_a_slow_question_is_answered_from_the_version_it_was_asked_about() {
    let bench = Bench::apart(sample(Some(RESISTOR), None));
    let held = bench.rig.kernel.hold_next_shape();
    bench.put_together();
    held.wait();
    let view = bench.rig.session.view();
    thread::scope(|scope| {
        let comparison = scope.spawn(|| view.interference(bench.assembly, 0.0).unwrap());
        bench.hold_lid_at(100.0);
        assert!(!comparison.is_finished());
        held.release();
        let hits: Vec<_> = comparison.join().unwrap().overlaps.into_iter().map(|hit| bench.hit(hit)).collect();
        assert_eq!(hits, [("R1".to_owned(), 200.0), ("R2".to_owned(), 200.0)]);
    });
    assert_eq!(bench.hits(), []);
}

#[test]
fn t_session_33_what_does_not_load_in_time_is_a_box_and_named() {
    let bench = Bench::apart(sample(Some(RESISTOR), Some(HEADER)));
    bench.rig.session.wait_for_shapes_at_most(Duration::from_millis(20));
    let held = bench.rig.kernel.hold_next_shape();
    bench.put_together();
    held.wait();
    let report = bench.compare();
    let hits: Vec<_> = report.overlaps.iter().cloned().map(|hit| bench.hit(hit)).collect();
    assert_eq!(hits, [("R1".to_owned(), box_in_lid(0.25)), ("R2".to_owned(), box_in_lid(0.25))]);
    let resistors = owned(&[("R1", LOADING), ("R2", LOADING)]);
    assert_eq!(named(&report.boxes), resistors);
    assert_eq!(named(&report.unknown_heights), owned(&[("J1", LOADING)]));
    assert!(report.boxes.iter().chain(&report.unknown_heights).all(|boxed| boxed.is_loading));

    let (bodies, exported) = bench.export(ExportFormat::Stl);
    assert_eq!(bodies, ["Lid", "Lamp board", "Lamp board/R1", "Lamp board/R2"]);
    assert_eq!((named(&exported.boxes), named(&exported.unknown_heights)), (resistors, owned(&[("J1", LOADING)])));

    held.release();
    wait_until(|| bench.boxes().is_empty());
    assert_eq!(bench.export(ExportFormat::Stl).0.len(), 5);
}

#[test]
fn boxes_make_way_for_shapes_and_the_same_shape_is_shown_once() {
    let bench = Bench::apart(sample(Some(RESISTOR), None));
    let events = bench.rig.events();
    let held = bench.rig.kernel.hold_next_shape();
    bench.put_together();
    held.wait();
    let revision = bench.rig.revision();
    let scene = || bench.rig.session.view().assembly_scene(bench.assembly).unwrap();
    let boxes = scene();
    assert_eq!(boxes.len(), 5, "the lid, the plate, two resistors and the pins");
    held.release();
    wait_until(|| events.lock().unwrap().contains(&SessionEvent::ShapesLoaded { boards: vec![bench.board] }));
    let shapes = scene();
    assert_eq!(bench.rig.revision(), revision, "that is no change of the project");
    let is_same = |index: usize| shapes[index] == boxes[index];
    assert_eq!([0, 1, 2, 3, 4].map(is_same), [true, true, false, false, true]);
    assert!(Arc::ptr_eq(&shapes[2].shape, &shapes[3].shape));
    assert_eq!(shapes[2].shape.colors().len(), shapes[2].shape.mesh().faces.len());
    let x = |index: usize| shapes[index].transform[12];
    assert_eq!((x(2), x(3)), (10.0, 20.0));
}

#[test]
fn t_solid_05_an_edit_goes_before_the_next_shape() {
    let bench = Bench::apart(sample(Some(RESISTOR), Some(HEADER)));
    let first = bench.rig.kernel.hold_next_shape();
    bench.put_together();
    first.wait();
    thread::scope(|scope| {
        let change = bench.rig.kernel.hold_next_build();
        let edit = scope.spawn(|| bench.rig.user(vec![resize(&bench.lid, 3.0)]).unwrap());
        change.wait();
        let calls = bench.rig.kernel.calls();
        first.release();
        wait_until(|| bench.rig.kernel.calls() > calls);
        thread::sleep(Duration::from_millis(100));
        assert_eq!(bench.rig.kernel.calls(), calls + 1, "the second shape waits until the edit is through");
        change.release();
        edit.join().unwrap();
    });
    wait_until(|| bench.boxes().is_empty());
}

#[test]
fn t_session_34_an_edit_goes_between_two_portions_of_a_comparison() {
    let bench = Bench::new();
    let expected = bench.hits();
    bench.rig.kernel.compare_in_portions(1);
    let portion = bench.rig.kernel.hold_next_comparison();
    thread::scope(|scope| {
        let comparison = scope.spawn(|| bench.hits());
        portion.wait();
        let change = bench.rig.kernel.hold_next_build();
        let edit = scope.spawn(|| bench.rig.user(vec![resize(&bench.lid, 0.1)]).unwrap());
        change.wait();
        let calls = bench.rig.kernel.calls();
        portion.release();
        wait_until(|| bench.rig.kernel.calls() > calls);
        thread::sleep(Duration::from_millis(100));
        assert_eq!(bench.rig.kernel.calls(), calls + 1, "the second portion waits until the edit is through");
        change.release();
        edit.join().unwrap();
        assert_eq!(comparison.join().unwrap(), expected, "it is about the project as it was asked about");
    });
}

#[test]
fn t_session_51_a_board_that_is_pulled_apart_counts_with_the_boxes_of_its_components() {
    let way_of_lid = |bench: &Bench| {
        let ways = bench.rig.session.view().ways_apart(bench.assembly).unwrap();
        assert_eq!((ways.len(), ways[&bench.board_instance]), (2, [0.0; 3]));
        let [x, y, z] = ways[&bench.lid_instance].map(|along| (along * 1e3).round() / 1e3);
        assert_eq!([x, y], [0.0; 2]);
        z
    };
    let bench = Bench::apart(sample(Some(RESISTOR), None));
    let held = bench.rig.kernel.hold_next_shape();
    bench.put_together();
    held.wait();
    let over_the_pins = 1.6 + 1.0 - 1.8 + 2.5;
    assert_eq!(way_of_lid(&bench), over_the_pins, "the box of the pins is the highest while the resistors load");
    held.release();
    wait_until(|| bench.boxes().len() == 1);
    let over_a_shape = 1.6 + 0.05 + 10.0 - 1.8 + 2.5;
    assert_eq!(way_of_lid(&bench), over_a_shape, "a cube of 10 mm, which begins 0.05 mm above the plate");

    let missing = Bench::apart(sample(Some("Nowhere.3dshapes/Gone.step"), None));
    missing.put_together();
    assert_eq!(way_of_lid(&missing), over_the_pins);
    let to_the_side = |instance, z| {
        let placement = Transform { translation: [200.0, 0.0, z], ..Transform::IDENTITY };
        Command::PlaceInstance { assembly: missing.assembly, instance, placement, grounded: true }
    };
    let moved = [to_the_side(missing.lid_instance, 1.8), to_the_side(missing.board_instance, 0.0)];
    missing.rig.user(moved.to_vec()).unwrap();
    assert_eq!(way_of_lid(&missing), over_the_pins, "the boxes go along with their board");
}

#[test]
fn a_restarted_worker_gets_plate_boxes_and_shapes_again() {
    let bench = Bench::apart(sample(Some(RESISTOR), None));
    bench.put_together();
    let found = bench.hits();
    assert_eq!(found.len(), 2);
    bench.rig.kernel.restart();
    assert_eq!(bench.hits(), found);
    bench.rig.kernel.restart();
    assert_eq!(bench.export(ExportFormat::Step).0.len(), 4);
}

#[test]
fn the_project_keeps_copies_of_the_shapes_and_needs_no_kicad() {
    let bench = Bench::apart(sample(Some(RESISTOR), Some("Nowhere.3dshapes/Gone.step")));
    let copies = bench.rig.repository.imports();
    assert_eq!(copies.len(), 1);
    assert_eq!(bench.footprint("R_0603").models[0].copy.as_ref(), Some(&copies[0]));
    assert_eq!(bench.footprint("Pins_1x02").models[0].copy, None);
    bench.put_together();
    let found = bench.hits();
    assert_eq!(found.len(), 2);
    let gone = &bench.boxes()[0];
    assert!(gone.0 == "J1" && gone.1.contains("Nowhere.3dshapes/Gone.step"), "{gone:?}");
    bench.rig.session.save().unwrap();

    let Bench { rig, lid, board, assembly, lid_instance, board_instance } = bench;
    let repository = rig.repository.clone();
    drop(rig);
    let rig = Rig::reopen(HostMode::App, repository).unwrap();
    let bench = Bench { rig, lid, board, assembly, lid_instance, board_instance };
    assert_eq!(bench.hits(), found);
}

#[test]
fn a_refused_change_leaves_no_copy_of_a_shape_behind() {
    let rig = Rig::app();
    rig.library.add_shape(RESISTOR, b"a resistor");
    let (sample, _) = sample(Some(RESISTOR), None);
    let add = Command::AddFootprint { footprint: sample.footprint("R_0603").clone() };
    let nobody = Command::DeleteBoard { board: BoardId::new() };
    assert_eq!(code(rig.user(vec![add.clone(), nobody])), ErrorCode::NotFound);
    assert_eq!(rig.repository.imports(), [] as [String; 0]);
    rig.user(vec![add]).unwrap();
    assert_eq!(rig.repository.imports().len(), 1);
}

#[test]
fn t_draw_07_a_sheet_shows_the_plate_and_the_boxes_of_its_components() {
    let bench = Bench::apart(sample(Some(RESISTOR), None));
    bench.put_together();
    let (drawing, view) = (DrawingId::new(), ViewId::new());
    let kind =
        ViewKind::Base { model: ModelRef::Assembly(bench.assembly), direction: ViewDirection::Front, exploded: 0.0 };
    let commands = vec![
        Command::AddDrawing { id: drawing, name: "Lamp".into(), sheet: Sheet::default() },
        Command::AddView { drawing, view: DrawingView { id: view, ..DrawingView::new(kind, [150.0, 150.0]) } },
    ];
    bench.rig.user(commands).unwrap();
    let sheet = bench.rig.session.view().render_drawing(drawing).unwrap();
    let ViewOutcome::Drawn { visible, .. } = &sheet.views[0].outcome else { panic!("{sheet:?}") };
    assert_eq!(visible.len(), 5, "the lid, the plate, a box around each resistor's shape and one for the pins");
}

#[test]
fn a_board_without_an_outline_has_no_body_and_says_so() {
    let bench = Bench::new();
    let instance = bench.board_instance;
    let outline = |outline| bench.edit(BoardEdit::SetOutline { outline });
    outline(BoardOutline::None);
    let snapshot = bench.rig.session.snapshot();
    let reason = snapshot.assemblies[&bench.assembly].without_body[&instance].clone();
    assert!(!reason.is_empty());
    assert_eq!(bench.compare().without_body, [(instance, reason)].into());
    assert_eq!(bench.rig.session.view().assembly_scene(bench.assembly).unwrap().len(), 1, "only the lid");
    assert_eq!(code(bench.rig.session.view().topology(bench.board)), ErrorCode::InvalidArgs);
    let edge = Shape::Rectangle { from: Point::ORIGIN, to: Point::um(40_000, 30_000) };
    outline(BoardOutline::Own { shapes: vec![edge] });
    assert_eq!(bench.compare().without_body, [].into());
    let plate = &bench.rig.session.view().topology(bench.board).unwrap().bodies[0];
    assert_eq!((plate.bounds_max, plate.faces.len()), ([40.0, 30.0, 1.6], 8), "six sides and two holes");
}

/// Tells of the resistors that a similar part stands in for them, and that nobody knows how high they are.
fn put_similar(bench: &Bench) {
    let footprint = bench.footprint("R_0603");
    let origin = Some(ShapeOrigin::Similar { instead_of: "Resistor_SMD.3dshapes/Gone.step".into() });
    let shape = ComponentModel { origin, ..footprint.models[0].clone() };
    let height = FootprintEdit::SetHeight { height: None };
    let edits = vec![FootprintEdit::RemoveShape { index: 0 }, FootprintEdit::AddShape { shape }, height];
    bench.rig.user(vec![Command::EditFootprint { footprint: footprint.id, edits }]).unwrap();
}

#[test]
fn t_session_102_a_similar_shape_is_compared_and_its_height_is_not_certain() {
    const STANDS_IN: &str = "the 3D shape of a similar part stands in for it";
    let bench = Bench::apart(sample(Some(RESISTOR), None));
    bench.put_together();
    let hits = bench.hits();
    assert!(!hits.is_empty() && bench.compare().uncertain_heights.is_empty());

    put_similar(&bench);
    let resistors = |reason: &str| owned(&[("R1", reason), ("R2", reason)]);
    let report = bench.compare();
    assert_eq!((bench.hits(), named(&report.uncertain_heights)), (hits, resistors(STANDS_IN)));
    assert_eq!((report.boxes.len(), report.unknown_heights.len()), (0, 1));
    let found = &report.uncertain_heights[0];
    let height = found.usual_height.unwrap();
    assert_eq!((found.is_similar, found.is_height_known, found.is_loading), (true, false, false));

    bench.hold_lid_at(100.0);
    assert_eq!((bench.hits().len(), named(&bench.compare().uncertain_heights)), (0, resistors(STANDS_IN)));

    bench.set_height("R_0603", height.nm() / 1_000 + 2_000);
    let reason = format!("{STANDS_IN}, which is {:.2} mm high", height.mm());
    assert_eq!(named(&bench.compare().uncertain_heights), resistors(&reason));
    bench.set_height("R_0603", height.nm() / 1_000);
    assert_eq!(bench.compare().uncertain_heights, []);
}
