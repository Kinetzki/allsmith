//! Circuits and boards in a project.

use std::sync::Arc;

use allsmith_doc_model::{Command, files::to_files};
use allsmith_electronics_model::{
    Board, BoardEdit, BoardId, BoardOutline, Circuit, CircuitId, CopperLayer, LayerSet, LibraryRef, Page, PageId,
    Placement, Point, Shape, testing::track,
};
use allsmith_electronics_state::Outline;
use allsmith_session::{
    Actor, BoardView, ChangeOutcome, ChangedItem, CircuitStep, DraftRequest, ErrorCode, ExportFormat, ExportRequest,
    ExportTarget, HostMode, NewComponent, PinName, SceneRequest, SessionError,
};

use crate::common::{Rig, code};

fn resistors(references: &[&str]) -> CircuitStep {
    let resistor = |reference: &&str| NewComponent {
        symbol: LibraryRef::new("Device", "R"),
        reference: Some((*reference).to_owned()),
        value: None,
        footprint: Some(LibraryRef::new("Samples", "R_0603")),
        unit: 1,
        page: None,
        at: None,
        turn: Default::default(),
        mirrored: false,
    };
    CircuitStep::AddComponents { components: references.iter().map(resistor).collect() }
}

fn connect(net: &str, pins: &[&str]) -> CircuitStep {
    CircuitStep::Connect { net: net.into(), pins: pins.iter().map(|pin| PinName((*pin).to_owned())).collect() }
}

struct Electronics {
    rig: Rig,
    circuit: CircuitId,
    page: PageId,
}

impl Electronics {
    fn new() -> Self {
        Self::on(Rig::app())
    }

    fn on(rig: Rig) -> Self {
        let (circuit, page) = (CircuitId::new(), PageId::new());
        let pages = vec![Arc::new(Page::new(page, "Page 1"))];
        let new = Circuit::new(circuit, "Divider", pages);
        rig.user(vec![Command::AddCircuit { circuit: Arc::new(new) }]).unwrap();
        Self { rig, circuit, page }
    }

    fn draft(&self, steps: Vec<CircuitStep>) -> Result<ChangeOutcome, SessionError> {
        let request =
            DraftRequest { actor: Actor::User, base_revision: None, circuit: self.circuit, steps, label: None };
        self.rig.session.draft(request)
    }

    /// 50 by 30 mm, with the components in a row and a track between the first two.
    fn add_board(&self) -> BoardId {
        let id = BoardId::new();
        let outline = Shape::Rectangle { from: Point::ORIGIN, to: Point::um(50_000, 30_000) };
        let mut board = Board::new(id, "Divider", Some(self.circuit));
        board.outline = BoardOutline::Own { shapes: vec![outline] };
        let circuit = self.rig.session.view().circuit(self.circuit).unwrap();
        let places = circuit.circuit.components.iter().zip(1..).map(|(component, column)| Placement {
            component: component.id,
            at: Point::um(10_000 * column, 15_000),
            angle: Default::default(),
            side: Default::default(),
            locked: false,
            reference_text: None,
            value_text: None,
        });
        board.placements = places.map(Arc::new).collect();
        board.tracks = track("MID", CopperLayer::FRONT, &[Point::um(10_825, 15_000), Point::um(19_175, 15_000)]);
        self.rig.user(vec![Command::AddBoard { board: Arc::new(board) }]).unwrap();
        id
    }
}

#[test]
fn t_session_27_a_library_part_is_copied_once_and_stays_as_it_was() {
    let electronics = Electronics::new();
    electronics.draft(vec![resistors(&["R1"])]).unwrap();
    let (project, name) = (electronics.rig.session.snapshot().project.clone(), LibraryRef::new("Device", "R"));
    let [copy] = &project.symbols[..] else { panic!("{:?}", project.symbols) };
    assert_eq!(copy.source.as_ref(), Some(&name));

    electronics.draft(vec![resistors(&["R2"])]).unwrap();
    let after = electronics.rig.session.snapshot().project.clone();
    assert_eq!((&after.symbols, &after.footprints), (&project.symbols, &project.footprints), "one copy serves both");

    let changed = allsmith_electronics_model::Symbol { description: "A newer resistor".into(), ..(**copy).clone() };
    electronics.rig.library.replace_symbol(changed);
    let circuit = electronics.rig.session.view().circuit(electronics.circuit).unwrap();
    assert!(circuit.symbols.values().all(|symbol| symbol == copy), "the project does not follow the library");
    electronics.rig.session.save().unwrap();
    let reopened = Rig::reopen(HostMode::App, electronics.rig.repository.clone()).unwrap();
    assert_eq!(reopened.session.snapshot().project.symbols, project.symbols);
}

