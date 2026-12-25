//! The outline of a board in exact curves, as its solid body needs it.

use std::sync::Arc;

use allsmith_doc_model::{EntityId, Project};
use allsmith_electronics_builder::{BoardVersion, ElectronicsState, SolveSketch, update};
use allsmith_electronics_model::{
    Angle, Board, BoardId, BoardOutline, Layer, LayerDrawing, Length, Placement, Point, Shape, Side, testing::Sample,
};
use allsmith_electronics_state::Outline;
use allsmith_sketch_outline::{Loop, Region, SegmentKind};

/// Of parts that have none.
const NO_SKETCHES: SolveSketch<'static> = &|_, _| Err("there is none".to_owned());

fn version(project: &Project) -> Arc<BoardVersion> {
    Arc::clone(&update(project, &ElectronicsState::default(), NO_SKETCHES).boards[&project.boards[0].id])
}

/// A board with nothing on it but this outline.
fn with(shapes: Vec<Shape>) -> Arc<BoardVersion> {
    let mut board = Board::new(BoardId::new(), "Main", None);
    board.outline = BoardOutline::Own { shapes };
    let mut project = Project::new("Test");
    project.boards.push(Arc::new(board));
    version(&project)
}

fn region(shapes: Vec<Shape>) -> Region {
    with(shapes).edge().clone().expect("it is an outline")
}

fn lines(points: &[[i64; 2]]) -> Shape {
    Shape::Lines { points: points.iter().map(|[x, y]| Point::um(*x, *y)).collect() }
}

fn names(line: &Loop) -> Vec<EntityId> {
    line.curves.iter().map(|curve| curve.entity).collect()
}

/// Ends that differ in the last bit already leave a gap in a solid body.
fn assert_closed(line: &Loop) {
    let next = line.curves.iter().cycle().skip(1);
    for (curve, next) in line.curves.iter().zip(next) {
        assert_eq!(curve.segment.end, next.segment.start);
    }
}

#[test]
fn arcs_stay_arcs() {
    let quarter = |center: [i64; 2], from: [i64; 2], to: [i64; 2]| {
        let at = |way: [i64; 2]| Point::um(center[0] + 3_000 * way[0], center[1] + 3_000 * way[1]);
        let diagonal = |axis: usize| center[axis] * 1_000 + 2_121_320 * (from[axis] + to[axis]);
        Shape::Arc { start: at(from), middle: Point::nm(diagonal(0), diagonal(1)), end: at(to) }
    };
    let region = region(vec![
        lines(&[[3_000, 0], [37_000, 0]]),
        lines(&[[40_000, 17_000], [40_000, 3_000]]),
        lines(&[[37_000, 20_000], [3_000, 20_000]]),
        lines(&[[0, 3_000], [0, 17_000]]),
        quarter([37_000, 3_000], [0, -1], [1, 0]),
        quarter([37_000, 17_000], [0, 1], [1, 0]),
        quarter([3_000, 17_000], [0, 1], [-1, 0]),
        quarter([3_000, 3_000], [-1, 0], [0, -1]),
        Shape::Circle { center: Point::um(20_000, 10_000), radius: Length::from_um(1_600) },
    ]);
    assert_closed(&region.edge);
    let arcs: Vec<_> = region.edge.curves.iter().filter(|curve| curve.segment.kind == SegmentKind::Arc).collect();
    assert_eq!((region.edge.curves.len(), arcs.len()), (8, 4));
    for arc in arcs {
        assert!((arc.segment.radius - 3.0).abs() < 1e-5 && !arc.segment.clockwise, "{arc:?}");
    }
    let hole = &region.cutouts[0].curves[0].segment;
    assert_eq!((hole.kind, hole.center, hole.radius), (SegmentKind::Circle, [20.0, 10.0], 1.6));
}

#[test]
fn small_gaps_between_pieces_are_closed() {
    let region = region(vec![
        lines(&[[0, 0], [30_000, 0], [30_000, 20_000]]),
        Shape::Arc { start: Point::um(30_008, 20_000), middle: Point::um(15_000, 25_000), end: Point::um(0, 19_995) },
        lines(&[[0, 20_000], [0, 6]]),
    ]);
    assert_closed(&region.edge);
    assert_eq!(region.edge.curves.len(), 4);
}

