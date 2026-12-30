use std::{
    path::{Path, PathBuf},
    sync::Arc,
    thread,
};

use allsmith_doc_model::{
    BoardId, CircuitId, Command, DrawingId, DrawingView, FeatureKind, ModelRef, PartId, Sheet, ViewDirection, ViewId,
    ViewKind,
};
use allsmith_electronics_model::{
    Board, BoardEdit, BoardOutline, CircuitEdit, CopperThickness, Details, Length, Point, Presence, Track, TrackId,
    testing::Sample,
};
use allsmith_electronics_state::Severity;
use allsmith_kernel_proto::KernelError;
use allsmith_project_store::FolderRepository;
use allsmith_session::{
    Actor, CopperToOrder, ErrorCode, ExportFormat, ExportRequest, ExportTarget, Exported, HostMode, OrderedCopper,
    Session, SessionDeps, SessionError, TooFine,
    testing::{FakeKernel, samples::electronics},
};
use serde_json::json;

use crate::common::{Rig, code, resize};

fn export(
    session: &Session,
    actor: Actor,
    target: ExportTarget,
    format: ExportFormat,
    path: &str,
    overwrite: bool,
) -> Result<PathBuf, SessionError> {
    let request = ExportRequest { actor, target, format, path: path.into(), overwrite, despite_problems: false };
    session.export(request).map(|exported| exported.path)
}

#[test]
fn exports_need_a_matching_target_and_never_overwrite_unasked() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let empty = PartId::new();
    let drawing = DrawingId::new();
    let add_drawing = Command::AddDrawing { id: drawing, name: "Sheet".into(), sheet: Sheet::default() };
    rig.user(vec![Command::AddPart { id: empty, name: "Empty".into() }, add_drawing]).unwrap();
    let model = |part| ExportTarget::Model(ModelRef::Part(part));
    let (solid, sheet) = (model(part.part), ExportTarget::Drawing(drawing));
    let run = |target, format, path, overwrite| export(&rig.session, Actor::Agent, target, format, path, overwrite);

    assert_eq!(run(solid, ExportFormat::Step, "a.step", false).unwrap(), Path::new("a.step"));
    let step = rig.repository.export("a.step").unwrap();
    assert!(String::from_utf8(step).unwrap().contains("Base [0.0, 0.0, 0.0] [30.0, 20.0, 10.0]"));
    assert_eq!(code(run(solid, ExportFormat::Step, "a.step", false)), ErrorCode::FileExists);
    run(solid, ExportFormat::Stl, "a.stl", false).unwrap();
    run(solid, ExportFormat::Step, "a.step", true).unwrap();
    run(sheet, ExportFormat::Pdf, "a.pdf", false).unwrap();
    assert!(rig.repository.export("a.pdf").unwrap().starts_with(b"%PDF"));
    run(sheet, ExportFormat::Dxf, "a.dxf", false).unwrap();

    let refused = [
        (solid, ExportFormat::Pdf, "b.pdf", ErrorCode::InvalidArgs),
        (sheet, ExportFormat::Stl, "b.stl", ErrorCode::InvalidArgs),
        (model(empty), ExportFormat::Step, "b.step", ErrorCode::InvalidArgs),
        (model(PartId::new()), ExportFormat::Step, "b.step", ErrorCode::NotFound),
        (ExportTarget::Drawing(DrawingId::new()), ExportFormat::Pdf, "b.pdf", ErrorCode::NotFound),
        (solid, ExportFormat::Step, "../b.step", ErrorCode::PathOutsideProject),
    ];
    for (target, format, path, expected) in refused {
        assert_eq!(code(run(target, format, path, false)), expected, "{target:?} {format:?} {path}");
    }
    export(&rig.session, Actor::User, solid, ExportFormat::Step, "../b", false).unwrap();
    rig.repository.fail_saves(true);
    assert_eq!(code(run(solid, ExportFormat::Step, "c.step", false)), ErrorCode::SaveFailed);
}

#[test]
fn a_table_is_written_by_the_rules_of_the_other_exports() {
    let rig = Rig::app();
    let write = |actor, path: &str, overwrite| rig.session.write_table(actor, Path::new(path), "1,2\r\n", overwrite);
    assert_eq!(write(Actor::Agent, "out/a.csv", false).unwrap(), Path::new("out/a.csv"));
    assert_eq!(rig.repository.export("out/a.csv").unwrap(), b"1,2\r\n");
    for (path, expected) in [
        ("out/a.csv", ErrorCode::FileExists),
        ("../a.csv", ErrorCode::PathOutsideProject),
        ("a.bat", ErrorCode::InvalidArgs),
    ] {
        assert_eq!(code(write(Actor::Agent, path, false)), expected, "{path}");
    }
    write(Actor::Agent, "out/a.csv", true).unwrap();
    write(Actor::User, "../a", false).unwrap();
    rig.repository.fail_saves(true);
    assert_eq!(code(write(Actor::User, "b.csv", false)), ErrorCode::SaveFailed);
    rig.session.admit_agents(false);
    assert_eq!(code(write(Actor::Agent, "b.csv", false)), ErrorCode::Cancelled);
}