#[test]
fn t_seam_30_the_state_of_circuit_and_board_belongs_to_the_change() {
    let electronics = Electronics::new();
    let session = &electronics.rig.session;
    electronics.draft(vec![resistors(&["R1", "R2"]), connect("MID", &["R1.2", "R2.1"])]).unwrap();
    let circuit = session.view().circuit(electronics.circuit).unwrap();
    assert_eq!(circuit.netlist.net(&"MID".into()).unwrap().pins.len(), 2);

    let board = electronics.add_board();
    let state = session.view().board(board).unwrap();
    assert!(matches!(state.outline, Outline::Closed { .. }));
    assert_eq!((state.footprints.len(), state.open_connections.len()), (2, 0));

    let before = session.snapshot();
    let outcome = electronics.draft(vec![resistors(&["R3"]), connect("MID", &["R3.1"])]).unwrap();
    assert_eq!(outcome.revision, before.revision + 1);
    let changed = [ChangedItem::Circuit(electronics.circuit), ChangedItem::Board(board)];
    assert_eq!(outcome.changed, changed, "the new resistor also lies on the board, which its owner did not touch");
    let state = session.view().board(board).unwrap();
    assert_eq!((state.footprints.len(), state.open_connections.len()), (3, 1));
    assert!(!state.footprints.last().unwrap().is_placed);

    session.undo(Actor::User, None).unwrap();
    assert_eq!(session.snapshot().project, before.project, "one step takes both back");
    let state = session.view().board(board).unwrap();
    assert_eq!((state.footprints.len(), state.open_connections.len()), (2, 0));
}

#[test]
fn t_seam_30_a_draft_that_changes_nothing_or_fails_leaves_no_trace() {
    let electronics = Electronics::new();
    electronics.draft(vec![resistors(&["R1", "R2"]), connect("MID", &["R1.2", "R2.1"])]).unwrap();
    let before = electronics.rig.fingerprint();
    let again = electronics.draft(vec![connect("MID", &["R1.2", "R2.1"])]).unwrap();
    assert_eq!((again.revision, again.changed), (electronics.rig.revision(), vec![]));
    assert_eq!(electronics.rig.fingerprint(), before);

    let unknown = NewComponent { symbol: LibraryRef::new("Device", "Nothing"), ..new_component("R9") };
    let cases = [
        ("no such library part", vec![CircuitStep::AddComponents { components: vec![unknown] }], ErrorCode::NotFound),
        ("a reference twice", vec![resistors(&["R3"]), resistors(&["R1"])], ErrorCode::ReferenceTaken),
        ("no such component", vec![resistors(&["R3"]), connect("MID", &["R7.1"])], ErrorCode::NotFound),
    ];
    for (name, steps, expected) in cases {
        assert_eq!(code(electronics.draft(steps)), expected, "{name}");
        assert_eq!(electronics.rig.fingerprint(), before, "{name}");
    }
}

fn new_component(reference: &str) -> NewComponent {
    let CircuitStep::AddComponents { mut components } = resistors(&[reference]) else { unreachable!() };
    components.remove(0)
}

#[test]
fn an_agents_draft_needs_the_revision_it_read() {
    let electronics = Electronics::new();
    let stale = electronics.rig.revision();
    electronics.draft(vec![resistors(&["R1"])]).unwrap();
    let draft = |base_revision| {
        let (circuit, steps) = (electronics.circuit, vec![resistors(&["R2"])]);
        electronics.rig.session.draft(DraftRequest { actor: Actor::Agent, base_revision, circuit, steps, label: None })
    };
    assert_eq!(code(draft(None)), ErrorCode::InvalidArgs);
    assert_eq!(code(draft(Some(stale))), ErrorCode::StaleRevision);
    draft(electronics.rig.base()).unwrap();
}

#[test]
fn t_seam_32_pages_and_boards_come_as_scenes_of_the_current_revision() {
    let electronics = Electronics::new();
    let session = &electronics.rig.session;
    let page = SceneRequest::Page { circuit: electronics.circuit, page: electronics.page };
    let empty = session.view().scene(&page).unwrap();
    electronics.draft(vec![resistors(&["R1", "R2"]), connect("MID", &["R1.2", "R2.1"])]).unwrap();
    let filled = session.view().scene(&page).unwrap();
    assert!(filled.pieces.len() > empty.pieces.len());

    let board = electronics.add_board();
    let layers = LayerSet::from_names(["*.Cu", "Edge.Cuts"]).unwrap();
    let of_board = SceneRequest::Board { board, view: BoardView { layers, top: None, open_connections: true } };
    let before = session.view().scene(&of_board).unwrap();
    let more = track("MID", CopperLayer::BACK, &[Point::um(5_000, 5_000), Point::um(9_000, 5_000)]);
    let tracks = more.into_iter().map(Arc::unwrap_or_clone).collect();
    let edits = vec![BoardEdit::Lay { tracks, vias: Vec::new() }];
    electronics.rig.user(vec![Command::EditBoard { board, edits }]).unwrap();
    let after = session.view().scene(&of_board).unwrap();
    let marks = |scene: &allsmith_flat_scene::FlatScene| -> Vec<_> {
        scene.pieces.iter().map(|piece| (piece.name.clone(), piece.mark)).collect()
    };
    let (before, after) = (marks(&before), marks(&after));
    assert_ne!(before, after);
    assert!(before.iter().any(|piece| after.contains(piece)), "what did not change need not be sent again");

    let unknown = SceneRequest::Page { circuit: electronics.circuit, page: PageId::new() };
    assert_eq!(code(session.view().scene(&unknown)), ErrorCode::NotFound);
}