#[test]
fn a_side_keeps_its_name_as_long_as_it_stays_where_it_is() {
    let corners = [[0, 0], [40_000, 0], [40_000, 20_000], [0, 20_000]];
    let [a, b, c, d] = corners;
    let before = names(&region(vec![lines(&[a, b, c, d, a])]).edge);
    let kept = |shapes: Vec<Shape>| {
        let after = names(&region(shapes).edge);
        before.iter().map(|name| after.contains(name)).collect::<Vec<_>>()
    };
    let wider = [45_000, 20_000];
    assert_eq!(kept(vec![lines(&[a, b, wider, d, a])]), [true, false, false, true]);
    assert_eq!(kept(vec![lines(&[c, d]), lines(&[b, a, d]), lines(&[c, b])]), [true; 4], "drawn in another order");
    assert_eq!(kept(vec![Shape::Rectangle { from: Point::um(0, 0), to: Point::um(40_000, 20_000) }]), [true; 4]);
}

#[test]
fn a_slot_in_a_footprint_keeps_its_names_when_the_footprint_moves() {
    let mut sample = Sample::new().with("R", &["R1"]);
    let used = sample.footprint("R_0603").id;
    let footprint = sample.footprints.iter_mut().find(|footprint| footprint.id == used).unwrap();
    let end = |x: i64, bulge: i64| Shape::Arc {
        start: Point::um(x, -500),
        middle: Point::um(x + bulge, 0),
        end: Point::um(x, 500),
    };
    let slot = [
        end(2_000, 500),
        end(-2_000, -500),
        lines(&[[-2_000, 500], [2_000, 500]]),
        lines(&[[-2_000, -500], [2_000, -500]]),
    ];
    let edges = slot.map(|shape| LayerDrawing { layer: Layer::Edge, shape, width: Length::from_um(50), filled: false });
    Arc::make_mut(footprint).drawings.extend(edges);

    let slot_at = |x: i64, angle: i32, side: Side| {
        let mut board = sample.board();
        let first: &mut Placement = Arc::make_mut(&mut board.placements[0]);
        (first.at, first.angle, first.side) = (Point::um(x, 15_000), Angle::from_degrees(angle), side);
        let mut project = Project::new("Test");
        project.circuits.push(Arc::new(sample.circuit.clone()));
        (project.symbols, project.footprints) = (sample.symbols.clone(), sample.footprints.clone());
        project.boards.push(Arc::new(board));
        let version = version(&project);
        let mut region = version.edge().clone().expect("it is an outline");
        let Outline::Closed { cutouts, .. } = &version.state().outline else { panic!("it is an outline") };
        for curve in &region.cutouts[0].curves {
            let start = Point::try_from(curve.segment.start).unwrap();
            assert!(cutouts[0].iter().any(|corner| corner.distance(start) <= 1.0), "{start:?} is not in {cutouts:?}");
        }
        assert_closed(&region.cutouts[0]);
        region.cutouts.remove(0)
    };
    let sorted = |line: &Loop| {
        let mut names = names(line);
        names.sort_unstable();
        names
    };
    let first = slot_at(10_000, 0, Side::Front);
    assert_eq!(first.curves.len(), 4);
    for (x, angle, side) in [(20_000, 0, Side::Front), (20_000, 30, Side::Front), (30_000, 90, Side::Back)] {
        let moved = slot_at(x, angle, side);
        assert_ne!(moved, first);
        assert_eq!(sorted(&moved), sorted(&first), "at {x} µm, turned by {angle}°, {side:?}");
    }
}

#[test]
fn an_outline_that_crosses_itself_counts_for_everything_but_the_solid_body() {
    let eight = with(vec![lines(&[[0, 0], [10_000, 10_000], [10_000, 0], [0, 10_000], [0, 0]])]);
    assert!(matches!(eight.state().outline, Outline::Closed { .. }));
    let reason = eight.edge().as_ref().unwrap_err();
    assert_eq!(reason, "the outline of the board crosses or touches itself at 5.000, 5.000 mm");

    let edge = Shape::Rectangle { from: Point::um(0, 0), to: Point::um(20_000, 10_000) };
    let notch = Shape::Rectangle { from: Point::um(15_000, 4_000), to: Point::um(20_000, 6_000) };
    let touching = with(vec![edge, notch]);
    assert!(matches!(&touching.state().outline, Outline::Closed { cutouts, .. } if cutouts.len() == 1));
    assert!(touching.edge().is_err(), "the notch lies at the edge, so nothing holds together there");
}

#[test]
fn without_an_outline_there_is_no_solid_body() {
    let reason = with(vec![lines(&[[0, 0], [50_000, 0]])]).edge().clone().unwrap_err();
    assert_eq!(reason, "the board has no outline: it has a gap at 50, 0 mm");
}
