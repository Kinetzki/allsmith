//! Projects of KiCad become documents of the open one.

use std::{path::Path, sync::Arc};

use allsmith_doc_model::Command;
use allsmith_electronics_model::{Circuit, ComponentSimulation, Footprint, LibraryRef, testing::chip};
use allsmith_kicad_format::{Difference, testing};
use allsmith_project_store::FolderRepository;
use allsmith_session::{
    Actor, ErrorCode, HostMode, OpenedKicad, Session, SessionDeps, SessionError,
    testing::{FakeKernel, MemoryLibrary},
};
use serde_json::json;

use crate::common::{Rig, add_part, code};

const PROJECT: &str = "vendor/blinker/blinker.kicad_pro";
const RESISTOR: &str = "Resistor_SMD:R_0603_1608Metric";
const CAPACITOR: &str = "Capacitor_SMD:C_0603_1608Metric";

/// A project that has the KiCad project in one of its folders.
fn rig() -> Rig {
    let rig = Rig::app();
    for (path, text) in testing::BLINKER {
        rig.repository.add_external(format!("vendor/blinker/{path}"), text);
    }
    rig
}

fn open(rig: &Rig) -> Result<OpenedKicad, SessionError> {
    rig.session.open_kicad(Actor::User, None, Path::new(PROJECT))
}

fn from(library: &str, content: Footprint) -> Footprint {
    let source: LibraryRef = library.parse().unwrap();
    Footprint { name: source.name.clone(), source: Some(source), ..content }
}

fn footprint_of(rig: &Rig, circuit: &Circuit, reference: &str) -> Option<String> {
    let id = circuit.by_reference(reference).unwrap().footprint?;
    let project = &rig.session.snapshot().project;
    Some(project.footprints.iter().find(|footprint| footprint.id == id).unwrap().name.clone())
}

#[test]
fn t_session_26_everything_arrives_in_one_undo_step_with_the_list_of_what_is_missing() {
    let rig = rig();
    rig.user(vec![add_part("Case")]).unwrap();
    let before = rig.session.snapshot();
    let opened = open(&rig).unwrap();
    let after = rig.session.snapshot();
    assert_eq!(after.revision, before.revision + 1);
    assert_eq!(after.undo.as_ref().unwrap().label, "Import KiCad project");

    let circuit = after.project.circuit(opened.circuit.unwrap()).unwrap().clone();
    let board = after.project.board(opened.board.unwrap()).unwrap().clone();
    assert_eq!((circuit.name.as_str(), board.name.as_str(), board.circuit), ("blinker", "blinker", Some(circuit.id)));
    assert_eq!(footprint_of(&rig, &circuit, "R1").as_deref(), Some("R_0603_1608Metric"));
    let state = rig.session.view().circuit(circuit.id).unwrap();
    let nets: Vec<_> = state.netlist.nets().iter().map(|net| (net.name.as_str(), net.pins.len())).collect();
    assert_eq!(nets, [("+3V3", 2), ("GND", 2), ("LED", 2)]);
    let nets_on_board: Vec<_> = board.tracks.iter().map(|track| track.net.clone().unwrap().to_string()).collect();
    assert_eq!(nets_on_board, ["LED"], "the names follow the schematic");

    assert_eq!(opened.left_out[0].what, "own rules");
    assert_eq!(opened.left_out.len(), 5, "{:?}", opened.left_out);
    let differences: Vec<_> = opened.differences.iter().map(|difference| json!(difference)).collect();
    for expected in [
        json!({ "type": "property", "reference": "R1", "property": "value", "circuit": "330", "board": "10k" }),
        json!({ "type": "net", "reference": "D1", "pad": "1", "circuit": "GND", "board": null }),
        json!({ "type": "only_in_circuit", "reference": "C1" }),
        json!({ "type": "only_on_board", "reference": "H1" }),
        json!({ "type": "no_footprint", "reference": "C1", "footprint": CAPACITOR }),
    ] {
        assert!(differences.contains(&expected), "{expected} is missing: {differences:#?}");
    }
    assert_eq!(differences.len(), 5);

    rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(rig.session.snapshot().project, before.project);
}

