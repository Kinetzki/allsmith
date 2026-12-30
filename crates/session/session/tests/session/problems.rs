//! What the checks find keeps factory files back, unless the user can live with it.

use std::sync::Arc;

use allsmith_doc_model::{BoardId, CircuitId, Command, ComponentId};
use allsmith_electronics_model::{
    AcceptedProblem, BoardEdit, CircuitEdit, Component, CopperLayer, Length, PinUse, Point, Presence, Track, TrackId,
    Via, Wire, WireId,
    testing::{Sample, track, via},
};
use allsmith_session::{
    Actor, CheckedItem, ErrorCode, ExportFormat, ExportRequest, ExportTarget, Problem, SessionError,
    testing::samples::electronics,
};
use serde_json::json;

use crate::common::{Rig, code};

/// R1 and R2 side by side: pin 1 to pin 1 around the top, pin 2 to pin 2 around the bottom.
///
/// Nothing is wrong with them until a test spoils something.
struct Bench {
    rig: Rig,
    sample: Sample,
    circuit: CircuitId,
    board: BoardId,
    bottom: Vec<TrackId>,
}

fn points<const N: usize>(corners: [[i64; 2]; N]) -> [Point; N] {
    corners.map(|[x, y]| Point::um(x, y))
}

impl Bench {
    fn new() -> Self {
        let sample = Sample::new()
            .with("R", &["R1", "R2"])
            .connect("A", &[("R1", "1"), ("R2", "1")])
            .connect("B", &[("R1", "2"), ("R2", "2")]);
        let mut board = sample.board();
        let top = points([[9_175, 15_000], [9_175, 18_000], [19_175, 18_000], [19_175, 15_000]]);
        let bottom = points([[10_825, 15_000], [10_825, 12_000], [20_825, 12_000], [20_825, 15_000]]);
        board.tracks = track("A", CopperLayer::FRONT, &top);
        let bottom = track("B", CopperLayer::FRONT, &bottom);
        let bottom_ids = bottom.iter().map(|track| track.id).collect();
        board.tracks.extend(bottom);
        let (circuit, id) = (sample.circuit.id, board.id);
        let rig = Rig::app();
        rig.user(electronics(&sample, board)).unwrap();
        Self { rig, sample, circuit, board: id, bottom: bottom_ids }
    }

    fn on_board(&self, edit: BoardEdit) -> Command {
        Command::EditBoard { board: self.board, edits: vec![edit] }
    }

    fn in_circuit(&self, edits: Vec<CircuitEdit>) -> Command {
        Command::EditCircuit { circuit: self.circuit, edits }
    }

    fn id_of(&self, reference: &str) -> ComponentId {
        self.sample.id_of(reference)
    }

    fn problems(&self, item: CheckedItem) -> Vec<Problem> {
        self.rig.session.view().settled_problems(item).unwrap().problems
    }

    fn export(&self, despite_problems: bool) -> Result<(), SessionError> {
        let request = ExportRequest {
            actor: Actor::Agent,
            target: ExportTarget::Board(self.board),
            format: ExportFormat::Fabrication,
            path: "board.zip".into(),
            overwrite: true,
            despite_problems,
        };
        self.rig.session.export(request).map(drop)
    }

    fn is_written(&self) -> bool {
        self.rig.repository.export("board.zip").is_some()
    }
}

fn delete_tracks(tracks: Vec<TrackId>) -> BoardEdit {
    let (vias, areas, texts, drawings, loose) = Default::default();
    BoardEdit::Delete { tracks, vias, areas, texts, drawings, loose }
}

fn lay(tracks: Vec<Arc<Track>>, vias: Vec<Arc<Via>>) -> BoardEdit {
    let tracks = tracks.into_iter().map(Arc::unwrap_or_clone).collect();
    BoardEdit::Lay { tracks, vias: vias.into_iter().map(Arc::unwrap_or_clone).collect() }
}