/// What KiCad makes of it is tested in kicad-format, and the folder on the disk in project-store.
#[test]
fn a_circuit_and_its_board_become_one_folder_for_kicad() {
    let rig = Rig::app();
    let sample = Sample::new().with("R", &["R1", "R2"]).connect("A", &[("R1", "2"), ("R2", "1")]);
    let (circuit, board) = (sample.circuit.id, sample.board());
    let id = board.id;
    rig.user(electronics(&sample, board)).unwrap();
    let run =
        |target, path, overwrite| export(&rig.session, Actor::Agent, target, ExportFormat::Kicad, path, overwrite);
    for (target, folder) in [(ExportTarget::Circuit(circuit), "Divider"), (ExportTarget::Board(id), "Same")] {
        assert_eq!(run(target, folder, false).unwrap(), Path::new(folder));
        for ending in ["kicad_pro", "kicad_sch", "kicad_pcb"] {
            let file = format!("{folder}/{folder}.{ending}");
            assert!(rig.repository.export(&file).is_some(), "{file}");
        }
        assert_eq!(code(run(target, folder, false)), ErrorCode::FileExists);
        run(target, folder, true).unwrap();
    }
    assert_eq!(code(run(ExportTarget::Circuit(circuit), "../Divider", false)), ErrorCode::PathOutsideProject);
    assert_eq!(code(run(ExportTarget::Circuit(CircuitId::new()), "None", false)), ErrorCode::NotFound);
    let pdf = export(&rig.session, Actor::Agent, ExportTarget::Circuit(circuit), ExportFormat::Pdf, "pages.pdf", false);
    assert_eq!(pdf.unwrap(), Path::new("pages.pdf"));
    assert!(rig.repository.export("pages.pdf").unwrap().starts_with(b"%PDF"));
}

struct Order {
    rig: Rig,
    board: BoardId,
}

impl Order {
    /// Two resistors that nothing joins yet, which is an error. `turn` is what R2 says about itself.
    fn new(turn: &str) -> Self {
        let mut sample = Sample::new().with("R", &["R1", "R2"]).connect("A", &[("R1", "2"), ("R2", "1")]);
        for (index, field, text) in [(0, "LCSC Part #", "C25804"), (1, "JLCPCB turn", turn)] {
            Arc::make_mut(&mut sample.circuit.components[index]).fields.insert(field.into(), text.into());
        }
        let board = sample.board();
        let (rig, id) = (Rig::app(), board.id);
        rig.user(electronics(&sample, board)).unwrap();
        Self { rig, board: id }
    }

    fn export(&self, path: &str, overwrite: bool, despite_problems: bool) -> Result<Exported, SessionError> {
        let (actor, target, format) = (Actor::Agent, ExportTarget::Board(self.board), ExportFormat::Jlcpcb);
        self.rig.session.export(ExportRequest { actor, target, format, path: path.into(), overwrite, despite_problems })
    }

    /// Whether these are in the placement list from now on.
    fn set_in_placement(&self, references: &[&str], in_placement: bool) {
        let circuit = Arc::clone(&self.rig.session.snapshot().project.circuits[0]);
        let named = circuit.components.iter().filter(|component| references.contains(&&*component.reference));
        let edits = named.map(|component| {
            let before = component.details();
            let presence = Presence { in_placement, ..before.presence };
            CircuitEdit::SetDetails { component: component.id, details: Details { presence, ..before } }
        });
        self.rig.user(vec![Command::EditCircuit { circuit: circuit.id, edits: edits.collect() }]).unwrap();
    }

    /// The parts that JLCPCB can solder, and whether it does.
    fn choice(&self) -> Vec<(String, bool)> {
        let before = self.rig.fingerprint();
        let kinds = self.rig.session.view().jlcpcb_kinds(self.board, true).unwrap();
        assert_eq!(self.rig.fingerprint(), before, "nothing changes by asking");
        kinds.into_iter().flat_map(|kind| kind.parts).map(|part| (part.reference, part.is_soldered)).collect()
    }

    fn is_written(&self, folder: &str) -> bool {
        let names = ["gerbers.zip", "bom.csv", "cpl.csv"];
        let found = names.map(|name| self.rig.repository.export(format!("{folder}/{name}")).is_some());
        assert!(found == [true; 3] || found == [false; 3], "all or nothing: {found:?}");
        found[0]
    }
}

