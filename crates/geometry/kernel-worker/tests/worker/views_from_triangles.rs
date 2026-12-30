//! Views whose lines follow the triangles of the bodies.

use std::{
    f64::consts::TAU,
    slice,
    time::{Duration, Instant},
};

use allsmith_doc_model::{BodyOperation, FeatureKind, PlaneRef, Transform, ViewLines};
use allsmith_kernel_proto::{
    ExchangeFormat, PlacedState, Polyline, ProjectedView, SectionPlane, ShapeFile, ViewRequest,
};
use glam::DVec2;

use crate::{
    components::{AS_IT_IS, MODULE, load, loaded_part, step},
    exchange::export,
    part::{GROUND, Kernel, Part},
    shapes::{CUT, JOIN, add_block, extrude},
    views::{FRONT, TOP, view},
};

const EVERYTHING: ViewLines = ViewLines { hidden: true, smooth: true };
/// The lines from triangles and the exact ones may each be 0.05 mm off (A759).
const CLOSE: f64 = 0.1;

fn isometric() -> ViewRequest {
    ViewRequest::new([1.0, -1.0, 1.0], [0.0, 0.0, 1.0])
}

/// A plate with a rounded corner, a post with a rounding around its foot, and a hole through both.
fn stand() -> Part {
    let mut part = Part::new();
    add_block(&mut part, [0.0, 0.0], [40.0, 30.0], 10.0, BodyOperation::NewBody);
    let edges = vec![part.edge_at([40.0, 0.0, 5.0])];
    part.add(FeatureKind::Fillet { edges, radius: 6.0 });
    let post = part.sketch(GROUND, |draw| {
        draw.circle([18.0, 15.0], 8.0);
    });
    part.add(extrude(post, 25.0, JOIN));
    let edges = vec![part.edge(|edge| edge.radius == Some(8.0) && edge.origin[2] == 10.0).reference];
    part.add(FeatureKind::Fillet { edges, radius: 3.0 });
    let hole = part.sketch(GROUND, |draw| {
        draw.circle([18.0, 15.0], 4.0);
    });
    part.add(extrude(hole, 25.0, CUT));
    let across = part.sketch(PlaneRef::Xz { offset: -40.0 }, |draw| {
        draw.circle([18.0, 20.0], 1.5);
    });
    part.add(extrude(across, 50.0, CUT));
    part
}

fn pieces(lines: &[Polyline]) -> Vec<[DVec2; 2]> {
    lines.iter().flat_map(|line| line.windows(2)).map(|ends| [ends[0], ends[1]].map(DVec2::from_array)).collect()
}

fn length(lines: &[Polyline]) -> f64 {
    pieces(lines).iter().map(|[from, to]| from.distance(*to)).sum()
}

fn distance(at: DVec2, [from, to]: [DVec2; 2]) -> f64 {
    let along = to - from;
    let share = (at - from).dot(along) / along.length_squared().max(f64::MIN_POSITIVE);
    at.distance(from + along * share.clamp(0.0, 1.0))
}

/// How much of `lines` lies on one of `others`, from 0 to 1.
fn share_on(lines: &[Polyline], others: &[Polyline]) -> f64 {
    let others = pieces(others);
    let every_tenth = |[from, to]: [DVec2; 2]| {
        let steps = (from.distance(to) / 0.1).ceil().max(1.0) as u32;
        (0..=steps).map(move |step| from.lerp(to, f64::from(step) / f64::from(steps)))
    };
    let points: Vec<DVec2> = pieces(lines).into_iter().flat_map(every_tenth).collect();
    let found = points.iter().filter(|at| others.iter().any(|piece| distance(**at, *piece) < CLOSE)).count();
    if points.is_empty() { 1.0 } else { found as f64 / points.len() as f64 }
}

/// Hidden lines may also run below visible ones, where nobody sees them. All others are right if the rest is.
fn assert_like_the_exact_one(name: &str, part: &Part, items: Vec<PlacedState>, request: ViewRequest) {
    let exact = view(part, items.clone(), request);
    let quick = view(part, items, ViewRequest { from_triangles: true, ..request });
    let shares = |exact: &[Polyline], quick: &[Polyline]| [share_on(exact, quick), share_on(quick, exact)];
    let edges = |view: &ProjectedView| [view.visible.as_slice(), &view.hidden].concat();
    assert_eq!(shares(&edges(&exact), &edges(&quick)), [1.0; 2], "{name}");
    for (kind, exact, quick) in [("visible", &exact.visible, &quick.visible), ("smooth", &exact.smooth, &quick.smooth)]
    {
        // Behind a round rim that it meets at a shallow angle, an edge disappears a little sooner or later.
        let shares = shares(exact, quick);
        assert!(shares.iter().all(|share| *share > 0.99), "{name}, {kind}: {shares:?}");
        assert!(quick.len() <= exact.len(), "{name}, {kind}: {} lines instead of {}", quick.len(), exact.len());
    }
    assert!(quick.hidden.len() <= exact.hidden.len(), "{name}: {} hidden lines", quick.hidden.len());
    assert_eq!(exact.cut_faces.len(), quick.cut_faces.len(), "{name}");
}

