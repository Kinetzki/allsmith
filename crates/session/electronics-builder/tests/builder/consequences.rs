//! What a change means for everything around it.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use allsmith_doc_model::{Command, Project, apply};
use allsmith_electronics_builder::{ElectronicsState, SolveSketch, follow_and_update, update};
use allsmith_electronics_model::{
    Area, AreaFill, AreaId, AreaKind, Board, CircuitEdit, CopperLayer, Layer, Length, NetName, Point,
    testing::{Sample, large, track},
};
use allsmith_electronics_state::{BoardItem, BoardRule, BoardState};

/// Of parts that have none.
const NO_SKETCHES: SolveSketch<'static> = &|_, _| Err("there is none".to_owned());

/// The limits hold for the program that people get. Without its optimizations, the same work takes far longer.
const ALLOWANCE: u32 = if cfg!(debug_assertions) { 5 } else { 1 };

fn project(sample: &Sample, board: Board) -> Project {
    let mut project = Project::new("Test");
    project.circuits.push(Arc::new(sample.circuit.clone()));
    project.symbols.clone_from(&sample.symbols);
    project.footprints.clone_from(&sample.footprints);
    project.boards.push(Arc::new(board));
    project
}

fn settled(state: &ElectronicsState) -> Arc<BoardState> {
    let version = state.boards.values().next().expect("there is one board");
    Arc::clone(version.settle(&|| true).expect("it is wanted"))
}

fn count(state: &BoardState, rule: BoardRule) -> usize {
    state.problems.iter().filter(|problem| problem.rule == rule).count()
}

fn copper_area(net: &str, layer: CopperLayer, [width, height]: [i64; 2]) -> Arc<Area> {
    Arc::new(Area {
        id: AreaId::new(),
        name: String::new(),
        layers: [Layer::Copper(layer)].into_iter().collect(),
        outline: [[0, 0], [width, 0], [width, height], [0, height]].map(|[x, y]| Point::um(x, y)).into(),
        cutouts: Vec::new(),
        kind: AreaKind::Copper { net: Some(net.into()), priority: 0, fill: AreaFill::default() },
    })
}

