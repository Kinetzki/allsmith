//! What circuits and boards show after a change to their documents.

use std::sync::Arc;

use allsmith_doc_model::Project;
use allsmith_electronics_builder::{ElectronicsState, SolveSketch, follow_and_update, update};
use allsmith_electronics_model::{
    Angle, Board, BoardOutline, Bounds, Component, ComponentSimulation, CopperLayer, Layer, LayerDrawing, Length,
    LooseFootprint, LooseId, Point, Presence, Shape, Side,
    testing::{Sample, track},
};
use allsmith_electronics_state::{BoardState, FootprintOwner, Outline, PlacedFootprint};

/// Of parts that have none.
const NO_SKETCHES: SolveSketch<'static> = &|_, _| Err("there is none".to_owned());

fn divider() -> Sample {
    Sample::new().with("R", &["R1", "R2"]).connect("MID", &[("R1", "2"), ("R2", "1")])
}

fn project(samples: &[&Sample], boards: Vec<Board>) -> Project {
    let mut project = Project::new("Test");
    for sample in samples {
        project.circuits.push(Arc::new(sample.circuit.clone()));
        project.symbols.extend(sample.symbols.iter().cloned());
        project.footprints.extend(sample.footprints.iter().cloned());
    }
    project.boards.extend(boards.into_iter().map(Arc::new));
    project
}

fn board_after(project: &Project) -> Arc<BoardState> {
    Arc::clone(update(project, &ElectronicsState::default(), NO_SKETCHES).boards[&project.boards[0].id].state())
}

fn rectangle([left, bottom, right, top]: [i64; 4]) -> Shape {
    Shape::Rectangle { from: Point::um(left, bottom), to: Point::um(right, top) }
}

fn lines(points: &[[i64; 2]]) -> Shape {
    Shape::Lines { points: points.iter().map(|[x, y]| Point::um(*x, *y)).collect() }
}

/// Pads and drawings, as someone sees them.
fn extent(footprint: &PlacedFootprint) -> Bounds {
    let pads = footprint.pads().flat_map(|pad| pad.copper);
    let patches = pads.chain(footprint.drawings().flat_map(|(_, patches)| patches));
    patches.filter_map(|patch| patch.bounds()).reduce(Bounds::and).unwrap()
}

#[test]
fn t_elbuild_01_only_what_a_change_touches_is_worked_out_again() {
    let samples = [divider(), divider(), divider()];
    let boards = vec![samples[0].board(), samples[1].board()];
    let [first, second, third] = samples.each_ref().map(|sample| sample.circuit.id);
    let [first_board, second_board] = [boards[0].id, boards[1].id];
    let mut project = project(&samples.each_ref(), boards);
    let before = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let kept = |after: &ElectronicsState| {
        let circuits = [first, second, third].map(|id| Arc::ptr_eq(&before.circuits[&id], &after.circuits[&id]));
        let boards = [first_board, second_board].map(|id| Arc::ptr_eq(&before.boards[&id], &after.boards[&id]));
        (circuits, boards)
    };
    assert_eq!(kept(&update(&project, &before, NO_SKETCHES)), ([true; 3], [true; 2]), "nothing has changed");

    let untouched = project.clone();
    Arc::make_mut(&mut project.circuits[0]).name = "Renamed".into();
    assert_eq!(kept(&update(&project, &before, NO_SKETCHES)), ([false, true, true], [false, true]));

    let mut project = untouched.clone();
    Arc::make_mut(&mut project.boards[1]).name = "Renamed".into();
    assert_eq!(kept(&update(&project, &before, NO_SKETCHES)), ([true; 3], [true, false]));

    let mut project = untouched.clone();
    let resistor = &mut Arc::make_mut(&mut project.circuits[0]).components[0];
    Arc::make_mut(resistor).simulation = Some(ComponentSimulation::LeftOut);
    let expected = ([false, true, true], [true; 2]);
    assert_eq!(kept(&update(&project, &before, NO_SKETCHES)), expected, "a board has nothing to do with simulations");

    let mut project = untouched;
    let used = samples[1].footprint("R_0603").id;
    let footprint = project.footprints.iter_mut().find(|footprint| footprint.id == used).unwrap();
    Arc::make_mut(footprint).description = "Another one".into();
    let expected = ([true, false, true], [true, false]);
    assert_eq!(
        kept(&update(&project, &before, NO_SKETCHES)),
        expected,
        "a footprint matters to the check of the circuit, too"
    );
}

