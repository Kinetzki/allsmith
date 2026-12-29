//! Boards that look as they are made, wherever they are shown, while everything else works with them as before (D101).

use std::{
    collections::BTreeSet,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use allsmith_board_surface::colors;
use allsmith_doc_model::{
    AssemblyId, Command, DrawingId, DrawingView, Instance, InstanceId, Member, ModelRef, Transform, ViewDirection,
    ViewId, ViewKind,
};
use allsmith_electronics_model::{
    BoardDrawing, BoardEdit, BoardId, ComponentModel, CopperLayer, Layer, LayerDrawing, Length, MarkId, Point, Shape,
    Side,
    testing::{large, track},
};
use allsmith_mesh_data::{SceneBody, SceneShape};
use allsmith_session::{Actor, ExportFormat, ExportRequest, ExportTarget, testing::samples::electronics};

use crate::{board_bodies::sample, common::Rig};

const RESISTOR: &str = "Resistors.3dshapes/R_0603.step";

/// The limits hold for the program that people get. Without its optimizations, the same work takes far longer.
const ALLOWANCE: u32 = if cfg!(debug_assertions) { 5 } else { 1 };

/// The board "Main" with two resistors and the pins J1, below a lid.
struct Bench {
    rig: Rig,
    board: BoardId,
    assembly: AssemblyId,
    /// Where the board stands.
    place: InstanceId,
}

fn at(z: f64) -> Transform {
    Transform { translation: [0.0, 0.0, z], ..Transform::IDENTITY }
}

/// What the plate of this board looks like in a scene.
fn plate(board: BoardId, scene: &[SceneBody]) -> Arc<SceneShape> {
    let name = format!("{board}:0");
    Arc::clone(&scene.iter().find(|body| body.id.ends_with(&name)).expect("the scene has the board").shape)
}

fn colors_of(shape: &SceneShape) -> BTreeSet<[u8; 3]> {
    shape.colors().iter().map(|run| run.color).collect()
}

impl Bench {
    fn new() -> Self {
        let (sample, board) = sample(None, None);
        let (rig, id, assembly, place) = (Rig::app(), board.id, AssemblyId::new(), InstanceId::new());
        let lid = rig.add_box("Lid", [50.0, 30.0, 2.0]);
        rig.user(electronics(&sample, board)).unwrap();
        let put = |id, name: &str, member, z| {
            let instance = Instance { id, name: name.into(), member, grounded: true, placement: at(z) };
            Command::AddInstance { assembly, instance }
        };
        let commands = vec![
            Command::AddAssembly { id: assembly, name: "Lamp".into() },
            put(place, "Lamp board", Member::Board(id), 0.0),
            put(InstanceId::new(), "Lid", Member::Part(lid.part), 1.8),
        ];
        rig.user(commands).unwrap();
        Self { rig, board: id, assembly, place }
    }

    fn alone(&self) -> Arc<SceneShape> {
        plate(self.board, &self.rig.session.view().board_scene(self.board).unwrap().unwrap())
    }

    fn in_assembly(&self) -> Arc<SceneShape> {
        plate(self.board, &self.rig.session.view().assembly_scene(self.assembly).unwrap())
    }

    fn edit(&self, edit: BoardEdit) {
        self.rig.user(vec![Command::EditBoard { board: self.board, edits: vec![edit] }]).unwrap();
    }

    fn lay_track(&self) {
        let points = [Point::um(5_000, 25_000), Point::um(20_000, 25_000)];
        let tracks = track("X", CopperLayer::FRONT, &points).into_iter().map(Arc::unwrap_or_clone).collect();
        self.edit(BoardEdit::Lay { tracks, vias: Vec::new() });
    }

    fn export(&self, format: ExportFormat) -> Vec<u8> {
        let (actor, target) = (Actor::User, ExportTarget::Model(ModelRef::Assembly(self.assembly)));
        let (path, overwrite, despite_problems) = ("lamp".into(), true, false);
        self.rig.session.export(ExportRequest { actor, target, format, path, overwrite, despite_problems }).unwrap();
        self.rig.repository.export("lamp").unwrap()
    }
}

#[test]
fn t_session_76_every_scene_shows_the_same_painted_plate() {
    let bench = Bench::new();
    let alone = bench.alone();
    let seen = colors_of(&alone);
    for color in [colors::GREEN, colors::BARE_COPPER, colors::PRINTING, colors::BOARD] {
        assert!(seen.contains(&color), "{color:?} is not among {seen:?}");
    }
    let view = bench.rig.session.view();
    let apart = |share| plate(bench.board, &view.exploded_scene(bench.assembly, share).unwrap());
    let loaded = plate(bench.board, &view.loaded_board_scene(bench.board).unwrap());
    for other in [bench.in_assembly(), apart(0.0), apart(1.0), loaded] {
        assert!(Arc::ptr_eq(&alone, &other));
    }
}

#[test]
fn t_session_76_a_plate_is_painted_once_for_all_who_ask_at_the_same_time() {
    let bench = Bench::new();
    let plates: Vec<_> = thread::scope(|scope| {
        let ask = |who| if who % 2 == 0 { bench.alone() } else { bench.in_assembly() };
        let asked: Vec<_> = (0..4).map(|who| scope.spawn(move || ask(who))).collect();
        asked.into_iter().map(|asked| asked.join().unwrap()).collect()
    });
    assert!(plates.iter().all(|plate| Arc::ptr_eq(plate, &plates[0])));
}

#[test]
fn t_session_76_a_plate_is_painted_again_only_when_its_board_has_changed() {
    let bench = Bench::new();
    let before = bench.alone();
    bench.rig.add_box("Foot", [5.0; 3]);
    let (assembly, instance) = (bench.assembly, bench.place);
    bench.rig.user(vec![Command::PlaceInstance { assembly, instance, placement: at(-1.0), grounded: true }]).unwrap();
    assert!(Arc::ptr_eq(&bench.in_assembly(), &before));

    assert!(!colors_of(&before).contains(&colors::GREEN_ON_COPPER));
    bench.lay_track();
    let with_track = bench.in_assembly();
    assert!(colors_of(&with_track).contains(&colors::GREEN_ON_COPPER));
    assert!(Arc::ptr_eq(&bench.alone(), &with_track));
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.alone().key(), before.key());
}