#[test]
fn t_session_89_a_board_becomes_a_folder_for_jlcpcb() {
    let order = Order::new("90");
    let before = order.rig.fingerprint();
    let exported = order.export("order", false, true).unwrap();
    assert_eq!((&*exported.path, exported.without_number), (Path::new("order"), vec!["R2".to_owned()]));
    assert!(order.is_written("order"));
    assert_eq!(order.rig.fingerprint(), before, "the document stays as it is");
    assert_eq!(code(order.export("order", false, true)), ErrorCode::FileExists);
    order.export("order", true, true).unwrap();
    assert_eq!(code(order.export("../order", false, true)), ErrorCode::PathOutsideProject);
    order.rig.repository.fail_saves(true);
    assert_eq!(code(order.export("other", false, true)), ErrorCode::SaveFailed);
    assert!(!order.is_written("other"));
}

/// An export of a board with this much copper and these tracks, all 5 mm long and of nets of their own.
fn exported(
    copper_layers: u8,
    [outer, inner]: [i64; 2],
    tracks: &[(&str, i64, i64)],
    format: ExportFormat,
) -> Exported {
    let order = Order::new("");
    let copper_thickness = CopperThickness { outer: Length::from_nm(outer), inner: Length::from_nm(inner) };
    let layers = BoardEdit::SetLayers { copper_layers, thickness: Length::from_um(1_600), copper_thickness };
    let tracks = tracks.iter().enumerate().map(|(index, (layer, y, width))| Track {
        id: TrackId::new(),
        net: Some(format!("N{index}").as_str().into()),
        layer: layer.parse().unwrap(),
        width: Length::from_um(*width),
        from: Point::um(2_000, *y),
        to: Point::um(7_000, *y),
    });
    let mut rules = Board::new(BoardId::new(), "", None).rules;
    rules.minimum.track_width = Length::from_um(50);
    let lay = BoardEdit::Lay { tracks: tracks.collect(), vias: Vec::new() };
    let edits = vec![layers, BoardEdit::SetRules { rules }, lay];
    order.rig.user(vec![Command::EditBoard { board: order.board, edits }]).unwrap();
    let before = order.rig.fingerprint();
    let (actor, target) = (Actor::User, ExportTarget::Board(order.board));
    let request =
        ExportRequest { actor, target, format, path: "order".into(), overwrite: false, despite_problems: true };
    let exported = order.rig.session.export(request).unwrap();
    assert!(format != ExportFormat::Jlcpcb || order.is_written("order"), "whatever is too fine");
    assert_eq!(order.rig.fingerprint(), before);
    exported
}

fn copper(thickness: i64, ounces: impl Into<Option<f64>>) -> OrderedCopper {
    OrderedCopper { thickness: Length::from_nm(thickness), ounces: ounces.into() }
}

#[test]
fn t_session_90_factory_files_come_with_the_copper_to_order() {
    let of = |copper_layers, copper, format| exported(copper_layers, copper, &[], format).copper;
    let (files, jlcpcb) = (ExportFormat::Fabrication, ExportFormat::Jlcpcb);
    let one = |outer| Some(CopperToOrder { outer, inner: None });
    let both = |outer, inner| Some(CopperToOrder { outer, inner: Some(inner) });
    assert_eq!(of(2, [35_000, 17_500], files), one(copper(35_000, None)));
    assert_eq!(of(2, [35_000, 17_500], jlcpcb), one(copper(35_000, 1.0)));
    assert_eq!(of(4, [70_000, 35_000], files), both(copper(70_000, None), copper(35_000, None)));
    assert_eq!(of(4, [70_000, 35_000], jlcpcb), both(copper(70_000, 2.0), copper(35_000, 1.0)));
    assert_eq!(of(4, [105_000, 17_500], jlcpcb), both(copper(105_000, None), copper(17_500, 0.5)));
    assert_eq!(of(2, [70_000, 17_500], ExportFormat::Kicad), None, "nobody orders a KiCad project");
}

