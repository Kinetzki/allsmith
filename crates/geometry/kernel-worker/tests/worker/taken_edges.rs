//! Edges of a part drawn in the plane of a sketch, which can then follow them.

use allsmith_doc_model::{BodyOperation, FeatureKind, HoleDepth, HoleStyle, PlaneRef, Point2, ShapeKind, ShapeRef};
use allsmith_kernel_proto::{
    CurveKind, KernelError, KernelRequest, KernelResponse, NotDrawn, OutlineCurve, OutlineEnd, OutlinedEdge,
    SurfaceKind,
};

use crate::{
    part::{GROUND, Part},
    shapes::{CUT, JOIN, add_block, block, extrude},
};

const NEW: BodyOperation = BodyOperation::NewBody;
const UP: [f64; 3] = [0.0, 0.0, 1.0];

fn try_outline(part: &Part, plane: PlaneRef, shapes: &[ShapeRef]) -> Result<Vec<Vec<OutlinedEdge>>, KernelError> {
    let request = KernelRequest::Outline { state: part.state.unwrap(), plane, shapes: shapes.to_vec() };
    part.kernel.call(request).map(|answer| match answer {
        KernelResponse::Outline(rings) => rings,
        other => panic!("{other:?}"),
    })
}

fn outline(part: &Part, plane: PlaneRef, shape: ShapeRef) -> Vec<Vec<OutlinedEdge>> {
    try_outline(part, plane, &[shape]).unwrap()
}

/// A single edge, or why it cannot be drawn.
fn drawn(part: &Part, plane: PlaneRef, edge: ShapeRef) -> Result<OutlineCurve, NotDrawn> {
    let rings = outline(part, plane, edge.clone());
    assert_eq!(rings.len(), 1);
    let [outlined] = &rings[0][..] else { panic!("{rings:?}") };
    assert_eq!(outlined.edge, edge);
    outlined.curve
}

fn curves(ring: &[OutlinedEdge]) -> Vec<OutlineCurve> {
    ring.iter().map(|edge| edge.curve.unwrap()).collect()
}

fn ends(curve: OutlineCurve) -> [OutlineEnd; 2] {
    match curve {
        OutlineCurve::Line { start, end } | OutlineCurve::Arc { start, end, .. } => [start, end],
        OutlineCurve::Circle { .. } => panic!("a circle has no ends"),
    }
}

fn places(curve: OutlineCurve) -> [Point2; 2] {
    ends(curve).map(|end| end.at)
}

/// Each edge begins or ends where the one before it does, and the last one leads back to the first.
#[track_caller]
fn assert_closed(ring: &[OutlinedEdge]) {
    let curves = curves(ring);
    let next = curves.iter().cycle().skip(1);
    for (curve, next) in curves.iter().zip(next) {
        assert!(places(*curve).iter().any(|end| places(*next).contains(end)), "{curves:?}");
    }
}

fn arcs(ring: &[OutlinedEdge]) -> Vec<OutlineCurve> {
    curves(ring).into_iter().filter(|curve| matches!(curve, OutlineCurve::Arc { .. })).collect()
}

#[test]
fn t_worker_27_the_edges_of_a_face_follow_each_other_in_the_coordinates_of_the_plane() {
    let (part, _) = block();
    let top = part.face_facing(UP);
    let front = part.face_facing([0.0, -1.0, 0.0]);
    let corners = |rings: &[Vec<OutlinedEdge>]| {
        assert_eq!((rings.len(), rings[0].len()), (1, 4));
        assert_closed(&rings[0]);
        let mut corners: Vec<_> = curves(&rings[0]).into_iter().flat_map(places).collect();
        corners.sort_by(|a, b| a.partial_cmp(b).unwrap());
        corners.dedup();
        corners
    };
    // The block is 10 x 20 x 30 mm, with a corner at the origin.
    let seen_from_above = corners(&outline(&part, GROUND, top.clone()));
    assert_eq!(seen_from_above, [[0.0, 0.0], [0.0, 20.0], [10.0, 0.0], [10.0, 20.0]]);
    let seen_from_the_front = corners(&outline(&part, PlaneRef::Xz { offset: 5.0 }, front.clone()));
    assert_eq!(seen_from_the_front, [[0.0, 0.0], [0.0, 30.0], [10.0, 0.0], [10.0, 30.0]]);
    let from_its_middle = corners(&outline(&part, PlaneRef::Face { face: top.clone() }, top));
    assert!(from_its_middle.iter().all(|[x, y]| x.abs().min(y.abs()) == 5.0 && x.abs().max(y.abs()) == 10.0));

    let ring = outline(&part, GROUND, front).remove(0);
    let upright = ring.iter().filter(|edge| edge.curve == Err(NotDrawn::Point)).count();
    let level: Vec<_> = ring.iter().filter_map(|edge| edge.curve.ok()).map(ends).collect();
    assert_eq!((upright, level.len()), (2, 2), "{ring:?}");
    let mut heights: Vec<_> = level.iter().map(|ends| ends.map(|end| end.in_space[2])).collect();
    heights.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(heights, [[0.0; 2], [30.0; 2]], "both look the same in the plane");
}

