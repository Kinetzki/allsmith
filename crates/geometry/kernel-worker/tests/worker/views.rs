use allsmith_doc_model::{BodyOperation, FeatureKind, PlaneRef, Point2, ViewLines};
use allsmith_kernel_proto::{
    ExchangeFormat, KernelError, KernelRequest, KernelResponse, PlacedState, Polyline, ProjectedView, SectionPlane,
    ViewRequest,
};

use crate::{
    exchange::{export, import},
    part::{GROUND, Part},
    shapes::{CUT, JOIN, add_block, block, extrude},
};

/// Looks along +Y, so model X runs right and model Z up.
pub const FRONT: ViewRequest = ViewRequest::new([0.0, -1.0, 0.0], [0.0, 0.0, 1.0]);
pub const TOP: ViewRequest = ViewRequest::new([0.0, 0.0, 1.0], [0.0, 1.0, 0.0]);

pub fn view(part: &Part, items: Vec<PlacedState>, view: ViewRequest) -> ProjectedView {
    match part.kernel.call(KernelRequest::ProjectView { items, view }).unwrap() {
        KernelResponse::View(view) => view,
        other => panic!("{other:?}"),
    }
}

/// The 10 x 20 x 30 block with a 6 mm hole through it along Z.
fn drilled() -> Part {
    let (mut part, _) = block();
    let sketch = part.sketch(GROUND, |draw| {
        draw.circle([5.0, 10.0], 3.0);
    });
    part.add(extrude(sketch, 30.0, CUT));
    part
}

/// Straight lines as sorted end points, rounded to a thousandth of a millimetre.
fn straight(lines: &[Polyline]) -> Vec<[[i64; 2]; 2]> {
    let round = |at: &Point2| at.map(|value| (value * 1e3).round() as i64);
    let mut ends: Vec<[[i64; 2]; 2]> = lines
        .iter()
        .map(|line| {
            let mut ends = [round(&line[0]), round(&line[line.len() - 1])];
            ends.sort_unstable();
            ends
        })
        .collect();
    ends.sort_unstable();
    ends
}

fn area(line: &Polyline) -> f64 {
    line.windows(2).map(|pair| pair[0][0] * pair[1][1] - pair[1][0] * pair[0][1]).sum::<f64>().abs() / 2.0
}

#[test]
fn t_worker_08_a_hole_is_hidden_from_the_front_and_visible_from_the_top() {
    let part = drilled();
    let front = view(&part, vec![part.placed("part", [0.0; 3])], FRONT);
    let outline = [
        [[0, 0], [0, 30_000]],
        [[0, 0], [10_000, 0]],
        [[0, 30_000], [10_000, 30_000]],
        [[10_000, 0], [10_000, 30_000]],
    ];
    assert_eq!(straight(&front.visible), outline);
    assert_eq!(straight(&front.hidden), [[[2000, 0], [2000, 30_000]], [[8000, 0], [8000, 30_000]]]);
    assert_eq!(front.cut_faces, Vec::<Vec<Polyline>>::new());

    let top = view(&part, vec![part.placed("part", [0.0; 3])], TOP);
    assert_eq!(top.hidden, Vec::<Polyline>::new());
    let round: Vec<&Polyline> = top.visible.iter().filter(|line| line.len() > 2).collect();
    assert!(!round.is_empty() && top.visible.len() == 4 + round.len(), "{:?}", top.visible);
    for at in round.into_iter().flatten() {
        let radius = (at[0] - 5.0).hypot(at[1] - 10.0);
        assert!((radius - 3.0).abs() < 1e-3, "{at:?}");
    }
}

