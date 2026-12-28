//! Copper areas come after the rest, once for each version of a board (A134).

use std::{
    sync::{
        Arc, Barrier, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

use allsmith_doc_model::Project;
use allsmith_electronics_builder::{BoardVersion, ElectronicsState, SolveSketch, follow_and_update, update};
use allsmith_electronics_model::{
    Area, AreaFill, AreaId, AreaKind, Board, CopperLayer, Layer, Point, Via, ViaRings,
    testing::{Sample, track, via},
};
use allsmith_electronics_state::BoardState;

/// Of parts that have none.
const NO_SKETCHES: SolveSketch<'static> = &|_, _| Err("there is none".to_owned());

/// Three resistors whose first pins share `GND`, and an area of that net over the front of the whole board.
fn project() -> Project {
    let names = ["R1", "R2", "R3"];
    let sample = Sample::new().with("R", &names).connect("GND", &names.map(|name| (name, "1")));
    let mut board = sample.board();
    board.areas.push(Arc::new(Area {
        id: AreaId::new(),
        name: String::new(),
        layers: [Layer::Copper(CopperLayer::FRONT)].into_iter().collect(),
        outline: [[0, 0], [50_000, 0], [50_000, 30_000], [0, 30_000]].map(|[x, y]| Point::um(x, y)).into(),
        cutouts: Vec::new(),
        kind: AreaKind::Copper { net: Some("GND".into()), priority: 0, fill: AreaFill::default() },
    }));
    let mut project = Project::new("Test");
    project.circuits.push(Arc::new(sample.circuit.clone()));
    project.symbols.clone_from(&sample.symbols);
    project.footprints.clone_from(&sample.footprints);
    project.boards.push(Arc::new(board));
    project
}

fn version(state: &ElectronicsState) -> &BoardVersion {
    state.boards.values().next().expect("there is one board")
}

fn settled(state: &ElectronicsState) -> Arc<BoardState> {
    Arc::clone(version(state).settle(&|| true).expect("it is wanted"))
}

/// A foreign track from edge to edge between two resistors, further to the right each time.
fn cut(project: &mut Project, column: i64) {
    let board: &mut Board = Arc::make_mut(&mut project.boards[0]);
    let x = 12_000 + 100 * column;
    board.tracks = track("SDA", CopperLayer::FRONT, &[Point::um(x, 1_000), Point::um(x, 29_000)]);
}

#[test]
fn t_elbuild_06_a_change_shows_at_once_and_its_areas_later() {
    let mut project = project();
    let first = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let shown = Arc::clone(version(&first).state());
    assert_eq!((shown.is_settled, shown.areas.len(), shown.open_connections.len()), (false, 0, 2));
    let done = settled(&first);
    assert_eq!((done.is_settled, done.areas.len(), done.open_connections.len()), (true, 1, 0), "the area joins them");
    assert!(Arc::ptr_eq(&done, version(&first).state()), "from now on everyone sees it");
    assert!(Arc::ptr_eq(&done, &settled(&first)), "it is worked out once");

    cut(&mut project, 0);
    let second = follow_and_update(&mut project, &first, NO_SKETCHES).unwrap();
    let shown = version(&second).state();
    assert!(!shown.is_settled && Arc::ptr_eq(&shown.areas[0], &done.areas[0]), "until then with the areas from before");
    assert_eq!(shown.board.tracks.len(), 1);
    assert_ne!(settled(&second).areas, done.areas);
}

#[test]
fn t_elbuild_06_rings_of_vias_are_known_before_the_areas_are_filled() {
    let mut project = project();
    let mut via = Via::clone(&via("GND", Point::um(30_000, 15_000)));
    via.rings = ViaRings::Joined;
    let id = via.id;
    Arc::make_mut(&mut project.boards[0]).vias.push(Arc::new(via));
    let state = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let bare = [(id, [Layer::Copper(CopperLayer::BACK)].into_iter().collect())].into();
    assert_eq!(version(&state).state().bare_vias, bare);
    assert_eq!(settled(&state).bare_vias, bare);
}

#[test]
fn t_elbuild_06_only_the_last_of_many_changes_counts() {
    let mut project = project();
    let mut state = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let first = settled(&state);
    let mut dropped = Vec::new();
    for column in 0..20 {
        cut(&mut project, column);
        state = follow_and_update(&mut project, &state, NO_SKETCHES).unwrap();
        // Somebody starts with it, but the next change is already there.
        if column < 19 {
            assert!(version(&state).settle(&|| false).is_none());
            assert_eq!(version(&state).state().areas, first.areas);
        }
        dropped.push(state.clone());
    }
    let last = settled(&state);
    let from_nothing = settled(&update(&project, &ElectronicsState::default(), NO_SKETCHES));
    assert_eq!(last.areas, from_nothing.areas);
    assert!(dropped[..19].iter().all(|state| !version(state).state().is_settled));
}

#[test]
fn a_version_can_still_settle_when_a_later_one_is_there() {
    let mut project = project();
    let first = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    cut(&mut project, 0);
    let second = follow_and_update(&mut project, &first, NO_SKETCHES).unwrap();
    first.make_way(&second);
    let (first, second) = (settled(&first), settled(&second));
    assert_eq!((first.areas.len(), first.open_connections.len()), (1, 0));
    assert_ne!(first.areas, second.areas);
}

#[test]
fn t_elbuild_06_whoever_comes_second_waits_for_the_first() {
    let project = project();
    let state = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let results: Vec<_> = thread::scope(|scope| {
        let ask = || scope.spawn(|| settled(&state));
        let threads: Vec<_> = (0..4).map(|_| ask()).collect();
        threads.into_iter().map(|thread| thread.join().unwrap()).collect()
    });
    assert!(results.iter().all(|result| Arc::ptr_eq(result, &results[0])));
}

#[test]
fn t_elbuild_06_whoever_waits_for_another_one_can_give_up() {
    let project = project();
    let state = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let (begun, is_first) = (Barrier::new(2), AtomicBool::new(true));
    let (give_up, given_up) = mpsc::channel();
    let given_up = Mutex::new(given_up);
    let slow = || {
        if is_first.swap(false, Ordering::SeqCst) {
            begun.wait();
            // In vain when nobody gives up before the work is done.
            let _ = given_up.lock().unwrap().recv_timeout(Duration::from_secs(10));
        }
        true
    };
    thread::scope(|scope| {
        let first = scope.spawn(|| version(&state).settle(&slow).is_some());
        begun.wait();
        assert!(version(&state).settle(&|| false).is_none());
        give_up.send(()).unwrap();
        assert!(first.join().unwrap());
    });
}

#[test]
fn a_panic_does_not_block_the_next_one() {
    let project = project();
    let state = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let is_first = AtomicBool::new(true);
    let failing = || if is_first.swap(false, Ordering::SeqCst) { panic!("a listener failed") } else { true };
    let run = std::panic::AssertUnwindSafe(|| version(&state).settle(&failing).is_some());
    assert!(std::panic::catch_unwind(run).is_err());
    assert!(settled(&state).is_settled);
}

#[test]
fn an_area_that_is_gone_or_has_another_net_takes_its_old_copper_along() {
    let mut project = project();
    let first = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let done = settled(&first);
    let mut renamed = project.clone();
    let area = Arc::make_mut(&mut Arc::make_mut(&mut renamed.boards[0]).areas[0]);
    area.kind = AreaKind::Copper { net: Some("PE".into()), priority: 0, fill: AreaFill::default() };
    let shown = Arc::clone(version(&update(&renamed, &first, NO_SKETCHES)).state());
    assert_eq!((&shown.areas[0].net, &shown.areas[0].pieces), (&Some("PE".into()), &done.areas[0].pieces));

    Arc::make_mut(&mut project.boards[0]).areas.clear();
    assert_eq!(version(&update(&project, &first, NO_SKETCHES)).state().areas, []);
}