#[test]
fn t_session_90_what_is_too_fine_for_jlcpcb_is_named_and_the_files_are_written() {
    let tracks = [("F.Cu", 2_000, 120), ("In1.Cu", 2_000, 120), ("B.Cu", 2_000, 150), ("In1.Cu", 3_000, 80)];
    let texts = |copper, tracks: &[_], format| {
        let TooFine { total, worst } = exported(4, copper, tracks, format).too_fine;
        assert_eq!(total, worst.len());
        worst.into_iter().map(|problem| (problem.text, problem.severity)).collect::<Vec<_>>()
    };
    let narrow = |net: usize, width: &str, needed: &str| {
        let text = format!("the track of N{net} is {width} mm wide, but at least {needed} mm are needed");
        (text, Severity::Warning)
    };
    let usual = [35_000, 17_500];
    assert_eq!(texts(usual, &tracks[..3], ExportFormat::Jlcpcb), []);
    assert_eq!(texts(usual, &tracks, ExportFormat::Jlcpcb), [narrow(3, "0.08", "0.0889")]);
    let expected = [narrow(0, "0.12", "0.16"), narrow(3, "0.08", "0.0889"), narrow(2, "0.15", "0.16")];
    assert_eq!(texts([70_000, 17_500], &tracks, ExportFormat::Jlcpcb), expected, "the worst first");
    assert_eq!(texts([70_000, 17_500], &tracks, ExportFormat::Fabrication), [], "nobody knows who makes it");
}

#[test]
fn t_session_89_a_board_that_cannot_be_made_gives_no_files_for_jlcpcb() {
    let order = Order::new("");
    let view = order.rig.session.view();
    assert_eq!(code(order.export("order", false, false)), ErrorCode::BoardHasProblems);
    let check = |despite| view.check_export(ExportTarget::Board(order.board), ExportFormat::Jlcpcb, despite);
    assert_eq!(code(check(false)), ErrorCode::BoardHasProblems);
    check(true).unwrap();
    let edits = vec![BoardEdit::SetOutline { outline: BoardOutline::None }];
    order.rig.user(vec![Command::EditBoard { board: order.board, edits }]).unwrap();
    assert_eq!(code(order.export("order", false, true)), ErrorCode::NoOutline);
    assert!(!order.is_written("order"));
}

#[test]
fn t_session_89_a_turn_that_is_no_angle_is_refused_with_its_component() {
    let order = Order::new("left");
    let target = ExportTarget::Board(order.board);
    let checked = order.rig.session.view().check_export(target, ExportFormat::Jlcpcb, true);
    for refused in [checked.unwrap_err(), order.export("order", false, true).unwrap_err()] {
        assert_eq!((refused.code, &refused.details["reference"]), (ErrorCode::InvalidArgs, &"R2".into()));
        assert!(refused.message.contains("\"left\""), "{refused}");
    }
    assert!(!order.is_written("order"));
}

#[test]
fn t_session_91_parts_that_the_user_solders_are_asked_for_and_named() {
    let order = Order::new("");
    let choice = |r1, r2| vec![("R1".to_owned(), r1), ("R2".to_owned(), r2)];
    assert_eq!(order.choice(), choice(true, true));
    assert_eq!(order.export("all", false, true).unwrap().by_hand, [""; 0]);

    order.set_in_placement(&["R2"], false);
    assert_eq!(order.choice(), choice(true, false));
    let exported = order.export("some", false, true).unwrap();
    assert_eq!(exported.by_hand, ["R2"]);
    assert_eq!(exported.without_number, [""; 0], "the user finds R2 elsewhere");

    order.set_in_placement(&["R1"], false);
    assert_eq!(order.export("none", false, true).unwrap().by_hand, ["R1", "R2"]);
    assert!(order.is_written("none"), "JLCPCB still makes the board");
    order.set_in_placement(&["R1", "R2"], true);
    assert_eq!(order.choice(), choice(true, true));
}

#[test]
fn t_session_91_nobody_chooses_parts_of_a_board_that_cannot_be_made() {
    let order = Order::new("left");
    let ask = |board, despite_problems| order.rig.session.view().jlcpcb_kinds(board, despite_problems);
    assert_eq!(code(ask(order.board, false)), ErrorCode::BoardHasProblems);
    assert_eq!(order.choice().len(), 2, "the user may leave out the one whose turn is no angle");
    assert_eq!(code(ask(BoardId::new(), true)), ErrorCode::NotFound);
    let edits = vec![BoardEdit::SetOutline { outline: BoardOutline::None }];
    order.rig.user(vec![Command::EditBoard { board: order.board, edits }]).unwrap();
    assert_eq!(code(ask(order.board, true)), ErrorCode::NoOutline);
}

#[test]
fn an_agents_export_gets_the_ending_of_its_format() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let solid = ExportTarget::Model(ModelRef::Part(part.part));
    let run = |actor, format, path| export(&rig.session, actor, solid, format, path, false);
    for path in ["git.bat", "CLAUDE.md", "step", ".step", "a.step.exe", "a.stl"] {
        let refused = run(Actor::Agent, ExportFormat::Step, path).unwrap_err();
        assert_eq!((refused.code, &refused.details["field"]), (ErrorCode::InvalidArgs, &"path".into()), "{path}");
        assert_eq!(rig.repository.export(path), None);
    }
    for (format, path) in [(ExportFormat::Step, "a.STEP"), (ExportFormat::Step, "a.stp"), (ExportFormat::Stl, "a.stl")]
    {
        run(Actor::Agent, format, path).unwrap();
    }
    run(Actor::User, ExportFormat::Step, "as the user likes").unwrap();
}