#[test]
fn t_elbuild_04_a_track_stays_when_its_surroundings_no_longer_fit() {
    let sample = Sample::new().with("R", &["R1", "R2", "R3"]).connect("A", &[("R1", "2"), ("R2", "1")]);
    let sample = sample.connect("B", &[("R3", "1")]);
    let mut board = sample.board();
    board.tracks = track("A", CopperLayer::FRONT, &[Point::um(10_825, 15_000), Point::um(19_175, 15_000)]);
    let item = BoardItem::Track(board.tracks[0].id);
    let project = project(&sample, board);
    let before = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let is_listed = |state: &BoardState| state.problems.iter().any(|problem| problem.items.contains(&item));
    assert!(!is_listed(&settled(&before)));

    type Change<'a> = &'a dyn Fn(&mut Board);
    let cases: [(&str, Change<'_>); 2] = [
        ("a component comes too close", &|board| {
            Arc::make_mut(&mut board.placements[2]).at = Point::um(15_000, 15_700);
        }),
        ("the rule gets stricter", &|board| board.rules.minimum.clearance = Length::from_um(3_000)),
    ];
    for (what, change) in cases {
        let mut project = project.clone();
        change(Arc::make_mut(&mut project.boards[0]));
        let after = follow_and_update(&mut project, &before, NO_SKETCHES).unwrap();
        let state = settled(&after);
        assert_eq!(state.board.tracks, project.boards[0].tracks);
        assert_eq!(state.board.tracks.len(), 1, "{what}");
        assert!(is_listed(&state), "{what}: {:?}", state.problems);
    }
}

#[test]
fn t_seam_38_an_area_gives_way_to_a_foreign_track_and_the_problems_fit() {
    let names = ["R1", "R2", "R3"];
    let sample = Sample::new().with("R", &names).connect("GND", &names.map(|name| (name, "1")));
    let mut board = sample.board();
    board.areas.push(copper_area("GND", CopperLayer::FRONT, [50_000, 30_000]));
    let mut project = project(&sample, board);
    let before = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let whole = settled(&before);
    assert_eq!((whole.areas[0].pieces.len(), count(&whole, BoardRule::UnconnectedItems)), (1, 0));

    // From edge to edge between R1 and the other two.
    let [from, to] = [Point::um(15_000, 1_000), Point::um(15_000, 29_000)];
    Arc::make_mut(&mut project.boards[0]).tracks = track("SDA", CopperLayer::FRONT, &[from, to]);
    let after = follow_and_update(&mut project, &before, NO_SKETCHES).expect("an area is no obstacle");
    let cut = settled(&after);
    assert_eq!(cut.areas[0].pieces.len(), 2);
    // Half a track and the distance that the area keeps.
    let needed = Length::from_um(100 + 500).nm();
    let corners = cut.areas[0].pieces.iter().flat_map(|piece| piece.rings().flatten());
    let beside = corners.filter(|corner| (from.y..=to.y).contains(&corner.y));
    assert!(beside.map(|corner| (corner.x - from.x).abs()).all(|distance| distance >= needed));
    assert_eq!(count(&cut, BoardRule::UnconnectedItems), 1, "R1 is alone now: {:?}", cut.problems);
    assert_eq!((count(&cut, BoardRule::Clearance), count(&cut, BoardRule::ShortingItems)), (0, 0));

    Arc::make_mut(&mut project.boards[0]).tracks.clear();
    let again = settled(&follow_and_update(&mut project, &after, NO_SKETCHES).unwrap());
    assert_eq!((&again.areas, &again.problems), (&whole.areas, &whole.problems));
}

#[test]
fn t_seam_39_nets_problems_and_board_follow_a_change_of_the_circuit_at_once() {
    let pins = [("R1", "2"), ("R2", "1"), ("R3", "1")];
    let sample = Sample::new().with("R", &["R1", "R2", "R3"]).connect("MID", &pins);
    let mut board = sample.board();
    let corners = [[10_825, 15_000], [19_175, 15_000], [19_175, 20_000], [29_175, 20_000], [29_175, 15_000]];
    board.tracks = track("MID", CopperLayer::FRONT, &corners.map(|[x, y]| Point::um(x, y)));
    let project = project(&sample, board);
    let before = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let routed = settled(&before);
    assert_eq!((count(&routed, BoardRule::UnconnectedItems), count(&routed, BoardRule::TrackDangling)), (0, 0));

    let gone = vec![sample.id_of("R3")];
    let edits = vec![
        CircuitEdit::RenameNet { from: "MID".into(), to: "SENSE".into(), joins: false },
        CircuitEdit::Delete { components: gone, wires: vec![], labels: vec![], supplies: vec![], texts: vec![] },
    ];
    let mut project = apply(&project, &Command::EditCircuit { circuit: sample.circuit.id, edits }).unwrap();
    let after = follow_and_update(&mut project, &before, NO_SKETCHES).unwrap();
    let nets: Vec<NetName> =
        after.circuits.values().flat_map(|circuit| circuit.netlist.nets()).map(|net| net.name.clone()).collect();
    assert!(nets.contains(&"SENSE".into()) && !nets.contains(&"MID".into()), "{nets:?}");
    let state = settled(&after);
    assert!(state.board.tracks.iter().all(|track| track.net == Some("SENSE".into())));
    assert_eq!((state.board.tracks.len(), state.board.placements.len(), state.footprints.len()), (4, 2, 2));
    assert_eq!(count(&state, BoardRule::UnconnectedItems), 0);
    assert_eq!(count(&state, BoardRule::TrackDangling), 1, "where R3 was: {:?}", state.problems);
}

#[test]
fn t_sync_02_areas_go_with_the_pads_they_touch_although_nobody_has_filled_them_yet() {
    let names = ["R1", "R2", "R3"];
    let sample = Sample::new().with("R", &names).connect("GND", &names.map(|name| (name, "1")));
    let mut board = sample.board();
    // Around R1 and R2, and around R3.
    let areas = [[5_000, 24_000], [26_000, 34_000]].map(|[left, right]| {
        let mut area = copper_area("GND", CopperLayer::FRONT, [right - left, 25_000]);
        Arc::make_mut(&mut area).outline.iter_mut().for_each(|corner| *corner += Point::um(left, 0));
        area
    });
    board.areas = areas.into();
    let mut project = project(&sample, board);
    let before = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    project.circuits[0] = Arc::new(sample.connect("VCC", &[("R3", "1")]).circuit);
    let after = follow_and_update(&mut project, &before, NO_SKETCHES).unwrap();
    let nets = settled(&after).board.areas.iter().map(|area| area.kind.net().cloned()).collect::<Vec<_>>();
    assert_eq!(nets, [Some("GND".into()), Some("VCC".into())]);
}

#[test]
#[ignore = "slow"]
fn t_elbuild_05_a_large_board_keeps_up_with_its_user() {
    let sample = large::circuit();
    let mut board = large::board(&sample);
    board.areas =
        [CopperLayer::FRONT, CopperLayer::BACK].map(|layer| copper_area("GND", layer, [130_000, 90_000])).into();
    let mut project = project(&sample, board);
    let mut state = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    settled(&state);

    type Change<'a> = &'a dyn Fn(&mut Board, usize);
    let changes: [(&str, Change<'_>); 2] = [
        ("a track is added", &|board, round| board.tracks.push(Arc::new(large::piece(large::TRACKS + round)))),
        ("a component is moved", &|board, round| {
            board.placements[150] = Arc::new(large::place(&sample, 150, 100 + 10 * round as i64));
        }),
    ];
    for (what, change) in changes {
        // The computer may be busy with something else, so the best of a few counts.
        let times = (0..3).map(|round| {
            change(Arc::make_mut(&mut project.boards[0]), round);
            let started = Instant::now();
            let next = follow_and_update(&mut project, &state, NO_SKETCHES).unwrap();
            let shown = started.elapsed();
            state.make_way(&next);
            settled(&next);
            state = next;
            (shown, started.elapsed())
        });
        let (shown, done) = times.min().unwrap();
        println!("{what}: shown after {shown:?}, done after {done:?}");
        assert!(shown < Duration::from_millis(100) * ALLOWANCE, "{what}: {shown:?}");
        assert!(done < Duration::from_secs(1) * ALLOWANCE, "{what}: {done:?}");
    }
}
