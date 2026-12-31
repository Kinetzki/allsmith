//! T-SESSION-95: a STEP file becomes a 3D shape of a footprint. T-SESSION-101: KiCad gets it with the project.

use std::{path::Path, sync::Arc, thread};

use allsmith_doc_model::Command;
use allsmith_electronics_model::{
    BoardId, ComponentModel, Footprint, FootprintEdit, Length, ShapeOrigin, ShapePlace, testing::Sample,
};
use allsmith_project_store::ProjectRepository as _;
use allsmith_session::{
    Actor, ChangedItem, ErrorCode, ExportFormat, ExportRequest, ExportTarget, PlacedShape, SessionError, ShapeRequest,
    testing::samples::electronics,
};

use crate::common::{Rig, code, wait_until};

pub const SWITCH: &str = "switch.step";
const SOCKET: &str = "socket.step";
/// Where components stand: on a plate of 1.6 mm, above the gap that KiCad leaves.
const ON_THE_BOARD: f32 = 1.6 + 0.05;

/// A board with R1, R2 and R3 on it, whose footprint names these 3D shapes of the library. Whatever is in a file, the
/// kernel that is played makes a cube of 10 mm of it, with a corner at the origin.
pub struct Bench {
    pub rig: Rig,
    pub board: BoardId,
}

impl Bench {
    pub fn new(own_shape: Option<&str>) -> Self {
        Self::on(Rig::app(), own_shape.as_slice())
    }

    pub fn on(rig: Rig, own_shapes: &[&str]) -> Self {
        let mut sample = Sample::new().with("R", &["R1", "R2", "R3"]);
        for footprint in &mut sample.footprints {
            Arc::make_mut(footprint).models = own_shapes.iter().copied().map(ComponentModel::new).collect();
        }
        for file in [SWITCH, SOCKET] {
            rig.repository.add_external(file, file);
        }
        let board = sample.board();
        let id = board.id;
        rig.user(electronics(&sample, board)).unwrap();
        Self { rig, board: id }
    }

    pub fn footprint(&self, name: &str) -> Arc<Footprint> {
        let project = Arc::clone(&self.rig.session.snapshot().project);
        project.footprints.iter().find(|footprint| footprint.name == name).unwrap().clone()
    }

    pub fn request(&self, footprint: &str, file: &str) -> ShapeRequest {
        ShapeRequest {
            actor: Actor::User,
            base_revision: None,
            footprint: self.footprint(footprint).id,
            path: file.into(),
            source: "https://example.org/switch".into(),
            license: "CC0".into(),
        }
    }

    pub fn add(&self, footprint: &str, file: &str) -> Result<PlacedShape, SessionError> {
        self.rig.session.add_shape(self.request(footprint, file))
    }

    /// Saves a project for KiCad, and gives what it lists about 3D shapes.
    fn save_for_kicad(&self, target: ExportTarget, folder: &str, overwrite: bool) -> Vec<String> {
        let (actor, path) = (Actor::User, folder.into());
        let request =
            ExportRequest { actor, target, format: ExportFormat::Kicad, path, overwrite, despite_problems: false };
        let exported = self.rig.session.export(request).unwrap();
        assert_eq!(exported.path, Path::new(folder));
        let lost = exported.left_out.into_iter().filter(|lost| lost.what.contains("3D"));
        lost.map(|lost| format!("{}: {}", lost.file, lost.what)).collect()
    }

    /// Everything that a refused shape must leave alone, the folder of the project included.
    pub fn traces(&self) -> String {
        let Rig { repository, .. } = &self.rig;
        format!("{} {:?} {:?}", self.rig.fingerprint(), repository.imports(), repository.prepared_shapes())
    }

    /// Where the origin of each cube is that is seen on the board.
    pub fn cubes(&self) -> Vec<[f32; 3]> {
        let scene = self.rig.session.view().board_scene(self.board).unwrap().unwrap();
        let is_cube = |positions: &[f32]| positions.iter().copied().fold(0.0, f32::max) == 10.0;
        let cubes = scene.iter().skip(1).filter(|body| is_cube(&body.shape.mesh().positions));
        cubes.map(|body| [12, 13, 14].map(|index| body.transform[index])).collect()
    }