#[test]
fn t_session_76_a_board_with_too_much_on_it_stays_plain() {
    // Each of them crosses all others.
    const LINES: i64 = 2_100;
    let bench = Bench::new();
    let line = |index: i64| {
        let points = vec![Point::um(5_000 + 10 * index, 2_000), Point::um(26_000 - 10 * index, 28_000)];
        let (layer, width) = (Layer::Print(Side::Front), Length::from_um(100));
        let drawing = LayerDrawing { layer, shape: Shape::Lines { points }, width, filled: false };
        BoardDrawing { id: MarkId::new(), drawing, net: None }
    };
    let drawings = (0..LINES).map(line).collect();
    bench.edit(BoardEdit::Draw { areas: vec![], texts: vec![], drawings, loose: vec![] });
    let plate = bench.alone();
    let plain = [colors::GREEN, colors::BARE_COPPER, colors::BOARD];
    assert_eq!((colors_of(&plate), plate.colors().len()), (plain.into(), plate.mesh().faces.len()));
}

#[test]
fn t_session_77_everything_but_the_picture_is_as_without_paint() {
    let bench = Bench::new();
    let (assembly, drawing) = (bench.assembly, DrawingId::new());
    let kind =
        ViewKind::Base { model: ModelRef::Assembly(assembly), direction: ViewDirection::Isometric, exploded: 0.0 };
    let view = DrawingView { id: ViewId::new(), name: "Lamp".into(), position: [150.0, 150.0], kind };
    let sheet = Command::AddDrawing { id: drawing, name: "Lamp".into(), sheet: Default::default() };
    bench.rig.user(vec![sheet, Command::AddView { drawing, view }]).unwrap();
    let others = || {
        let view = bench.rig.session.view();
        let (hits, bill) = (view.interference(assembly).unwrap(), view.bill_of_materials(assembly).unwrap());
        let (sheet, ways) = (view.render_drawing(drawing).unwrap(), view.ways_apart(assembly).unwrap());
        let topology = view.topology(bench.board).unwrap();
        let files = [ExportFormat::Step, ExportFormat::Stl].map(|format| bench.export(format));
        (format!("{hits:?} {bill:?} {sheet:?} {ways:?} {topology:?}"), files)
    };
    let before = others();
    let plate = bench.in_assembly();
    assert!(colors_of(&plate).contains(&colors::PRINTING), "it is painted");
    assert_eq!(others(), before);
}

#[test]
#[ignore = "slow"]
fn t_session_78_a_large_board_is_seen_within_a_second() {
    let mut sample = large::circuit();
    for footprint in &mut sample.footprints {
        let model = ComponentModel {
            file: RESISTOR.into(),
            copy: None,
            offset: [Length::ZERO; 3],
            rotation: Default::default(),
            scale: [allsmith_electronics_model::Ratio::ONE; 3],
        };
        Arc::make_mut(footprint).models = vec![model];
    }
    let rig = Rig::app();
    rig.library.add_shape(RESISTOR, RESISTOR.as_bytes());
    let board = large::board(&sample);
    let id = board.id;
    rig.user(electronics(&sample, board)).unwrap();
    let held = rig.kernel.hold_next_shape();
    let look = || {
        let started = Instant::now();
        let scene = rig.session.view().board_scene(id).unwrap().unwrap();
        let elapsed = started.elapsed();
        assert_eq!(scene.len(), 1 + large::COMPONENTS);
        assert!(colors_of(&plate(id, &scene)).contains(&colors::GREEN_ON_COPPER), "it is painted");
        elapsed
    };
    let first = look();
    held.wait();
    let edits = vec![BoardEdit::Lay { tracks: vec![large::piece(large::TRACKS)], vias: Vec::new() }];
    rig.user(vec![Command::EditBoard { board: id, edits }]).unwrap();
    let next = look();
    println!("seen after {first:?}, and after a change within {next:?}");
    assert!(first.max(next) < Duration::from_secs(1) * ALLOWANCE, "{first:?}, {next:?}");
    held.release();
}