fn rules(problems: &[Problem]) -> Vec<&str> {
    problems.iter().map(|problem| &*problem.rule).collect()
}

#[test]
fn t_session_23_a_board_with_errors_gives_no_factory_files_unless_asked_to() {
    let bench = Bench::new();
    assert_eq!(rules(&bench.problems(CheckedItem::Board(bench.board))), [""; 0]);
    bench.export(false).unwrap();
    assert!(bench.is_written());

    let without_a_track = |bench: &Bench| delete_tracks(bench.bottom.clone());
    let with_stricter_rules = |bench: &Bench| {
        let mut rules = bench.rig.session.view().board(bench.board).unwrap().board.rules.clone();
        rules.minimum.clearance = Length::from_um(2_000);
        BoardEdit::SetRules { rules }
    };
    let without_a_place = |bench: &Bench| BoardEdit::TakeOff { components: vec![bench.id_of("R2")] };
    let spoil: [&dyn Fn(&Bench) -> BoardEdit; 3] = [&without_a_track, &with_stricter_rules, &without_a_place];
    for (expected, spoil) in ["unconnected_items", "clearance", "not_placed"].into_iter().zip(spoil) {
        let bench = Bench::new();
        bench.rig.user(vec![bench.on_board(spoil(&bench))]).unwrap();
        let refused = bench.export(false).unwrap_err();
        assert_eq!(refused.code, ErrorCode::BoardHasProblems, "{expected}");
        let named = refused.details["problems"].as_array().unwrap();
        assert!(named.iter().any(|problem| problem["rule"] == expected), "{expected}: {}", refused.details);
        assert!(refused.details["total"].as_u64().unwrap() >= named.len() as u64);
        assert!(!bench.is_written(), "{expected}");
        bench.export(true).unwrap();
        assert!(bench.is_written(), "{expected}");
    }
}

#[test]
fn t_session_23_warnings_and_accepted_errors_block_nothing() {
    let bench = Bench::new();
    let item = CheckedItem::Board(bench.board);
    let loose_end = track("B", CopperLayer::FRONT, &points([[15_000, 12_000], [15_000, 8_000]]));
    let mut spoiled = vec![loose_end[0].id];
    bench.rig.user(vec![bench.on_board(lay(loose_end, Vec::new()))]).unwrap();
    assert_eq!(rules(&bench.problems(item)), ["track_dangling"]);
    bench.export(false).unwrap();

    spoiled.push(bench.bottom[1]);
    bench.rig.user(vec![bench.on_board(delete_tracks(spoiled))]).unwrap();
    assert_eq!(code(bench.export(false)), ErrorCode::BoardHasProblems);
    let errors = || bench.problems(item).into_iter().filter(|problem| problem.rule == "unconnected_items");
    let session = &bench.rig.session;
    assert_eq!(errors().count(), 1);
    let error = errors().next().unwrap();
    let accept = |items: &[String], note: &str| session.accept_problem(item, &error.rule, items, note.to_owned());
    assert_eq!(code(accept(&error.items, "")), ErrorCode::InvalidArgs, "a note is needed");
    assert_eq!(code(accept(&["track:gone".to_owned()], "never there")), ErrorCode::NotFound);
    let turned_around: Vec<_> = error.items.iter().rev().cloned().collect();
    accept(&turned_around, "a wire bridge").unwrap();
    assert_eq!(errors().next().unwrap().note.as_deref(), Some("a wire bridge"));
    bench.export(false).unwrap();
    let counts = session.view().problem_counts().into_iter().find(|counts| counts.item == item).unwrap();
    assert_eq!((counts.errors, counts.accepted), (0, 1));

    session.take_back_accepted(item, error.rule.clone(), error.items.clone()).unwrap();
    assert_eq!(code(bench.export(false)), ErrorCode::BoardHasProblems);
    session.undo(Actor::User, None).unwrap();
    bench.export(false).unwrap();
}