/// PDF pages end at 5080 mm.
#[test]
fn t_seam_05_a_sheet_that_cannot_be_written_leaves_every_file_alone() {
    let rig = Rig::app();
    let drawing = DrawingId::new();
    let sheet = |width| Sheet { width, ..Sheet::default() };
    rig.user(vec![Command::AddDrawing { id: drawing, name: "Sheet".into(), sheet: sheet(400.0) }]).unwrap();
    let target = ExportTarget::Drawing(drawing);
    let pdf = |path| export(&rig.session, Actor::User, target, ExportFormat::Pdf, path, true);
    pdf("a.pdf").unwrap();
    let written = rig.repository.export("a.pdf");
    rig.user(vec![Command::SetSheet { drawing, sheet: sheet(6000.0) }]).unwrap();
    for path in ["a.pdf", "b.pdf"] {
        let refused = pdf(path).unwrap_err();
        assert_eq!(refused.code, ErrorCode::InvalidArgs);
        assert!(refused.message.contains("use a smaller sheet or export DXF"), "{}", refused.message);
    }
    assert_eq!((rig.repository.export("a.pdf"), rig.repository.export("b.pdf")), (written, None));
}

#[test]
fn t_seam_06_an_export_survives_or_reports_a_dead_worker() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let model = ExportTarget::Model(ModelRef::Part(part.part));
    // Each drawing needs a view of its own, because one that was drawn before does not need the worker.
    let drawing = |direction| {
        let drawing = DrawingId::new();
        let kind = ViewKind::Base { model: ModelRef::Part(part.part), direction, exploded: 0.0 };
        let view = DrawingView { id: ViewId::new(), name: String::new(), position: [100.0, 100.0], kind };
        let add_drawing = Command::AddDrawing { id: drawing, name: "Sheet".into(), sheet: Sheet::default() };
        rig.user(vec![add_drawing, Command::AddView { drawing, view }]).unwrap();
        ExportTarget::Drawing(drawing)
    };
    let exports = [
        (model, ExportFormat::Step),
        (drawing(ViewDirection::Front), ExportFormat::Pdf),
        (drawing(ViewDirection::Top), ExportFormat::Dxf),
    ];
    let before = rig.fingerprint();
    let unavailable = KernelError::Unavailable { reason: "it is missing".to_owned() };
    let deaths = [
        (KernelError::Crash, ErrorCode::KernelCrash),
        (KernelError::Timeout, ErrorCode::KernelTimeout),
        (unavailable, ErrorCode::KernelUnavailable),
    ];
    for (target, format) in exports {
        for (death, expected) in &deaths {
            rig.kernel.fail_next(death.clone());
            assert_eq!(code(export(&rig.session, Actor::User, target, format, "a", false)), *expected, "{format:?}");
            assert_eq!(rig.repository.export("a"), None);
        }
        assert_eq!(rig.fingerprint(), before);
        export(&rig.session, Actor::User, target, format, "a", true).unwrap();
        rig.repository.remove_export("a");
    }
}

#[test]
fn a_step_file_becomes_a_fixed_feature() {
    let rig = Rig::app();
    rig.repository.add_external("models/Gear box.step", *b"solid");
    rig.repository.add_external("empty.step", *b"");
    let import = |base, path: &str, part| rig.session.import_step(Actor::Agent, base, Path::new(path), part);
    let first = rig.revision();
    let outcome = import(Some(first), "models/Gear box.step", None).unwrap();
    assert_eq!(outcome.revision, first + 1);
    let snapshot = rig.session.snapshot();
    let part = &snapshot.project.parts[0];
    assert_eq!(part.name, "Gear box");
    let FeatureKind::Imported { source_name, .. } = &part.features[0].kind else { panic!("{:?}", part.features) };
    assert_eq!(source_name, "Gear box.step");
    assert_eq!(rig.session.view().bodies(part.id).unwrap().len(), 1);
    assert_eq!(snapshot.undo.as_ref().unwrap().label, "Import STEP");
    import(rig.base(), "models/Gear box.step", Some(part.id)).unwrap();
    assert_eq!(rig.session.view().bodies(part.id).unwrap().len(), 2);

    let before = rig.fingerprint();
    let refused = [
        (Some(first), "models/Gear box.step", None, ErrorCode::StaleRevision),
        (None, "models/Gear box.step", None, ErrorCode::InvalidArgs),
        (rig.base(), "gone.step", None, ErrorCode::NotFound),
        (rig.base(), "empty.step", None, ErrorCode::ImportFailed),
        (rig.base(), "../a.step", None, ErrorCode::PathOutsideProject),
        (rig.base(), "models/Gear box.step", Some(PartId::new()), ErrorCode::NotFound),
    ];
    for (base, path, part, expected) in refused {
        assert_eq!(code(import(base, path, part)), expected, "{base:?} {path} {part:?}");
    }
    assert_eq!(rig.fingerprint(), before);
    assert_eq!(rig.repository.imports().len(), 1, "a refused import leaves no copy behind, and takes no other away");
}