#[test]
fn t_worker_27_arcs_run_counter_clockwise_and_holes_are_rings_of_their_own() {
    let mut part = Part::new();
    add_block(&mut part, [0.0, 0.0], [40.0, 30.0], 5.0, NEW);
    let edges = [[0.0, 0.0], [40.0, 0.0], [40.0, 30.0], [0.0, 30.0]].map(|[x, y]| part.edge_at([x, y, 2.5]));
    part.add(FeatureKind::Fillet { edges: edges.to_vec(), radius: 4.0 });
    let spots = part.sketch(PlaneRef::Xy { offset: 5.0 }, |draw| {
        draw.point([10.0, 15.0]);
        draw.point([30.0, 15.0]);
    });
    let hole = |sketch| FeatureKind::Hole {
        sketch,
        diameter: 6.0,
        depth: HoleDepth::Through,
        style: HoleStyle::Simple,
        thread: None,
        target: None,
    };
    part.add(hole(spots));

    for (plane, side, mirrored) in
        [(GROUND, UP, false), (PlaneRef::Face { face: part.face_facing([0.0, 0.0, -1.0]) }, [0.0, 0.0, -1.0], true)]
    {
        let rings = outline(&part, plane, part.face_facing(side));
        let mut sizes: Vec<_> = rings.iter().map(Vec::len).collect();
        sizes.sort_unstable();
        assert_eq!(sizes, [1, 1, 8], "two holes and the rim");
        let rim = rings.iter().find(|ring| ring.len() == 8).unwrap();
        assert_closed(rim);
        let arcs = arcs(rim);
        assert_eq!(arcs.len(), 4);
        for arc in arcs {
            let OutlineCurve::Arc { center, start, end } = arc else { unreachable!() };
            let [from, to] = [start, end].map(|end| [end.at[0] - center[0], end.at[1] - center[1]]);
            let turn = from[0] * to[1] - from[1] * to[0];
            assert!((turn - 16.0).abs() < 1e-6, "a quarter turn to the left, also from below ({mirrored}): {arc:?}");
        }
        let holes = rings.iter().filter(|ring| ring.len() == 1).map(|ring| ring[0].curve.unwrap());
        for hole in holes {
            assert!(matches!(hole, OutlineCurve::Circle { radius: 3.0, .. }), "{hole:?}");
        }
    }

    let wall =
        part.face(|face| face.surface == SurfaceKind::Cylinder && face.radius == Some(3.0) && face.origin[0] < 20.0);
    let mouths = outline(&part, GROUND, wall.reference);
    let expected = OutlineCurve::Circle { center: [10.0, 15.0], radius: 3.0 };
    assert_eq!(
        mouths.iter().map(|ring| curves(ring)).collect::<Vec<_>>(),
        [[expected], [expected]],
        "without its seam"
    );
}

#[test]
fn t_worker_27_what_cannot_be_drawn_has_a_reason() {
    let (part, _) = block();
    let upright = part.edge_at([0.0, 0.0, 15.0]);
    assert_eq!(drawn(&part, GROUND, upright.clone()), Err(NotDrawn::Point));
    assert!(drawn(&part, PlaneRef::Xz { offset: 0.0 }, upright.clone()).is_ok());

    let mut shaft = Part::new();
    let circle = shaft.sketch(GROUND, |draw| {
        draw.circle([0.0, 0.0], 10.0);
    });
    shaft.add(extrude(circle, 40.0, NEW));
    let rim = shaft.edge_at([0.0, 0.0, 40.0]);
    assert_eq!(drawn(&shaft, PlaneRef::Xz { offset: 0.0 }, rim), Err(NotDrawn::Tilted));
    // It ends inside, so that it has one mouth.
    let across = shaft.sketch(PlaneRef::Yz { offset: -40.0 }, |draw| {
        draw.circle([0.0, 20.0], 3.0);
    });
    shaft.add(extrude(across, 40.0, CUT));
    let mouth = shaft.edge(|edge| edge.curve == CurveKind::Other).reference;
    assert_eq!(drawn(&shaft, PlaneRef::Yz { offset: 0.0 }, mouth), Err(NotDrawn::Free));
}