#[test]
fn t_session_26_after_an_error_nothing_has_changed() {
    let rig = rig();
    rig.user(vec![add_part("Case")]).unwrap();
    let before = rig.fingerprint();
    // The board is read last.
    let (_, board) = testing::BLINKER.into_iter().find(|(path, _)| path.ends_with("pcb")).unwrap();
    let cut = |text: &str| rig.repository.add_external("vendor/blinker/blinker.kicad_pcb", text);
    cut(&board[..board.len() - 20]);
    let error = open(&rig).unwrap_err();
    assert_eq!((error.code, &error.details["file"]), (ErrorCode::KicadUnreadable, &json!("blinker.kicad_pcb")));
    assert!(error.details["line"].as_u64().unwrap() > 100, "{error:?}");
    cut(&board.replace("(version 20260206)", "(version 20990101)"));
    let error = open(&rig).unwrap_err();
    assert_eq!((error.code, &error.details["found"]), (ErrorCode::KicadVersion, &json!("10.0, format 20990101")));
    assert_eq!(rig.fingerprint(), before);
}

#[test]
fn only_the_three_files_of_a_project_open_it() {
    let rig = rig();
    let open = |path: &str| rig.session.open_kicad(Actor::User, None, Path::new(path));
    for ending in ["kicad_sch", "KICAD_PCB"] {
        assert!(open(&format!("vendor/blinker/blinker.{ending}")).is_ok(), "{ending}");
    }
    for other in ["vendor/blinker/blinker.kicad_dru", "vendor/blinker/blinker", "vendor/blinker"] {
        let error = open(other).unwrap_err();
        assert_eq!((error.code, &error.details["field"]), (ErrorCode::InvalidArgs, &json!("path")), "{other}");
    }
    assert_eq!(code(open("vendor/blinker/other.kicad_pro")), ErrorCode::NotFound);
}

#[test]
fn an_agent_needs_the_revision_and_stays_in_the_project() {
    let rig = rig();
    let open = |base, path: &str| rig.session.open_kicad(Actor::Agent, base, Path::new(path));
    let before = rig.fingerprint();
    assert_eq!(code(open(None, PROJECT)), ErrorCode::InvalidArgs);
    assert_eq!(code(open(Some(0), PROJECT)), ErrorCode::StaleRevision);
    assert_eq!(code(open(rig.base(), "../blinker/blinker.kicad_pro")), ErrorCode::PathOutsideProject);
    assert_eq!(rig.fingerprint(), before);
    open(rig.base(), PROJECT).unwrap();
}

#[test]
fn t_session_32_the_same_part_is_shared_and_another_one_with_its_name_gets_a_number() {
    let rig = rig();
    let first = open(&rig).unwrap();
    let (symbols, footprints) = {
        let project = &rig.session.snapshot().project;
        (project.symbols.len(), project.footprints.len())
    };
    let second = open(&rig).unwrap();
    let snapshot = rig.session.snapshot();
    let project = &snapshot.project;
    assert_eq!((project.symbols.len(), project.footprints.len()), (symbols, footprints));
    let parts = |opened: &OpenedKicad| {
        let circuit = project.circuit(opened.circuit.unwrap()).unwrap();
        let r1 = circuit.by_reference("R1").unwrap();
        (r1.symbol, r1.footprint)
    };
    assert_eq!(parts(&first), parts(&second));

    let rig = self::rig();
    let other = from(RESISTOR, chip("R"));
    let kept = other.clone();
    rig.user(vec![Command::AddFootprint { footprint: other.into() }]).unwrap();
    let opened = open(&rig).unwrap();
    let snapshot = rig.session.snapshot();
    let circuit = snapshot.project.circuit(opened.circuit.unwrap()).unwrap();
    assert_eq!(footprint_of(&rig, circuit, "R1").as_deref(), Some("R_0603_1608Metric_2"));
    assert_eq!(*snapshot.project.footprints[0], kept, "what was there stays as it is");
}