#[test]
fn unusable_paths_are_the_callers_mistake() {
    let folder = tempfile::tempdir().unwrap();
    let repository = Arc::new(FolderRepository::open(folder.path()).unwrap());
    let kernel = Arc::new(FakeKernel::new());
    let session =
        Session::open(SessionDeps { kernel, repository, library: crate::common::library() }, HostMode::App).unwrap();
    let part = allsmith_session::testing::samples::box_part("Base", [30.0, 20.0, 10.0]);
    let commands = part.commands.clone();
    let request = allsmith_session::ChangeRequest { actor: Actor::User, base_revision: None, commands, label: None };
    session.apply(request).unwrap();
    session.save().unwrap();
    let target = ExportTarget::Model(ModelRef::Part(part.part));
    let write = |actor, path: &str| export(&session, actor, target, ExportFormat::Step, path, true);
    let mut messages = Vec::new();
    for path in ["NUL", "a?.step", "trailing."] {
        let error = write(Actor::User, path).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidArgs, "{path}");
        messages.push(error.message);
        assert_eq!(
            code(session.import_step(Actor::User, None, Path::new(path), None)),
            ErrorCode::InvalidArgs,
            "{path}"
        );
    }
    for own_folder in ["parts/a.step", "imports/a.step", ".allsmith/a.step"] {
        let error = write(Actor::Agent, own_folder).unwrap_err();
        assert_eq!(error.code, ErrorCode::PathOutsideProject, "{own_folder}");
        messages.push(error.message);
    }
    let missing = session.import_step(Actor::User, None, Path::new("gone.step"), None).unwrap_err();
    assert_eq!(missing.code, ErrorCode::NotFound);
    messages.push(missing.message);
    assert!(messages.iter().all(|message| !message.contains("os error")), "{messages:?}");
    assert!(write(Actor::Agent, "out.step").unwrap().ends_with("out.step"));
}

/// The STL file of a part, as one of several.
fn stl(part: PartId, path: &str, overwrite: bool) -> ExportRequest {
    let (actor, format) = (Actor::User, ExportFormat::Stl);
    let target = ExportTarget::Model(ModelRef::Part(part));
    ExportRequest { actor, target, format, path: path.into(), overwrite, despite_problems: false }
}

#[test]
fn t_session_93_each_of_several_parts_gets_the_file_that_it_gets_alone() {
    let rig = Rig::app();
    let [nose, plate] = [("Nose", 30.0), ("Plate", 40.0)].map(|(name, width)| rig.add_box(name, [width, 20.0, 10.0]));
    let requests = [stl(nose.part, "all/Nose.stl", false), stl(plate.part, "all/Plate.stl", false)];
    let exported = rig.session.export_all(&requests).unwrap();
    assert_eq!(
        exported.iter().map(|one| &*one.path).collect::<Vec<_>>(),
        ["all/Nose.stl", "all/Plate.stl"].map(Path::new)
    );
    for (part, name) in [(nose.part, "Nose"), (plate.part, "Plate")] {
        rig.session.export(stl(part, "alone.stl", true)).unwrap();
        let together = rig.repository.export(format!("all/{name}.stl")).unwrap();
        assert!(String::from_utf8_lossy(&together).contains(name));
        assert_eq!(together, rig.repository.export("alone.stl").unwrap());
    }
}

#[test]
fn t_session_93_one_part_that_cannot_be_exported_keeps_all_files_back() {
    let rig = Rig::app();
    let nose = rig.add_box("Nose", [30.0, 20.0, 10.0]).part;
    let (empty, gone) = (PartId::new(), PartId::new());
    rig.user(vec![Command::AddPart { id: empty, name: "Empty".into() }]).unwrap();
    let refused = |other| {
        let error = rig.session.export_all(&[stl(nose, "Nose.stl", true), stl(other, "b.stl", true)]).unwrap_err();
        assert_eq!(rig.repository.export("Nose.stl"), None);
        error
    };
    let error = refused(empty);
    assert_eq!((error.code, &*error.message), (ErrorCode::InvalidArgs, "Empty: the model has no geometry to export"));
    assert_eq!(error.details, json!({ "target": { "type": "model", "id": { "type": "part", "id": empty } } }));
    assert_eq!(refused(gone).code, ErrorCode::NotFound);
    rig.kernel.fail_next(KernelError::Timeout);
    let error = refused(nose);
    assert_eq!(error.code, ErrorCode::KernelTimeout);
    assert!(error.message.starts_with("Nose: "), "{error}");
}