#[test]
fn t_worker_27_an_edge_that_is_gone_or_there_twice_is_named_and_the_others_are_still_drawn() {
    let (mut part, _) = block();
    let (rim, other) = (part.edge_at([10.0, 10.0, 30.0]), part.edge_at([0.0, 10.0, 0.0]));
    let slot = part.sketch(PlaneRef::Xy { offset: 25.0 }, |draw| {
        draw.rectangle([-1.0, 8.0], [11.0, 12.0]);
    });
    part.add(extrude(slot, 10.0, CUT));
    let lost = ShapeRef { kind: ShapeKind::Edge, name: "a/cap/end|a/side/1".to_owned(), neighbors: vec![] };
    let asked = [rim.clone(), lost.clone(), other.clone()];
    let rings = try_outline(&part, GROUND, &asked).unwrap();
    assert_eq!(rings.iter().map(|ring| &ring[0].edge).collect::<Vec<_>>(), asked.iter().collect::<Vec<_>>());
    let curves: Vec<_> = rings.iter().map(|ring| ring[0].curve).collect();
    assert_eq!(curves[..2], [Err(NotDrawn::Ambiguous), Err(NotDrawn::Lost)]);
    let far_side = [[0.0, 0.0], [0.0, 20.0]];
    assert!(curves[2].is_ok_and(|line| places(line).iter().all(|end| far_side.contains(end))), "{curves:?}");

    let gone = ShapeRef { kind: ShapeKind::Face, ..lost };
    let refused = |plane, shape: &ShapeRef| try_outline(&part, plane, std::slice::from_ref(shape)).unwrap_err();
    assert_eq!(refused(GROUND, &gone), KernelError::RefLost { reference: gone.clone() });
    assert_eq!(refused(PlaneRef::Face { face: gone.clone() }, &other), KernelError::RefLost { reference: gone });
}

/// Walking along the X axis the bridge turns a line around once it leans to the other side. What follows the edge must
/// not turn with it.
#[test]
fn t_worker_27_a_line_starts_at_the_same_end_when_the_part_leans_over() {
    let leaning = |by: f64| {
        let mut part = Part::new();
        let sketch = part.sketch(GROUND, |draw| {
            draw.polygon(&[[0.0, 0.0], [20.0, 0.0], [20.0, 10.0], [by, 10.0]]);
        });
        part.add(extrude(sketch, 5.0, NEW));
        let side = part.edge_at([by / 2.0, 5.0, 5.0]);
        (drawn(&part, GROUND, side.clone()).unwrap(), side)
    };
    let (line, edge) = leaning(1.0);
    let foot = places(line).iter().position(|end| *end == [0.0, 0.0]);
    for by in [0.0, -1.0, -30.0] {
        let (line, same) = leaning(by);
        assert_eq!(same.name, edge.name);
        assert_eq!(places(line).iter().position(|end| *end == [0.0, 0.0]), foot, "leaning by {by}: {line:?}");
    }
}

#[test]
fn t_worker_27_a_face_that_a_boss_stands_on_is_drawn_with_the_foot_of_the_boss() {
    let (mut part, _) = block();
    let top = part.face_facing(UP);
    let round = part.sketch(PlaneRef::Face { face: top.clone() }, |draw| {
        draw.circle([1.0, 2.0], 2.5);
    });
    part.add(extrude(round, 5.0, JOIN));
    let rings = outline(&part, PlaneRef::Face { face: top.clone() }, top);
    let foot = rings.iter().find(|ring| ring.len() == 1).map(|ring| ring[0].curve);
    assert_eq!(foot, Some(Ok(OutlineCurve::Circle { center: [1.0, 2.0], radius: 2.5 })), "{rings:?}");
}
