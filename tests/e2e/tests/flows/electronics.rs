//! Circuits and boards with the library and the programs as they are built.

use std::{collections::BTreeSet, fs::File, io::Read, path::Path, sync::Arc};

use allsmith_doc_model::{BoardId, CircuitId, Command};
use allsmith_electronics_model::{
    Angle, Board, BoardEdit, BoardOutline, Circuit, CircuitEdit, CopperLayer, LayerSet, Length, Motion, PageId, Point,
    Shape, Track, Wire, WireId,
};
use allsmith_session::{
    Actor, Bend, BoardView, CheckedItem, CircuitStep, DraftRequest, ExportFormat, ExportRequest, ExportTarget,
    HostMode, MoveRequest, SceneRequest, Session, TrackRequest,
};
use serde_json::json;
use zip::ZipArchive;

use crate::support::{agent::Agent, divider::routed_divider, open, user};

/// The Gerber file that calls itself the uppermost copper.
fn front_copper(package: &Path) -> String {
    let mut package = ZipArchive::new(File::open(package).unwrap()).unwrap();
    let files = (0..package.len()).map(|index| {
        let mut text = String::new();
        package.by_index(index).unwrap().read_to_string(&mut text).unwrap();
        text
    });
    let front = files.into_iter().find(|text| text.contains("TF.FileFunction,Copper,L1,Top"));
    front.expect("the package has a file for the front copper")
}

#[test]
fn t_e2e_08_an_agent_takes_two_resistors_from_the_library_to_factory_files() {
    let folder = tempfile::tempdir().unwrap();
    let mut agent = Agent::start(folder.path());
    let (_, board) = routed_divider(&mut agent);
    let item = json!({ "type": "board", "id": board });
    agent.read("export_file", json!({ "item": item, "format": "fabrication", "path": "factory/divider.zip" }));
    agent.client.finish();
    let copper = front_copper(&folder.path().join("factory/divider.zip"));
    let corners =
        ["X9175000Y18000000D01*", "X19175000Y18000000D01*", "X10825000Y12000000D01*", "X20825000Y12000000D01*"];
    for corner in corners {
        assert!(copper.contains(corner), "no track leads to {corner}:\n{copper}");
    }

    let app = open(folder.path(), HostMode::App);
    let project = app.snapshot().project.clone();
    let (circuit, board) = (&project.circuits[0], &project.boards[0]);
    assert!(app.view().board(board.id).unwrap().open_connections.is_empty());
    let shown = |request: SceneRequest| -> BTreeSet<String> {
        let scene = app.view().scene(&request).unwrap();
        scene.pieces.iter().flat_map(|piece| piece.items.iter().cloned()).collect()
    };
    let page = shown(SceneRequest::Page { circuit: circuit.id, page: circuit.pages[0].id });
    assert_eq!(circuit.components.len(), 2);
    assert!(circuit.components.iter().all(|component| page.contains(&format!("unit:{}:1", component.id))), "{page:?}");
    let layers = LayerSet::from_names(["F.Cu", "Edge.Cuts"]).unwrap();
    let view = BoardView { layers, top: None, open_connections: true };
    let sheet = shown(SceneRequest::Board { board: board.id, view });
    assert_eq!(board.tracks.len(), 6);
    assert!(board.tracks.iter().all(|track| sheet.contains(&format!("track:{}", track.id))), "{sheet:?}");
}

/// Every click takes over what the track tool shows, as in the window.
fn lay(session: &Session, board: BoardId, clicks: &[Point]) {
    let mut start = None;
    for pointer in clicks {
        let request = TrackRequest {
            start,
            pointer: *pointer,
            layer: CopperLayer::FRONT,
            shown: LayerSet::default(),
            next_layer: None,
            width: None,
            bend: Bend::default(),
            grid: Length::from_um(25),
            reach: Length::from_um(100),
        };
        let shown = session.view().preview_track(board, &request).unwrap();
        assert!(shown.problems.is_empty(), "{:?}", shown.problems);
        if start.is_none() {
            start = Some(shown.start.at);
            continue;
        }
        start = Some(shown.end.at);
        let tracks = shown.tracks.iter().map(|track| Track::clone(track)).collect();
        let edits = vec![BoardEdit::Lay { tracks, vias: Vec::new() }];
        user(session, vec![Command::EditBoard { board, edits }]).unwrap();
    }
}