#[test]
fn a_footprint_that_is_missing_on_the_board_comes_from_the_library() {
    let rig = rig();
    rig.library.replace_footprint(from(CAPACITOR, chip("C")));
    let opened = open(&rig).unwrap();
    let snapshot = rig.session.snapshot();
    let circuit = snapshot.project.circuit(opened.circuit.unwrap()).unwrap();
    assert_eq!(footprint_of(&rig, circuit, "C1").as_deref(), Some("C_0603_1608Metric"));
    let is_missing = |difference: &Difference| matches!(difference, Difference::NoFootprint { .. });
    assert!(!opened.differences.iter().any(is_missing));
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_seam_35_a_demo_project_arrives_as_one_change() {
    let folder = tempfile::tempdir().unwrap();
    let open_folder = || {
        let deps = SessionDeps {
            kernel: Arc::new(FakeKernel::new()),
            repository: Arc::new(FolderRepository::open(folder.path()).unwrap()),
            library: Arc::new(MemoryLibrary::default()),
        };
        Session::open(deps, HostMode::App).unwrap()
    };
    let session = open_folder();
    let demo = testing::kicad().join("share/kicad/demos/pic_programmer/pic_programmer.kicad_pro");
    let opened = session.open_kicad(Actor::User, None, &demo).unwrap();
    let snapshot = session.snapshot();
    let circuit = snapshot.project.circuit(opened.circuit.unwrap()).unwrap();
    let board = snapshot.project.board(opened.board.unwrap()).unwrap();
    assert!(circuit.pages.len() > 1 && circuit.components.len() > 50, "{} components", circuit.components.len());
    assert!(board.placements.len() > 50 && board.tracks.len() > 100, "{} placements", board.placements.len());
    assert_eq!(session.view().settled_board(board.id).unwrap().open_connections, []);

    session.save().unwrap();
    session.undo(Actor::User, None).unwrap();
    assert!(session.snapshot().project.circuits.is_empty() && session.snapshot().project.footprints.is_empty());
    drop(session);
    assert_eq!(open_folder().snapshot().project, snapshot.project);
}

/// The sample with a file of models, of which `fields` give one to each of its components.
fn rig_with_models(fields: &[(&str, &str, &str)]) -> Rig {
    let rig = rig();
    rig.repository.add_external("vendor/blinker/parts.lib", PARTS);
    let (_, sheet) = testing::BLINKER.into_iter().find(|(path, _)| *path == "blinker.kicad_sch").unwrap();
    let sheet = fields.iter().fold(sheet.to_owned(), |sheet, (reference, model, pins)| {
        let field = |name: &str, value: &str| format!("(property \"{name}\" \"{value}\" (at 0 0 0))\n\t\t");
        let given = [("Sim.Library", "parts.lib"), ("Sim.Name", model), ("Sim.Pins", pins)];
        let given: String = given.iter().map(|(name, value)| field(name, value)).collect();
        let place = format!("(property \"Reference\" \"{reference}\"");
        assert_eq!(sheet.matches(&place).count(), 1, "{reference}");
        sheet.replace(&place, &format!("{given}{place}"))
    });
    rig.repository.add_external("vendor/blinker/blinker.kicad_sch", sheet);
    rig
}

const PARTS: &str = "\
.subckt GOOD A K
D1 A K DG
.model DG D
.ends
.subckt BAD A K
D1 A K DB
.model DB D
U1 A K DB
.ends
";

#[test]
fn t_session_44_of_a_kicad_project_only_the_model_that_is_refused_is_missing() {
    let plain = open(&rig()).unwrap();
    for (model, pins, reason) in [
        ("BAD", "1=K 2=A", "BAD cannot be used: line 8, `U1 A K DB`: digital parts are not supported"),
        ("GOOD", "1=K 2=X", "GOOD: the model has no pin `X`"),
    ] {
        let rig = rig_with_models(&[("R1", "GOOD", "1=A 2=K"), ("D1", model, pins)]);
        let opened = open(&rig).unwrap();
        let project = rig.session.snapshot().project.clone();
        let circuit = project.circuit(opened.circuit.unwrap()).unwrap();
        assert_eq!(circuit.components.len(), 3);
        assert!(opened.board.is_some());
        assert_eq!(opened.differences.len(), plain.differences.len());

        let simulation = |reference: &str| circuit.by_reference(reference).unwrap().simulation.clone();
        let [copy] = &project.simulation_models[..] else { panic!("one model: {:?}", project.simulation_models) };
        let Some(ComponentSimulation::Model { model: given, copies, .. }) = simulation("R1") else {
            panic!("no model")
        };
        assert_eq!((given, copy.name.as_str()), (copy.id, "GOOD"));
        assert_eq!(copies, [[("A", "1"), ("K", "2")].map(|(pin, number)| (pin.to_owned(), number.to_owned())).into()]);
        assert_eq!(simulation("D1"), None, "{model}");

        let listed = opened.left_out.iter().filter(|item| item.what.contains("model"));
        let listed: Vec<_> = listed.map(|item| (item.file.as_str(), item.what.clone(), item.count)).collect();
        assert_eq!(listed, [("blinker.kicad_sch", format!("simulation models: parts.lib: {reason}"), 1)]);
    }
}