#[test]
fn t_session_93_files_that_are_there_or_cannot_be_written_are_named() {
    let rig = Rig::app();
    let [nose, plate] = ["Nose", "Plate"].map(|name| rig.add_box(name, [30.0, 20.0, 10.0]));
    rig.session.export(stl(nose.part, "Nose.stl", false)).unwrap();
    let old = rig.repository.export("Nose.stl").unwrap();
    rig.user(vec![resize(&nose, 12.0)]).unwrap();
    let both = |overwrite| [stl(plate.part, "Plate.stl", overwrite), stl(nose.part, "Nose.stl", overwrite)];

    let error = rig.session.export_all(&both(false)).unwrap_err();
    assert_eq!(error.code, ErrorCode::FileExists);
    assert!(error.message.contains("Nose.stl"), "{error}");
    assert_eq!(rig.repository.export("Nose.stl").unwrap(), old);
    assert!(rig.repository.export("Plate.stl").is_some(), "those before it are written");
    assert_eq!(error.details["written"], json!(["Plate.stl"]));
    rig.session.export_all(&both(true)).unwrap();
    assert_ne!(rig.repository.export("Nose.stl").unwrap(), old);

    rig.repository.fail_saves(true);
    let error = rig.session.export_all(&both(true)).unwrap_err();
    assert_eq!(error.code, ErrorCode::SaveFailed);
    assert!(error.message.contains("Plate.stl"), "{error}");
    assert!(error.details["written"].is_null(), "{error:?}");
}

#[test]
fn t_session_93_all_files_show_the_project_at_one_revision() {
    let rig = Rig::app();
    let [nose, plate] = ["Nose", "Plate"].map(|name| rig.add_box(name, [30.0, 20.0, 10.0]));
    let first = rig.kernel.hold_next_export();
    thread::scope(|scope| {
        let export =
            scope.spawn(|| rig.session.export_all(&[stl(nose.part, "n.stl", false), stl(plate.part, "p.stl", false)]));
        first.wait();
        rig.user(vec![resize(&plate, 99.0)]).unwrap();
        first.release();
        export.join().unwrap().unwrap();
    });
    let plate = String::from_utf8(rig.repository.export("p.stl").unwrap()).unwrap();
    assert!(plate.contains("10.0]") && !plate.contains("99.0"), "{plate}");
}

/// Several boards that are exported at once.
struct Boards {
    rig: Rig,
    ids: Vec<BoardId>,
}

impl Boards {
    /// Those with two resistors have four errors, because nothing joins the pins.
    fn new(named: &[(&str, bool)]) -> Self {
        let rig = Rig::app();
        let add = |(name, has_resistors): &(&str, bool)| {
            let resistors: &[&str] = if *has_resistors { &["R1", "R2"] } else { &[] };
            let sample = Sample::new().with("R", resistors);
            let board = Board { name: (*name).to_owned(), ..sample.board() };
            let id = board.id;
            rig.user(electronics(&sample, board)).unwrap();
            id
        };
        let ids = named.iter().map(add).collect();
        Self { rig, ids }
    }

    fn targets(&self) -> Vec<ExportTarget> {
        self.ids.iter().copied().map(ExportTarget::Board).collect()
    }

    /// To the folders or files "0", "1" and so on.
    fn export(
        &self,
        format: ExportFormat,
        overwrite: bool,
        despite_problems: bool,
    ) -> Result<Vec<Exported>, SessionError> {
        let request = |(at, target)| ExportRequest {
            actor: Actor::User,
            target,
            format,
            path: at_place(at),
            overwrite,
            despite_problems,
        };
        let requests: Vec<_> = self.targets().into_iter().enumerate().map(request).collect();
        self.rig.session.export_all(&requests)
    }

    fn check(&self, format: ExportFormat, despite_problems: bool) -> Result<(), SessionError> {
        self.rig.session.view().check_exports(&self.targets(), format, despite_problems)
    }

    /// Of which boards there are files.
    fn written(&self) -> Vec<bool> {
        let is_there = |path: PathBuf| self.rig.repository.export(path).is_some();
        let places = (0..self.ids.len()).map(at_place);
        places.map(|place| is_there(place.clone()) || is_there(place.join("gerbers.zip"))).collect()
    }
}

fn at_place(at: usize) -> PathBuf {
    PathBuf::from(at.to_string())
}