fn export_to_make(rig: &Rig, board: BoardId, format: ExportFormat, path: &str) -> Result<(), SessionError> {
    let (actor, target, path) = (Actor::Agent, ExportTarget::Board(board), path.into());
    let request = ExportRequest { actor, target, format, path, overwrite: false, despite_problems: true };
    rig.session.export(request).map(drop)
}

#[test]
fn t_seam_34_factory_files_are_written_whole_or_not_at_all() {
    let electronics = Electronics::new();
    electronics.draft(vec![resistors(&["R1", "R2"]), connect("MID", &["R1.2", "R2.1"])]).unwrap();
    let board = electronics.add_board();
    let bare = Board::new(BoardId::new(), "Bare", None);
    let without_outline = bare.id;
    let rig = &electronics.rig;
    rig.user(vec![Command::AddBoard { board: Arc::new(bare) }]).unwrap();
    let formats = [
        (ExportFormat::Fabrication, "divider.zip", vec!["divider.zip"]),
        (ExportFormat::Jlcpcb, "order", vec!["order/gerbers.zip", "order/bom.csv", "order/cpl.csv"]),
    ];
    for (format, path, files) in formats {
        let export = |board| export_to_make(rig, board, format, path);
        let written = || files.iter().filter(|file| rig.repository.export(file).is_some()).count();
        rig.repository.fail_saves(true);
        assert_eq!((code(export(board)), written()), (ErrorCode::SaveFailed, 0));
        rig.repository.fail_saves(false);
        assert_eq!((code(export(without_outline)), written()), (ErrorCode::NoOutline, 0));
        export(board).unwrap();
        assert_eq!(written(), files.len());
        assert!(rig.repository.export(files[0]).unwrap().starts_with(b"PK"), "a zip file");
        assert_eq!(code(export(board)), ErrorCode::FileExists);
    }
    assert_eq!(code(export_to_make(rig, board, ExportFormat::Fabrication, "divider.gbr")), ErrorCode::InvalidArgs);
}

#[test]
fn deleting_a_circuit_takes_its_board_along() {
    let electronics = Electronics::new();
    electronics.draft(vec![resistors(&["R1"])]).unwrap();
    let board = electronics.add_board();
    let outcome = electronics.rig.user(vec![Command::DeleteCircuit { circuit: electronics.circuit }]).unwrap();
    assert_eq!(outcome.changed, [ChangedItem::Circuit(electronics.circuit), ChangedItem::Board(board)]);
    assert_eq!(code(electronics.rig.session.view().board(board)), ErrorCode::NotFound);
    electronics.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(electronics.rig.session.view().board(board).unwrap().footprints.len(), 1);
}

#[test]
fn t_doc_09_the_files_of_an_older_version_change_only_with_the_next_save() {
    const SINCE_2: [&str; 4] = ["circuits", "boards", "symbols", "footprints"];
    const SINCE_3: [&str; 1] = ["simulation_models"];
    for (version, missing) in [(1, [&SINCE_2[..], &SINCE_3].concat()), (2, SINCE_3.to_vec())] {
        let rig = Rig::app();
        rig.add_box("Base", [30.0, 20.0, 10.0]);
        rig.session.save().unwrap();
        let mut older: serde_json::Value =
            serde_json::from_str(&rig.repository.files().unwrap()["project.json"]).unwrap();
        older["schema_version"] = version.into();
        for list in missing {
            older.as_object_mut().unwrap().remove(list).unwrap_or_else(|| panic!("{list} is in every project"));
        }
        rig.repository.write_outside("project.json", &older.to_string());
        let files = rig.repository.files().unwrap();

        let opened = Rig::reopen(HostMode::App, rig.repository.clone()).unwrap();
        let snapshot = opened.session.snapshot();
        assert_eq!(snapshot.project, rig.session.snapshot().project);
        assert!(!snapshot.dirty);
        assert_eq!(opened.repository.files().unwrap(), files, "opening writes nothing");
        opened.session.save().unwrap();
        assert_eq!(opened.repository.files().unwrap(), to_files(&snapshot.project));
    }
}