#[test]
fn t_drc_22_a_narrow_track_that_was_accepted_stays_accepted() {
    let bench = Bench::new();
    let item = CheckedItem::Board(bench.board);
    let session = &bench.rig.session;
    let carry = |current: f64| {
        let mut rules = session.view().board(bench.board).unwrap().board.rules.clone();
        rules.default.current = Some(current.try_into().unwrap());
        bench.rig.user(vec![bench.on_board(BoardEdit::SetRules { rules })]).unwrap();
    };
    let narrow = || {
        let problems = bench.problems(item);
        let narrow = problems.into_iter().filter(|problem| problem.rule == "track_too_narrow_for_current");
        narrow.map(|problem| (problem.items, problem.note)).collect::<Vec<_>>()
    };
    assert_eq!(narrow(), []);
    carry(5.0);
    let [(of_a, None), (of_b, None)] = &narrow()[..] else { panic!("one for each net: {:?}", narrow()) };
    session.accept_problem(item, "track_too_narrow_for_current", of_b, "only for a moment".into()).unwrap();
    let accepted = [(of_a.clone(), None), (of_b.clone(), Some("only for a moment".into()))];
    assert_eq!(narrow(), accepted);
    let more = track("B", CopperLayer::FRONT, &points([[20_825, 12_000], [30_000, 12_000]]));
    bench.rig.user(vec![bench.on_board(lay(more, Vec::new()))]).unwrap();
    carry(6.0);
    assert_eq!(narrow(), accepted);
    bench.export(false).unwrap();
}

#[test]
fn t_session_24_an_agent_does_not_decide_what_is_acceptable() {
    let bench = Bench::new();
    let items = vec![format!("track:{}", bench.bottom[0])];
    let (rule, looks, note) = ("track_width".into(), "as it was".into(), "fine".into());
    let problem = AcceptedProblem { rule, items: items.clone(), looks, note };
    let accept = bench.on_board(BoardEdit::AcceptProblem { problem: problem.clone() });
    bench.rig.user(vec![accept.clone()]).unwrap();
    let before = bench.rig.fingerprint();
    let commands = [
        accept,
        bench.on_board(BoardEdit::TakeBackAccepted { rule: "track_width".into(), items }),
        bench.in_circuit(vec![CircuitEdit::AcceptProblem { problem }]),
    ];
    for command in commands {
        assert_eq!(code(bench.rig.agent(bench.rig.base(), vec![command.clone()])), ErrorCode::NotAllowed);
        let script = bench
            .rig
            .session
            .transaction(Actor::Agent, bench.rig.base(), "Script", |transaction| transaction.apply(vec![command]));
        assert_eq!(code(script), ErrorCode::NotAllowed);
        assert_eq!(bench.rig.fingerprint(), before);
    }
}

#[test]
fn t_session_31_errors_of_the_schematic_block_the_factory_files_too() {
    let bench = Bench::new();
    let presence = Presence { on_board: false, ..Presence::default() };
    let new = Component { presence, footprint: None, ..bench.sample.component("R", "R3") };
    let id = new.id;
    bench.rig.user(vec![bench.in_circuit(vec![CircuitEdit::AddComponent { component: new }])]).unwrap();
    let item = CheckedItem::Circuit(bench.circuit);
    assert_eq!(rules(&bench.problems(CheckedItem::Board(bench.board))), [""; 0]);
    assert_eq!(rules(&bench.problems(item)), ["pin_not_connected"; 2]);
    let refused = bench.export(false).unwrap_err();
    assert_eq!((refused.code, &refused.details["total"]), (ErrorCode::BoardHasProblems, &json!(2)));
    assert_eq!(refused.details["problems"][0]["rule"], "pin_not_connected");

    let names = [("1", "C"), ("2", "D")].map(|(pin, net)| (pin.to_owned(), Some(PinUse::net(net.into()))));
    let edit = CircuitEdit::SetPins { component: id, pins: names.into() };
    bench.rig.user(vec![bench.in_circuit(vec![edit])]).unwrap();
    assert_eq!(rules(&bench.problems(item)), ["isolated_pin_label"; 2], "names that lead to a single pin");
    bench.export(false).unwrap();
}