#[test]
fn t_worker_34_lines_from_triangles_lie_where_the_exact_ones_are() {
    let part = stand();
    let turned = PlacedState {
        transform: Transform { translation: [70.0, 5.0, 3.0], rotation: [0.0, 0.0, 0.5_f64.sqrt(), 0.5_f64.sqrt()] },
        ..part.placed("turned", [0.0; 3])
    };
    let items = || vec![part.placed("stand", [0.0; 3]), turned.clone()];
    let cut = Some(SectionPlane { origin: [0.0, 15.0, 0.0], normal: [0.0, -1.0, 0.0] });
    for (name, request) in [
        ("from the front", FRONT),
        ("from above", TOP),
        ("isometric", isometric()),
        ("cut", ViewRequest { section: cut, ..FRONT }),
    ] {
        assert_like_the_exact_one(name, &part, items(), ViewRequest { lines: EVERYTHING, ..request });
    }
}

#[test]
fn t_worker_34_hidden_and_smooth_lines_come_only_when_they_are_wanted() {
    let part = stand();
    for from_triangles in [false, true] {
        for (hidden, smooth) in [(false, false), (true, false), (false, true), (true, true)] {
            let request = ViewRequest { lines: ViewLines { hidden, smooth }, from_triangles, ..isometric() };
            let seen = view(&part, vec![part.placed("stand", [0.0; 3])], request);
            let found = (seen.visible.is_empty(), !seen.hidden.is_empty(), !seen.smooth.is_empty());
            assert_eq!(found, (false, hidden, smooth), "from triangles: {from_triangles}");
        }
    }
}

/// Dashes begin anew with each line, so the many short pieces of a round edge have to be one.
#[test]
fn t_worker_34_the_pieces_of_an_edge_are_one_line() {
    let part = stand();
    let request = ViewRequest { from_triangles: true, ..TOP };
    let seen = view(&part, vec![part.placed("stand", [0.0; 3])], request);
    let is_closed = |line: &&Polyline| line.len() > 8 && line.first() == line.last();
    let round: Vec<f64> = seen.visible.iter().filter(is_closed).map(|line| length(slice::from_ref(line))).collect();
    for radius in [4.0, 8.0] {
        let around = radius * TAU;
        assert!(round.iter().any(|length| (length - around).abs() < 0.01 * around), "{radius}: {round:?}");
    }
}

#[test]
fn t_worker_34_a_section_leaves_what_is_behind_it() {
    let part = stand();
    let at = |y: f64| part.placed("stand", [0.0, y, 0.0]);
    let section = Some(SectionPlane { origin: [0.0, 100.0, 0.0], normal: [0.0, -1.0, 0.0] });
    let cut = |items| view(&part, items, ViewRequest { section, from_triangles: true, ..FRONT });
    let gone = cut(vec![at(0.0)]);
    assert_eq!((gone.visible.len(), gone.cut_faces.len()), (0, 0), "in front of the plane");
    let whole = cut(vec![at(100.0), at(0.0)]);
    assert_eq!(whole.cut_faces.len(), 0, "it only touches the plane");
    let alone = view(&part, vec![at(0.0)], ViewRequest { from_triangles: true, ..FRONT });
    assert_eq!(whole.visible, alone.visible);
    let half = cut(vec![at(85.0), at(200.0)]);
    assert_eq!(half.cut_faces.len(), 2, "the hole parts the cut");
}

/// The triangles of a component are made once and kept with it between sessions.
#[test]
fn t_worker_34_components_are_drawn_from_the_triangles_they_come_with() {
    let part = stand();
    let file = export(&part, vec![part.placed("stand", [0.0; 3])], ExchangeFormat::Step);
    for (name, file) in [("rounded", file.as_slice()), ("module", MODULE)] {
        let kernel = Kernel::default();
        let prepared = load(&kernel, step(file, AS_IT_IS)).unwrap().prepared.unwrap();
        for form in [step(file, AS_IT_IS), ShapeFile::Prepared(prepared)] {
            let kernel = Kernel::default();
            load(&kernel, form).unwrap();
            let component = loaded_part(&kernel);
            let around_all_axes = Transform { translation: [70.0, 0.0, 0.0], rotation: [0.5; 4] };
            let turned = PlacedState { transform: around_all_axes, ..component.placed("turned", [0.0; 3]) };
            let items = vec![component.placed("component", [5.0, 6.0, 7.0]), turned];
            let request = ViewRequest { lines: ViewLines { hidden: true, smooth: false }, ..isometric() };
            assert_like_the_exact_one(name, &component, items, request);
        }
    }
}

#[test]
#[ignore = "slow"]
fn t_worker_34_a_view_of_250_bodies_takes_less_than_five_seconds() {
    let part = stand();
    let at = |index: u32| {
        let [x, y, z] = [index % 10, index / 10, index % 7].map(f64::from);
        part.placed("stand", [x * 45.0, y * 35.0, z * 3.0])
    };
    let items: Vec<PlacedState> = (0..250).map(at).collect();
    for lines in [ViewLines::USUAL, ViewLines { hidden: false, smooth: false }, EVERYTHING] {
        let started = Instant::now();
        let seen = view(&part, items.clone(), ViewRequest { lines, from_triangles: true, ..isometric() });
        let taken = started.elapsed();
        eprintln!("{lines:?}: {taken:?}, {} visible and {} hidden lines", seen.visible.len(), seen.hidden.len());
        assert!(!seen.visible.is_empty());
        assert!(taken < Duration::from_secs(5), "{lines:?}: {taken:?}");
    }
}