#[test]
fn views_turn_with_the_viewer() {
    let mut part = Part::new();
    add_block(&mut part, [0.0, 0.0], [1.0, 2.0], 3.0, BodyOperation::NewBody);
    // For each side, where the corner of the block farthest from the origin ends up.
    let cases = [
        ([0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [1.0, 3.0]),
        ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [-1.0, 3.0]),
        ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [2.0, 3.0]),
        ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 2.0]),
        ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [-1.0, 2.0]),
    ];
    for (toward_viewer, up, corner) in cases {
        let seen = view(&part, vec![part.placed("part", [0.0; 3])], ViewRequest::new(toward_viewer, up));
        let farthest = |axis: usize| {
            let values = seen.visible.iter().flatten().map(|at| at[axis]);
            values.fold(0.0, |best: f64, value| if value.abs() > best.abs() { value } else { best })
        };
        let found = [farthest(0), farthest(1)];
        assert!((found[0] - corner[0]).abs() < 1e-6 && (found[1] - corner[1]).abs() < 1e-6, "{found:?} for {corner:?}");
    }
}

#[test]
fn t_worker_08_a_part_behind_another_is_hidden() {
    let part = drilled();
    let behind = part.placed("behind", [0.0, 100.0, 5.0]);
    let seen = view(&part, vec![part.placed("front", [0.0; 3]), behind], FRONT);
    let hidden = straight(&seen.hidden);
    assert!(hidden.contains(&[[0, 5000], [10_000, 5000]]), "{hidden:?}");
    let visible = straight(&seen.visible);
    assert!(visible.contains(&[[0, 35_000], [10_000, 35_000]]), "{visible:?}");
}

#[test]
fn t_worker_08_a_section_shows_the_cut_and_what_lies_behind() {
    let part = drilled();
    // Cuts the hole in half and takes away the front.
    let section = Some(SectionPlane { origin: [0.0, 10.0, 0.0], normal: [0.0, -1.0, 0.0] });
    let seen = view(&part, vec![part.placed("part", [0.0; 3])], ViewRequest { section, ..FRONT });
    assert_eq!(seen.cut_faces.len(), 2);
    let total: f64 = seen.cut_faces.iter().map(|loops| area(&loops[0])).sum();
    assert!((total - 2.0 * 2.0 * 30.0).abs() < 1e-6, "{total}");
    let visible = straight(&seen.visible);
    assert!(visible.contains(&[[2000, 0], [2000, 30_000]]) && visible.contains(&[[8000, 0], [8000, 30_000]]));
    assert_eq!(seen.hidden, Vec::<Polyline>::new());
}

/// Whether a visible and a hidden upright line pass through the point, given in thousandths of
/// a millimetre.
fn upright_lines(seen: &ProjectedView, [x, y]: [i64; 2]) -> [bool; 2] {
    let passes = |[low, high]: &[[i64; 2]; 2]| low[0] == x && high[0] == x && low[1] < y && y < high[1];
    [&seen.visible, &seen.hidden].map(|lines| straight(lines).iter().any(passes))
}

#[test]
fn t_worker_08_no_line_is_drawn_between_flush_faces() {
    let (mut part, _) = block();
    add_block(&mut part, [5.0, 0.0], [15.0, 20.0], 10.0, JOIN);
    let seen = view(&part, vec![part.placed("part", [0.0; 3])], FRONT);
    assert_eq!(upright_lines(&seen, [10_000, 5000]), [false, false]);
    assert!(upright_lines(&seen, [10_000, 20_000])[0] && upright_lines(&seen, [15_000, 5000])[0], "{seen:?}");
}

#[test]
fn t_worker_08_no_line_is_drawn_where_a_rounding_begins() {
    let (mut rounded, _) = block();
    let edges = vec![rounded.edge_at([10.0, 0.0, 15.0])];
    rounded.add(FeatureKind::Fillet { edges, radius: 3.0 });
    let file = export(&rounded, vec![rounded.placed("part", [0.0; 3])], ExchangeFormat::Step);
    for part in [rounded, import(&file).unwrap()] {
        let seen = view(&part, vec![part.placed("part", [0.0; 3])], FRONT);
        assert_eq!(upright_lines(&seen, [7000, 15_000]), [false, false]);
        assert!(upright_lines(&seen, [0, 15_000])[0] && upright_lines(&seen, [10_000, 15_000])[0], "{seen:?}");
    }
}