#[test]
fn an_outline_is_one_closed_shape_with_the_others_cut_out_of_it() {
    let edge = rectangle([0, 0, 50_000, 30_000]);
    let hole = Shape::Circle { center: Point::um(5_000, 5_000), radius: Length::from_um(1_500) };
    let notch = [[0, 0], [40, 0], [40, 30], [20, 10], [0, 30]].map(|[x, y]| Point::um(x * 1000, y * 1000));
    let cases = [
        (vec![edge.clone()], Ok(0)),
        (vec![hole, edge.clone(), rectangle([20_000, 10_000, 30_000, 20_000])], Ok(2)),
        (vec![], Err("none has been drawn yet")),
        (vec![lines(&[[0, 0], [50_000, 0]])], Err("it has a gap at 50, 0 mm")),
        (vec![edge, rectangle([60_000, 0, 70_000, 10_000])], Err("several shapes lie side by side")),
        (
            vec![Shape::Polygon { points: notch.into() }, rectangle([19_000, 20_000, 21_000, 22_000])],
            Err("several shapes lie side by side"),
        ),
    ];
    for (shapes, expected) in cases {
        let mut board = divider().board();
        board.outline = BoardOutline::Own { shapes: shapes.clone() };
        let state = board_after(&project(&[], vec![board]));
        let found = match &state.outline {
            Outline::Closed { cutouts, .. } => Ok(cutouts.len()),
            Outline::Missing { reason } => Err(reason.as_str()),
        };
        assert_eq!(found, expected, "{shapes:?}");
    }
}

#[test]
fn an_edge_can_be_drawn_in_pieces_that_nearly_meet() {
    let outline_of = |shapes: Vec<Shape>| {
        let mut board = divider().board();
        board.outline = BoardOutline::Own { shapes };
        board_after(&project(&[], vec![board])).outline.clone()
    };
    let corner = Shape::Arc {
        start: Point::um(30_000, 5_000),
        middle: Point::um(28_536, 1_464),
        end: Point::nm(25_000_000, 3_500),
    };
    let pieces = |gap: i64| {
        let left = lines(&[[0, 20_000], [0, gap]]);
        vec![
            lines(&[[30_000, 5_000], [30_000, 20_000]]),
            left,
            corner.clone(),
            lines(&[[0, 0], [25_000, 0]]),
            lines(&[[30_000, 20_000], [0, 20_000]]),
            lines(&[[7_000, 7_000], [7_000, 7_001]]),
        ]
    };
    let Outline::Closed { edge, cutouts } = outline_of(pieces(10)) else { panic!("it is closed") };
    assert!(cutouts.is_empty() && edge.len() > 10, "with an arc in pieces");
    assert!(edge.iter().zip(&edge[1..]).all(|(a, b)| a != b));
    assert_eq!(Bounds::of(edge), Some(Bounds { min: Point::ORIGIN, max: Point::um(30_000, 20_000) }));

    let Outline::Missing { reason } = outline_of(pieces(11)) else { panic!("it is open") };
    assert!(["it has a gap at 0, 0 mm", "it has a gap at 0, 0.011 mm"].contains(&reason.as_str()), "{reason}");
}

#[test]
fn edge_lines_in_a_placed_footprint_belong_to_the_edge_of_the_board() {
    let mut sample = divider();
    let used = sample.footprint("R_0603").id;
    let footprint = sample.footprints.iter_mut().find(|footprint| footprint.id == used).unwrap();
    let shape = lines(&[[0, -5_000], [2_000, 0], [0, 5_000]]);
    let edge = LayerDrawing { layer: Layer::Edge, shape, width: Length::from_um(50), filled: false };
    Arc::make_mut(footprint).drawings.push(edge);
    let mut board = sample.board();
    board.outline =
        BoardOutline::Own { shapes: vec![lines(&[[30_000, 20_000], [0, 20_000], [0, 10_000], [30_000, 10_000]])] };
    let place = |board: &mut Board, side: Side| {
        let first = Arc::make_mut(&mut board.placements[0]);
        (first.at, first.angle, first.side) = (Point::um(30_000, 15_000), Angle::ZERO, side);
    };
    place(&mut board, Side::Back);
    let is_closed = |board: &Board| {
        let state = board_after(&project(&[&sample], vec![board.clone()]));
        matches!(&state.outline, Outline::Closed { edge, .. } if edge.contains(&Point::um(32_000, 15_000)))
    };
    assert!(!is_closed(&board), "R2 has a place, too, and its lines lead nowhere");
    board.placements.truncate(1);
    assert!(is_closed(&board));
    place(&mut board, Side::Front);
    assert!(is_closed(&board));
    board.placements.clear();
    assert!(!is_closed(&board), "without a place it does not count");
}

#[test]
fn components_without_a_place_wait_beside_the_board() {
    let names: Vec<_> = (1..=40).map(|number| format!("R{number}")).collect();
    let sample = Sample::new().with("R", &names.iter().map(String::as_str).collect::<Vec<_>>());
    let mut board = sample.board();
    board.placements.truncate(2);
    let state = board_after(&project(&[&sample], vec![board]));
    let edge = Bounds { min: Point::ORIGIN, max: Point::um(50_000, 30_000) };
    let (placed, waiting): (Vec<_>, Vec<_>) = state.footprints.iter().partition(|footprint| footprint.is_placed);
    assert_eq!((placed.len(), waiting.len()), (2, 38));
    let extents: Vec<_> = waiting.iter().map(|footprint| extent(footprint)).collect();
    for (index, extent) in extents.iter().enumerate() {
        assert!(extent.min.x > edge.max.x, "{extent:?} lies on the board");
        assert!(extents[..index].iter().all(|other| !other.overlaps(extent)), "{extent:?} lies on another one");
    }
    assert!(extents[1].max.y < extents[0].min.y, "they stand in columns, from top to bottom");
    let columns: std::collections::BTreeSet<_> = extents.iter().map(|extent| extent.min.x).collect();
    assert_eq!(columns.len(), 2, "38 of them are 95 mm high, and a column holds 50 mm");
}