#[test]
fn t_e2e_12_a_user_alone_draws_places_connects_checks_and_exports() {
    let folder = tempfile::tempdir().unwrap();
    let session = open(folder.path(), HostMode::App);
    let (id, page) = (CircuitId::new(), PageId::new());
    let circuit = json!({ "id": id, "name": "Divider", "pages": [{ "id": page, "name": "Page 1" }] });
    let circuit: Circuit = serde_json::from_value(circuit).unwrap();
    user(&session, vec![Command::AddCircuit { circuit: Arc::new(circuit) }]).unwrap();
    for x in [50_800, 76_200] {
        let resistor = json!([{
            "type": "add_components",
            "components": [{
                "symbol": "Device:R",
                "value": "10k",
                "footprint": "Resistor_SMD:R_0603_1608Metric",
                "page": page,
                "at": Point::um(x, 101_600),
            }],
        }]);
        let steps: Vec<CircuitStep> = serde_json::from_value(resistor).unwrap();
        let request = DraftRequest { actor: Actor::User, base_revision: None, circuit: id, steps, label: None };
        session.draft(request).unwrap();
    }
    // The pins of this resistor stick out 3.81 mm above and below.
    let wire = |y| Wire { id: WireId::new(), from: Point::um(50_800, y), to: Point::um(76_200, y) };
    let wires = vec![wire(105_410), wire(97_790)];
    let drawn = CircuitEdit::Draw { page, wires, labels: vec![], supplies: vec![], texts: vec![] };
    user(&session, vec![Command::EditCircuit { circuit: id, edits: vec![drawn] }]).unwrap();
    assert!(session.view().settled_problems(CheckedItem::Circuit(id)).unwrap().problems.is_empty());

    let mut board = Board::new(BoardId::new(), "Divider", Some(id));
    let edge = Shape::Rectangle { from: Point::ORIGIN, to: Point::um(50_000, 30_000) };
    board.outline = BoardOutline::Own { shapes: vec![edge] };
    let board = Arc::new(board);
    user(&session, vec![Command::AddBoard { board: Arc::clone(&board) }]).unwrap();
    let components = session.snapshot().project.circuits[0].components.clone();
    for (reference, x) in [("R1", 10_000), ("R2", 20_000)] {
        let component = components.iter().find(|component| component.reference == reference).unwrap();
        let items = vec![format!("component:{}", component.id)];
        let around = session.view().lift(board.id, &items).unwrap().at;
        let by = Point::um(x, 15_000) - around;
        let motion = Motion { around, turn: Angle::ZERO, flipped: false, by };
        let request =
            MoveRequest { actor: Actor::User, base_revision: None, board: board.id, items, motion, label: None };
        session.move_on_board(request).unwrap();
    }
    for (from, to, y) in [(9_175, 19_175, 18_000), (10_825, 20_825, 12_000)] {
        let clicks = [(from, 15_000), (from, y), (to, y), (to, 15_000)].map(|(x, y)| Point::um(x, y));
        lay(&session, board.id, &clicks);
    }
    let state = session.view().settled_board(board.id).unwrap();
    assert!(state.open_connections.is_empty() && state.problems.is_empty(), "{:?}", state.problems);
    assert_eq!(state.board.tracks.len(), 6);

    let path = folder.path().join("divider.zip");
    let (target, format) = (ExportTarget::Board(board.id), ExportFormat::Fabrication);
    let request = ExportRequest { actor: Actor::User, target, format, path, overwrite: false, despite_problems: false };
    session.export(request).unwrap();
    assert!(front_copper(&folder.path().join("divider.zip")).contains("X9175000Y18000000D01*"));
    session.save().unwrap();
}