const BOTH_FOR_MAKERS: [ExportFormat; 2] = [ExportFormat::Jlcpcb, ExportFormat::Fabrication];

#[test]
fn t_session_94_each_of_several_boards_says_what_to_order_for_it() {
    for format in BOTH_FOR_MAKERS {
        let boards = Boards::new(&[("Main", false), ("Power", false)]);
        let copper_thickness = CopperThickness { outer: Length::from_um(70), ..CopperThickness::USUAL };
        let (copper_layers, thickness) = (2, Length::from_um(1_600));
        let edits = vec![BoardEdit::SetLayers { copper_layers, thickness, copper_thickness }];
        boards.rig.user(vec![Command::EditBoard { board: boards.ids[1], edits }]).unwrap();
        boards.check(format, false).unwrap();
        assert_eq!(boards.written(), [false, false], "a check writes nothing");
        let exported = boards.export(format, false, false).unwrap();
        assert_eq!(exported.iter().map(|one| one.path.clone()).collect::<Vec<_>>(), [0, 1].map(at_place));
        let copper = exported.iter().map(|one| one.copper.unwrap().outer.thickness);
        assert_eq!(copper.collect::<Vec<_>>(), [35, 70].map(Length::from_um));
        assert_eq!(boards.written(), [true, true]);
    }
}

#[test]
fn t_session_94_the_errors_of_all_boards_are_told_at_once() {
    for format in BOTH_FOR_MAKERS {
        let boards = Boards::new(&[("Main", true), ("Sub", false), ("Power", true)]);
        for refused in [boards.check(format, false).unwrap_err(), boards.export(format, false, false).unwrap_err()] {
            assert_eq!(refused.code, ErrorCode::BoardHasProblems);
            assert!(refused.message.contains("Main: ") && refused.message.contains("Power: "), "{refused}");
            let told = refused.details["boards"].as_array().unwrap();
            let named: Vec<_> = told.iter().map(|board| board["target"].clone()).collect();
            assert_eq!(named, [0, 2].map(|at| json!({ "type": "board", "id": boards.ids[at] })));
            for board in told {
                assert_eq!((&board["total"], &board["problems"][0]["rule"]), (&json!(4), &json!("pin_not_connected")));
            }
        }
        assert_eq!(boards.written(), [false; 3]);
        boards.check(format, true).unwrap();
        boards.export(format, false, true).unwrap();
        assert_eq!(boards.written(), [true; 3]);
    }
}

#[test]
fn t_session_94_one_board_that_cannot_be_made_keeps_all_files_back() {
    for format in BOTH_FOR_MAKERS {
        let mut boards = Boards::new(&[("Main", true), ("Sub", false)]);
        let refused = |boards: &Boards, code, message: &str| {
            for refused in [boards.check(format, false).unwrap_err(), boards.export(format, true, false).unwrap_err()] {
                assert_eq!(refused.code, code, "{refused}");
                assert!(refused.message.starts_with(message), "{refused}");
            }
            assert!(!boards.written().contains(&true));
        };
        let edits = vec![BoardEdit::SetOutline { outline: BoardOutline::None }];
        boards.rig.user(vec![Command::EditBoard { board: boards.ids[1], edits }]).unwrap();
        refused(&boards, ErrorCode::NoOutline, "Sub: ");
        boards.ids[1] = BoardId::new();
        refused(&boards, ErrorCode::NotFound, "");
    }
}

#[test]
fn t_session_94_no_folder_is_replaced_unless_all_can_be() {
    let boards = Boards::new(&[("Main", false), ("Sub", false)]);
    boards.export(ExportFormat::Jlcpcb, false, false).unwrap();
    for file in ["gerbers.zip", "bom.csv", "cpl.csv"] {
        boards.rig.repository.remove_export(at_place(0).join(file));
    }
    let error = boards.export(ExportFormat::Jlcpcb, false, false).unwrap_err();
    assert_eq!(error.code, ErrorCode::FileExists);
    assert_eq!(boards.written(), [false, true], "the first one waits for the second");
    boards.export(ExportFormat::Jlcpcb, true, false).unwrap();
    assert_eq!(boards.written(), [true, true]);
}

#[test]
fn t_session_94_what_is_there_already_is_told_when_a_later_file_is_refused() {
    let boards = Boards::new(&[("Main", false), ("Sub", false)]);
    boards.export(ExportFormat::Fabrication, false, false).unwrap();
    boards.rig.repository.remove_export(at_place(0));
    let error = boards.export(ExportFormat::Fabrication, false, false).unwrap_err();
    assert_eq!((error.code, &error.details["written"]), (ErrorCode::FileExists, &json!(["0"])));
    assert_eq!(boards.written(), [true, true]);
}