#[test]
fn t_worker_34_a_rounding_begins_with_a_smooth_line_where_it_is_wanted() {
    let (mut part, _) = block();
    let edges = vec![part.edge_at([10.0, 0.0, 15.0])];
    part.add(FeatureKind::Fillet { edges, radius: 3.0 });
    let file = export(&part, vec![part.placed("part", [0.0; 3])], ExchangeFormat::Step);
    for part in [part, import(&file).unwrap()] {
        for from_triangles in [false, true] {
            let lines = ViewLines { hidden: false, smooth: true };
            let request = ViewRequest { lines, from_triangles, ..FRONT };
            let seen = view(&part, vec![part.placed("part", [0.0; 3])], request);
            assert_eq!(straight(&seen.smooth), [[[7000, 0], [7000, 30_000]]], "from triangles: {from_triangles}");
        }
    }
}

/// The lower block ends at the plane, so only the higher one is cut.
#[test]
fn t_worker_08_a_face_in_the_section_plane_is_not_cut() {
    let (mut part, _) = block();
    add_block(&mut part, [10.0, 0.0], [30.0, 20.0], 10.0, JOIN);
    let section = Some(SectionPlane { origin: [0.0, 0.0, 10.0], normal: [0.0, 0.0, 1.0] });
    let seen = view(&part, vec![part.placed("part", [0.0; 3])], ViewRequest { section, ..TOP });
    let [loops] = seen.cut_faces.as_slice() else { panic!("{:?}", seen.cut_faces) };
    assert_eq!(loops.len(), 1);
    assert!((area(&loops[0]) - 200.0).abs() < 1e-6, "{loops:?}");
}

#[test]
fn cut_faces_are_closed_loops_with_the_outer_one_first() {
    let part = drilled();
    let section = Some(SectionPlane { origin: [0.0, 0.0, 12.0], normal: [0.0, 0.0, 1.0] });
    let seen = view(&part, vec![part.placed("part", [0.0; 3])], ViewRequest { section, ..TOP });
    let [loops] = seen.cut_faces.as_slice() else { panic!("{:?}", seen.cut_faces) };
    assert_eq!(loops.len(), 2);
    for line in loops {
        let (first, last) = (line[0], line[line.len() - 1]);
        assert!((first[0] - last[0]).hypot(first[1] - last[1]) < 1e-9);
    }
    assert!((area(&loops[0]) - 200.0).abs() < 1e-6, "{}", area(&loops[0]));
    assert!((area(&loops[1]) - std::f64::consts::PI * 9.0).abs() < 0.05, "{}", area(&loops[1]));
}

#[test]
fn a_section_in_front_or_behind_cuts_nothing() {
    let part = drilled();
    let at = |z: f64| Some(SectionPlane { origin: [0.0, 0.0, z], normal: [0.0, 0.0, 1.0] });
    for (height, lines_left) in [(30.0, true), (50.0, true), (0.0, false), (-5.0, false)] {
        let seen = view(&part, vec![part.placed("part", [0.0; 3])], ViewRequest { section: at(height), ..TOP });
        assert_eq!((seen.cut_faces.len(), !seen.visible.is_empty()), (0, lines_left), "{height}");
    }
}

#[test]
fn impossible_views_are_refused() {
    let part = drilled();
    let no_plane = Some(SectionPlane { origin: [0.0; 3], normal: [0.0; 3] });
    for bad in [
        ViewRequest { toward_viewer: [0.0; 3], ..FRONT },
        ViewRequest { up: FRONT.toward_viewer, ..FRONT },
        ViewRequest { up: [f64::NAN, 0.0, 1.0], ..FRONT },
        ViewRequest { section: no_plane, ..FRONT },
    ] {
        let request = KernelRequest::ProjectView { items: vec![part.placed("part", [0.0; 3])], view: bad };
        assert!(matches!(part.kernel.call(request), Err(KernelError::Rejected { .. })), "{bad:?}");
    }
}

#[test]
fn an_empty_part_gives_an_empty_view() {
    let mut part = Part::new();
    part.sketch(PlaneRef::Xy { offset: 0.0 }, |_| {});
    assert_eq!(view(&part, vec![part.placed("empty", [0.0; 3])], FRONT), ProjectedView::default());
}
