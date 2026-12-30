//! Copper areas follow a change in the background (A134).

use std::{
    sync::{
        Arc, Mutex,
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use allsmith_doc_model::{AssemblyId, BoardId, Command, Instance, InstanceId, Member, Transform};
use allsmith_electronics_model::{
    Area, AreaFill, AreaId, AreaKind, BoardEdit, CopperLayer, Layer, Length, Point,
    testing::{Sample, track},
};
use allsmith_electronics_state::BoardState;
use allsmith_session::{
    Actor, BoardTool, BoardToolRequest, ExportFormat, ExportRequest, ExportTarget, HostMode, SessionEvent,
    testing::samples::electronics,
};

use crate::common::Rig;

const PATIENCE: Duration = Duration::from_secs(60);

/// A complete board with two resistors. An area on the front joins their first pins.
struct Settling {
    rig: Rig,
    board: BoardId,
}

impl Settling {
    fn new() -> Self {
        Self::with_area_on(&[CopperLayer::FRONT])
    }

    fn with_area_on(layers: &[CopperLayer]) -> Self {
        let names = ["R1", "R2"];
        let sample = Sample::new().with("R", &names).connect("GND", &names.map(|name| (name, "1")));
        let mut board = sample.board();
        board.areas.push(Arc::new(Area {
            id: AreaId::new(),
            name: String::new(),
            layers: layers.iter().copied().map(Layer::Copper).collect(),
            outline: [[0, 0], [50_000, 0], [50_000, 30_000], [0, 30_000]].map(|[x, y]| Point::um(x, y)).into(),
            cutouts: Vec::new(),
            kind: AreaKind::Copper { net: Some("GND".into()), priority: 0, fill: AreaFill::default() },
        }));
        let (rig, id) = (Rig::app(), board.id);
        let settling = Self { rig, board: id };
        let events = settling.events();
        until_settled(&events, settling.rig.user(electronics(&sample, board)).unwrap().revision);
        settling
    }

    /// Lays a foreign track through the area and returns the revision.
    fn cut(&self, column: i64) -> u64 {
        self.rig.user(vec![self.cutting(column)]).unwrap().revision
    }

    fn cutting(&self, column: i64) -> Command {
        let x = 12_000 + 100 * column;
        let across = track("SDA", CopperLayer::FRONT, &[Point::um(x, 1_000), Point::um(x, 29_000)]);
        let tracks = across.into_iter().map(Arc::unwrap_or_clone).collect();
        Command::EditBoard { board: self.board, edits: vec![BoardEdit::Lay { tracks, vias: Vec::new() }] }
    }

    fn shown(&self) -> Arc<BoardState> {
        self.rig.session.view().board(self.board).unwrap()
    }

    fn settled(&self) -> Arc<BoardState> {
        self.rig.session.view().settled_board(self.board).unwrap()
    }

    /// Changes the board and keeps the background work busy with the news of it, until the answer is dropped.
    fn hold(&self) -> Sender<()> {
        let (release, released) = mpsc::channel::<()>();
        let (arrive, arrived) = mpsc::channel();
        let released = Mutex::new(released);
        self.rig.session.subscribe(Box::new(move |event| {
            if matches!(event, SessionEvent::Settled { .. }) {
                let _ = arrive.send(());
                // Fails as soon as the other end is gone, and from then on at once.
                let _ = released.lock().unwrap().recv();
            }
        }));
        self.cut(0);
        arrived.recv_timeout(PATIENCE).expect("the first change settles");
        release
    }

    fn events(&self) -> Receiver<SessionEvent> {
        let (sender, receiver) = mpsc::channel();
        self.rig.session.subscribe(Box::new(move |event| drop(sender.send(event.clone()))));
        receiver
    }
}

/// Everything up to the news that this revision is complete.
fn until_settled(events: &Receiver<SessionEvent>, revision: u64) -> Vec<SessionEvent> {
    let mut seen = Vec::new();
    loop {
        let event = events.recv_timeout(PATIENCE).expect("the areas come soon");
        let is_last = matches!(event, SessionEvent::Settled { revision: settled, .. } if settled == revision);
        seen.push(event);
        if is_last {
            return seen;
        }
    }
}

#[test]
fn t_session_25_the_window_has_a_change_before_its_areas() {
    let settling = Settling::new();
    let release = settling.hold();
    let before = settling.shown();
    let events = settling.events();
    let revision = settling.cut(1);
    let shown = settling.shown();
    assert_eq!((shown.board.tracks.len(), shown.is_settled), (2, false));
    assert_eq!(shown.areas, before.areas, "until then with the areas from before");

    drop(release);
    let seen = until_settled(&events, revision);
    assert!(matches!(&seen[..], [.., SessionEvent::Changed { .. }, SessionEvent::Settled { .. }]), "{seen:?}");
    let shown = settling.shown();
    assert!(shown.is_settled && shown.areas != before.areas);
}

#[test]
fn t_session_25_an_agents_reply_and_an_export_wait_for_the_areas() {
    let settling = Settling::new();
    let _held = settling.hold();
    settling.cut(1);
    let settled = settling.settled();
    assert_eq!((settled.board.tracks.len(), settled.is_settled), (2, true));

    settling.cut(2);
    assert!(!settling.shown().is_settled);
    let (target, format) = (ExportTarget::Board(settling.board), ExportFormat::Fabrication);
    let path = "board.zip".into();
    settling
        .rig
        .session
        .export(ExportRequest { actor: Actor::Agent, target, format, path, overwrite: false, despite_problems: true })
        .unwrap();
    assert!(settling.shown().is_settled);
}

/// Of the places 2 mm apart some lie where the area is cut. By the areas from before, vias would be wanted there.
#[test]
fn t_session_124_a_tool_that_goes_by_the_areas_waits_for_them() {
    let stitch = || BoardTool::Stitch { net: "GND".into(), area: None, spacing: Some(Length::from_um(2_000)) };
    // 25 by 15 places without the four at the pads and the 15 along the cut.
    let expected = ["356 vias of GND were added"];

    let settling = Settling::with_area_on(&[CopperLayer::FRONT, CopperLayer::BACK]);
    let _held = settling.hold();
    settling.cut(10);
    assert!(!settling.shown().is_settled);
    let request = BoardToolRequest { actor: Actor::User, base_revision: None, board: settling.board, tool: stitch() };
    let work = settling.rig.session.use_board_tool(request).unwrap();
    assert_eq!((&work.summary[..], work.left_out.len()), (&expected.map(str::to_owned)[..], 0), "{:?}", work.left_out);
    assert_eq!(settling.shown().board.vias.len(), work.done.len());
    settling.rig.session.undo(Actor::User, None).unwrap();
    settling.rig.session.undo(Actor::User, None).unwrap();

    let base = Some(settling.rig.revision());
    let in_script = settling.rig.session.transaction(Actor::Agent, base, "Cut and stitch", |script| {
        script.apply(vec![settling.cutting(10)])?;
        script.use_board_tool(settling.board, &stitch())
    });
    let (work, _) = in_script.unwrap();
    assert_eq!((&work.summary[..], work.left_out.len()), (&expected.map(str::to_owned)[..], 0), "{:?}", work.left_out);
}

#[test]
fn t_session_75_a_picture_in_3d_waits_for_the_areas() {
    let settling = Settling::new();
    let _held = settling.hold();
    settling.cut(1);
    let view = settling.rig.session.view();
    let is_settled = || view.board(settling.board).unwrap().is_settled;
    view.board_scene(settling.board).unwrap().unwrap();
    assert!(!is_settled());
    view.loaded_board_scene(settling.board).unwrap();
    assert!(is_settled());
}

#[test]
fn t_session_75_a_picture_does_without_areas_that_are_not_there_in_time() {
    let settling = Settling::new();
    let _held = settling.hold();
    settling.cut(1);
    settling.rig.session.wait_for_shapes_at_most(Duration::ZERO);
    let picture = settling.rig.session.view().loaded_board_scene(settling.board).unwrap();
    assert_eq!((picture.len(), settling.shown().is_settled), (3, false));
}

#[test]
fn t_session_76_copper_areas_are_seen_as_soon_as_they_are_worked_out() {
    let settling = Settling::new();
    let (board, assembly) = (settling.board, AssemblyId::new());
    let (id, member, placement) = (InstanceId::new(), Member::Board(board), Transform::IDENTITY);
    let instance = Instance { id, name: String::new(), member, grounded: true, placement };
    let put = Command::AddInstance { assembly, instance };
    settling.rig.user(vec![Command::AddAssembly { id: assembly, name: "Case".into() }, put]).unwrap();
    let view = || settling.rig.session.view();
    let plate = || Arc::clone(&view().board_scene(board).unwrap().unwrap()[0].shape);

    let _held = settling.hold();
    settling.cut(1);
    let before = plate();
    assert!(!settling.shown().is_settled);
    let picture = view().exploded_scene(assembly, 0.0).unwrap();
    assert!(settling.shown().is_settled, "a picture for an agent waits for them");
    assert_ne!(picture[0].shape.key(), before.key());
    assert!(Arc::ptr_eq(&picture[0].shape, &plate()));

    let below = track("SDA", CopperLayer::BACK, &[Point::um(12_000, 1_000), Point::um(12_000, 29_000)]);
    let tracks = below.into_iter().map(Arc::unwrap_or_clone).collect();
    let edits = vec![BoardEdit::Lay { tracks, vias: Vec::new() }];
    settling.rig.user(vec![Command::EditBoard { board, edits }]).unwrap();
    let before = plate();
    assert!(!settling.shown().is_settled);
    settling.settled();
    assert!(Arc::ptr_eq(&before, &plate()), "the area on the other side is as it was");
}

#[test]
fn an_undone_change_shows_the_areas_from_before_at_once() {
    let settling = Settling::new();
    let before = settling.settled();
    let _held = settling.hold();
    settling.rig.session.undo(Actor::User, None).unwrap();
    assert!(Arc::ptr_eq(&settling.shown(), &before));
}

#[test]
fn t_elbuild_06_the_last_of_many_changes_ends_up_on_the_board() {
    let settling = Settling::new();
    let events = settling.events();
    let revisions: Vec<_> = (0..20).map(|column| settling.cut(column)).collect();
    let seen = until_settled(&events, revisions[19]);
    let settled = seen.iter().filter_map(|event| match event {
        SessionEvent::Settled { revision, .. } => Some(*revision),
        _ => None,
    });
    assert!(settled.is_sorted_by(|a, b| a < b));
    let shown = settling.shown();
    assert_eq!((shown.board.tracks.len(), shown.is_settled), (20, true));
}

#[test]
fn a_board_settles_after_its_project_was_opened() {
    let settling = Settling::new();
    let areas = settling.settled().areas.clone();
    settling.rig.session.save().unwrap();
    let rig = Rig::reopen(HostMode::App, Arc::clone(&settling.rig.repository)).unwrap();
    let opened = Settling { rig, board: settling.board };
    let started = Instant::now();
    while !opened.shown().is_settled {
        assert!(started.elapsed() < PATIENCE, "nobody works on it");
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(opened.shown().areas, areas);
}

#[test]
fn a_session_can_end_in_the_middle_of_the_work() {
    let settling = Settling::new();
    settling.cut(0);
    drop(settling);
}