    /// Where the origin of a shape with this place is on R1, R2 and R3.
    pub fn on_each(&self, place: &ShapePlace) -> Vec<[f32; 3]> {
        let board = Arc::clone(&self.rig.session.snapshot().project.boards[0]);
        let [x, y, z] = place.offset.map(|along| along.mm() as f32);
        let at = board.placements.iter().map(|placement| placement.at.mm().map(|along| along as f32));
        at.map(|[right, back]| [right + x, back + y, ON_THE_BOARD + z]).collect()
    }
}

#[test]
fn t_session_95_every_component_with_the_footprint_shows_the_new_shape() {
    // KiCad names a shape for nearly every footprint and has only half of them (A641).
    for own_shape in [None, Some("Nowhere.3dshapes/Gone.step")] {
        let bench = Bench::new(own_shape);
        let (session, repository, kernel) = (&bench.rig.session, &bench.rig.repository, &bench.rig.kernel);
        wait_until(|| session.view().boxes_on_board(bench.board).unwrap().iter().all(|boxed| !boxed.is_loading));
        assert_eq!(bench.cubes().len(), 0);
        let (before, calls) = (session.snapshot(), kernel.calls());

        let PlacedShape { outcome, index, places } = bench.add("R_0603", SWITCH).unwrap();
        assert_eq!([outcome.revision, bench.rig.revision()], [before.revision + 1; 2]);
        assert!(outcome.changed.contains(&ChangedItem::Board(bench.board)), "{:?}", outcome.changed);
        assert_eq!(session.snapshot().undo.as_ref().unwrap().label, "Add 3D shape");
        let copies = repository.imports();
        assert_eq!((copies.len(), repository.prepared_shapes().len()), (1, 1));

        let models = bench.footprint("R_0603").models.clone();
        let own_shapes = usize::from(own_shape.is_some());
        assert_eq!((models.len(), index), (own_shapes + 1, own_shapes));
        let origin = ShapeOrigin::File { source: "https://example.org/switch".into(), license: "CC0".into() };
        let added =
            ComponentModel { copy: Some(copies[0].clone()), origin: Some(origin), ..ComponentModel::new(SWITCH) };
        assert_eq!(models[index], added.placed(&places[0]));

        // The middle of the cube comes to that of the footprint.
        let offset = [Length::from_um(-5_000), Length::from_um(-5_000), Length::ZERO];
        assert_eq!(places[0], ShapePlace { offset, ..ShapePlace::default() });
        assert!((2..=6).contains(&places.len()), "{} places", places.len());
        let cubes = bench.cubes();
        assert_eq!((cubes.len(), &cubes), (3, &bench.on_each(&places[0])));

        session.undo(Actor::User, None).unwrap();
        assert_eq!((&session.snapshot().project, bench.cubes().len()), (&before.project, 0));
        session.redo(Actor::User, None).unwrap();
        assert_eq!((&bench.footprint("R_0603").models, bench.cubes()), (&models, cubes));
        assert_eq!(kernel.calls(), calls + 1, "the file is read once");
    }
}

#[test]
fn t_session_95_a_second_shape_stands_beside_the_first() {
    let bench = Bench::new(None);
    let added = [SWITCH, SOCKET].map(|file| bench.add("R_0603", file).unwrap().index);
    assert_eq!(added, [0, 1]);
    let files: Vec<_> = bench.footprint("R_0603").models.iter().map(|model| model.file.clone()).collect();
    assert_eq!(files, [SWITCH, SOCKET]);
    assert_eq!((bench.cubes().len(), bench.rig.repository.imports().len()), (6, 2));
}