#[test]
fn t_session_22_a_new_track_or_via_that_breaks_a_rule_is_refused() {
    let bench = Bench::new();
    // The track at the bottom is 0.2 mm wide and runs at 12 mm.
    let along = |y: i64| track("A", CopperLayer::FRONT, &points([[13_000, y], [17_000, y]]));
    let before = bench.rig.fingerprint();
    let too_close = bench.on_board(lay(along(12_300), Vec::new()));
    let on_top = bench.on_board(lay(Vec::new(), vec![via("A", Point::um(15_000, 12_000))]));
    let session = &bench.rig.session;
    let script = |command: Command| {
        let change = |transaction: &mut allsmith_session::Transaction<'_>| transaction.apply(vec![command]);
        session.transaction(Actor::Agent, bench.rig.base(), "Script", change).map(|(_, outcome)| outcome)
    };
    let results = [
        bench.rig.user(vec![too_close.clone()]),
        bench.rig.agent(bench.rig.base(), vec![too_close.clone()]),
        script(too_close),
    ];
    for result in results {
        let refused = result.unwrap_err();
        assert_eq!((refused.code, &refused.details["total"]), (ErrorCode::RuleBroken, &json!(1)));
        let problem = &refused.details["problems"][0];
        assert_eq!(
            (&problem["rule"], &problem["sizes"]),
            (&json!("clearance"), &json!({ "measured": 0.1, "needed": 0.2 }))
        );
        assert_eq!(problem["items"][1], json!(format!("track:{}", bench.bottom[1])), "what is in the way");
        assert_eq!(bench.rig.fingerprint(), before);
    }
    assert_eq!(code(bench.rig.user(vec![on_top])), ErrorCode::RuleBroken);
    assert_eq!(bench.rig.fingerprint(), before);

    let next_to_it = along(12_500);
    bench.rig.user(vec![bench.on_board(lay(next_to_it.clone(), Vec::new()))]).unwrap();
    let before = bench.rig.fingerprint();
    let wider = |width: i64| vec![Arc::new(Track { width: Length::from_um(width), ..(*next_to_it[0]).clone() })];
    let refused = bench.rig.user(vec![bench.on_board(lay(wider(500), Vec::new()))]).unwrap_err();
    assert_eq!((refused.code, bench.rig.fingerprint()), (ErrorCode::RuleBroken, before), "wider counts as laid");
    bench.rig.user(vec![bench.on_board(lay(wider(400), Vec::new()))]).unwrap();
}

#[test]
fn t_session_21_the_answer_names_both_nets() {
    let bench = Bench::new();
    let place = bench.sample.circuit.components[0].units[0];
    let pins = &bench.sample.symbol("R").units[0].pins;
    let [from, to] = [0, 1].map(|index| place.frame().point(pins[index].at));
    let wire = Wire { id: WireId::new(), from, to };
    let (labels, supplies, texts) = Default::default();
    let draw = CircuitEdit::Draw { page: place.page, wires: vec![wire], labels, supplies, texts };
    let before = bench.rig.fingerprint();
    let refused = bench.rig.user(vec![bench.in_circuit(vec![draw.clone()])]).unwrap_err();
    assert_eq!((refused.code, &refused.details), (ErrorCode::NetsWouldJoin, &json!({ "names": ["A", "B"] })));
    assert_eq!(bench.rig.fingerprint(), before);

    let rename = CircuitEdit::RenameNet { from: "B".into(), to: "A".into(), joins: true };
    bench.rig.user(vec![bench.in_circuit(vec![rename, draw])]).unwrap();
    let state = bench.rig.session.view().circuit(bench.circuit).unwrap();
    assert_eq!(state.netlist.nets().iter().map(|net| net.name.to_string()).collect::<Vec<_>>(), ["A"]);
}