#[test]
fn without_an_outline_they_wait_beside_what_is_placed() {
    let sample = divider();
    let mut board = sample.board();
    board.outline = BoardOutline::None;
    board.placements.truncate(1);
    let state = board_after(&project(&[&sample], vec![board.clone()]));
    assert!(extent(&state.footprints[1]).min.x > extent(&state.footprints[0]).max.x);

    board.placements.clear();
    let state = board_after(&project(&[&sample], vec![board]));
    assert_eq!(state.footprints.len(), 2, "on an empty board they simply stand somewhere");
    assert!(!extent(&state.footprints[0]).overlaps(&extent(&state.footprints[1])));
}

#[test]
fn a_board_shows_only_components_that_have_a_footprint_and_belong_on_it() {
    let mut sample = Sample::new().with("R", &["R1", "R2", "R3", "R4"]);
    let edit = |sample: &mut Sample, index: usize, change: &dyn Fn(&mut Component)| {
        change(Arc::make_mut(&mut sample.circuit.components[index]));
    };
    edit(&mut sample, 1, &|component| component.footprint = None);
    edit(&mut sample, 2, &|component| component.presence = Presence { on_board: false, ..component.presence });
    let header = sample.footprint("Pins_1x02").clone();
    edit(&mut sample, 3, &|component| component.footprint = Some(header.id));
    let board = sample.board();
    let mut project = project(&[&sample], vec![board]);
    project.footprints.retain(|footprint| footprint.id != header.id);
    let before = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let references = |state: &ElectronicsState| {
        let board = state.boards.values().next().unwrap();
        board.state().footprints.iter().map(|footprint| footprint.reference.clone()).collect::<Vec<_>>()
    };
    assert_eq!(references(&before), ["R1"]);

    project.footprints.push(header);
    assert_eq!(references(&update(&project, &before, NO_SKETCHES)), ["R1", "R4"], "its footprint is there again");
}

#[test]
fn footprints_without_a_component_come_last_and_bring_their_own_nets() {
    let sample = divider();
    let mut board = sample.board();
    board.loose.push(Arc::new(LooseFootprint {
        id: LooseId::new(),
        reference: "J1".into(),
        value: String::new(),
        footprint: sample.footprint("Pins_1x02").id,
        at: Point::um(40_000, 15_000),
        angle: Default::default(),
        side: Default::default(),
        locked: true,
        fitted: true,
        presence: Presence::default(),
        pads: [("2".into(), "MID".into())].into(),
        reference_text: None,
        value_text: None,
    }));
    let state = board_after(&project(&[&sample], vec![board]));
    let last = state.footprints.last().unwrap();
    assert!(matches!(last.owner, FootprintOwner::Loose(_)));
    assert!(last.is_placed && last.is_locked);
    assert_eq!(last.nets, [None, Some("MID".into())]);
    assert_eq!(state.footprints[0].nets[1], Some("MID".into()), "a component's nets come from the circuit");
    assert_eq!(state.open_connections.len(), 2, "the pin and the two pads of MID are not joined yet");
}

#[test]
fn t_sync_01_a_board_goes_along_when_a_net_of_its_circuit_is_renamed() {
    let sample = divider();
    let mut board = sample.board();
    board.tracks = track("MID", CopperLayer::FRONT, &[Point::um(10_825, 15_000), Point::um(19_175, 15_000)]);
    let mut project = project(&[&sample], vec![board]);
    let before = update(&project, &ElectronicsState::default(), NO_SKETCHES);
    let id = project.boards[0].id;
    assert_eq!(before.boards[&id].state().open_connections, []);

    let renamed = sample.clone().connect("OUT", &[("R1", "2"), ("R2", "1")]);
    project.circuits[0] = Arc::new(renamed.circuit);
    let read = update(&project, &before, NO_SKETCHES);
    assert_eq!(read.boards[&id].state().board.tracks[0].net, Some("MID".into()), "what was read stays as it is");
    let after = follow_and_update(&mut project, &before, NO_SKETCHES).unwrap();
    assert_eq!(project.boards[0].tracks[0].net, Some("OUT".into()));
    assert!(Arc::ptr_eq(&project.boards[0], &after.boards[&id].state().board));
    assert_eq!(after.boards[&id].state().open_connections, []);

    let boards = project.boards.clone();
    let again = follow_and_update(&mut project, &after, NO_SKETCHES).unwrap();
    assert!(Arc::ptr_eq(&boards[0], &project.boards[0]) && Arc::ptr_eq(&after.boards[&id], &again.boards[&id]));
}