#[test]
fn t_session_95_the_same_file_is_copied_and_read_once() {
    let bench = Bench::new(None);
    bench.add("R_0603", SWITCH).unwrap();
    let calls = bench.rig.kernel.calls();
    bench.add("Pins_1x02", SWITCH).unwrap();
    assert_eq!((bench.rig.repository.imports().len(), bench.rig.kernel.calls()), (1, calls));
    let [resistor, pins] = ["R_0603", "Pins_1x02"].map(|name| bench.footprint(name).models[0].copy.clone());
    assert!(resistor.is_some() && resistor == pins, "{resistor:?} and {pins:?}");
}

#[test]
fn t_session_101_shapes_from_files_lie_beside_the_board_of_kicad() {
    let bench = Bench::new(Some("Resistor_SMD.3dshapes/R_0603.step"));
    let written = |file: &str| bench.rig.repository.export(file);
    let board = ExportTarget::Board(bench.board);
    assert_eq!(bench.save_for_kicad(board, "Before", false), [""; 0]);
    assert!(written("Before/Before.kicad_pcb").is_some());
    assert_eq!(written("Before/Before.3dshapes/switch.step"), None);

    bench.add("R_0603", SWITCH).unwrap();
    bench.add("Pins_1x02", SOCKET).unwrap();
    let circuit = ExportTarget::Circuit(bench.rig.session.snapshot().project.circuits[0].id);
    for (target, folder, overwrite) in [(board, "Board", false), (board, "Board", true), (circuit, "Circuit", false)] {
        assert_eq!(bench.save_for_kicad(target, folder, overwrite), [""; 0]);
        for file in [SWITCH, SOCKET] {
            assert_eq!(written(&format!("{folder}/{folder}.3dshapes/{file}")).as_deref(), Some(file.as_bytes()));
        }
        let board = String::from_utf8(written(&format!("{folder}/{folder}.kicad_pcb")).unwrap()).unwrap();
        assert_eq!(board.matches(&format!("${{KIPRJMOD}}/{folder}.3dshapes/{SWITCH}")).count(), 3, "R1, R2 and R3");
    }
}

#[test]
fn t_session_101_a_shape_whose_copy_is_gone_is_listed() {
    let bench = Bench::new(None);
    bench.add("R_0603", SWITCH).unwrap();
    bench.rig.repository.remove_import(&bench.rig.repository.imports()[0]).unwrap();
    let lost = bench.save_for_kicad(ExportTarget::Board(bench.board), "Board", false);
    assert_eq!(lost, ["Board.3dshapes/switch.step: 3D shapes whose files cannot be read"]);
    assert!(bench.rig.repository.export("Board/Board.kicad_pcb").is_some());
}

#[test]
fn t_session_95_nobody_waits_while_a_file_is_read() {
    let bench = Bench::new(None);
    let set_height = |height| {
        let edits = vec![FootprintEdit::SetHeight { height: Some(Length::from_um(height)) }];
        bench.rig.user(vec![Command::EditFootprint { footprint: bench.footprint("R_0603").id, edits }]).unwrap();
    };
    let while_reading = |request: ShapeRequest, height| {
        let held = bench.rig.kernel.hold_next_shape();
        thread::scope(|scope| {
            let adding = scope.spawn(|| bench.rig.session.add_shape(request));
            held.wait();
            set_height(height);
            held.release();
            adding.join().unwrap()
        })
    };

    let before = bench.rig.revision();
    let added = while_reading(bench.request("R_0603", SWITCH), 700).unwrap();
    assert_eq!(added.outcome.revision, before + 2);
    let footprint = bench.footprint("R_0603");
    assert_eq!((footprint.height, footprint.models.len()), (Some(Length::from_um(700)), 1));

    // An agent knows nothing of the change, so it has to look first (D20).
    let from_agent =
        ShapeRequest { actor: Actor::Agent, base_revision: bench.rig.base(), ..bench.request("R_0603", SOCKET) };
    assert_eq!(code(while_reading(from_agent, 800)), ErrorCode::StaleRevision);
    assert_eq!((bench.footprint("R_0603").models.len(), bench.rig.repository.imports().len()), (1, 1));
}
