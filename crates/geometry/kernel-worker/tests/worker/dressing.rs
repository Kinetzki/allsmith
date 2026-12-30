use std::f64::consts::PI;

use allsmith_doc_model::{BodyOperation, FeatureKind, SecondSize, ShapeRef};
use allsmith_kernel_proto::{CurveKind, EdgeInfo, KernelError, SurfaceKind};

use crate::{
    checks::{assert_close, assert_part, assert_sound},
    part::{GROUND, Part, near},
    shapes::{CUT, add_block, block, extrude},
};

fn uneven(edges: &[ShapeRef], distance: f64, second: f64, on: &ShapeRef) -> FeatureKind {
    let second = Some(SecondSize { distance: second, on: on.clone() });
    FeatureKind::Chamfer { edges: edges.to_vec(), distance, second }
}

fn around(opening: &ShapeRef, thickness: f64) -> FeatureKind {
    FeatureKind::Shell { openings: vec![opening.clone()], thickness, outward: true }
}

fn reason(part: &mut Part, kind: FeatureKind) -> String {
    match part.try_add(kind) {
        Err(KernelError::Rejected { reason }) => reason,
        other => panic!("{other:?}"),
    }
}

/// The area of a block's cross-section with four rounded corners.
fn rounded(x: f64, y: f64, radius: f64) -> f64 {
    x * y - (4.0 - PI) * radius * radius
}

#[test]
fn t_worker_02_fillet_and_chamfer() {
    let edges = |part: &Part| vec![part.edge_at([10.0, 0.0, 15.0])];
    let (mut part, _) = block();
    let fillet = part.add(FeatureKind::Fillet { edges: edges(&part), radius: 2.0 });
    assert_part(&part, 1, 6000.0 - (1.0 - PI / 4.0) * 4.0 * 30.0);
    let round = part.face(|face| face.surface == SurfaceKind::Cylinder).reference.name;
    assert!(round.starts_with(&format!("{fillet}/fillet/(")), "{round}");

    let (mut part, _) = block();
    let chamfer = part.add(FeatureKind::Chamfer { edges: edges(&part), distance: 2.0, second: None });
    assert_part(&part, 1, 6000.0 - 0.5 * 4.0 * 30.0);
    let is_slanted = |d: [f64; 3]| d.iter().filter(|part| part.abs() > 0.1).count() == 2;
    let slope = part.face(|face| is_slanted(face.direction)).reference.name;
    assert!(slope.starts_with(&format!("{chamfer}/chamfer/(")), "{slope}");
}

#[test]
fn t_worker_02_rounding_every_edge_of_a_block() {
    let (mut part, _) = block();
    let edges = part.topology().bodies[0].edges.iter().map(|edge| edge.reference.clone()).collect();
    part.add(FeatureKind::Fillet { edges, radius: 1.0 });
    // The block shrunk by 1 mm on all sides, plus slabs, quarter rods and one whole ball.
    let slabs = 2.0 * (8.0 * 18.0 + 8.0 * 28.0 + 18.0 * 28.0);
    let rods = PI * (8.0 + 18.0 + 28.0);
    assert_part(&part, 1, 8.0 * 18.0 * 28.0 + slabs + rods + 4.0 / 3.0 * PI);
    assert_eq!(part.topology().bodies[0].faces.len(), 6 + 12 + 8);
}

#[test]
fn t_worker_02_shell() {
    let (mut part, first) = block();
    let openings = vec![part.face_facing([0.0, 0.0, 1.0])];
    let shell = part.add(FeatureKind::Shell { openings, thickness: 1.0, outward: false });
    assert_part(&part, 1, 6000.0 - 8.0 * 18.0 * 29.0);
    let names: Vec<String> = part.topology().bodies[0].faces.iter().map(|face| face.reference.name.clone()).collect();
    let inner = names.iter().filter(|name| name.starts_with(&format!("{shell}/inner/"))).count();
    assert_eq!((names.len(), inner), (11, 5), "{names:#?}");
    // The rim is what remains of the opened face, and keeps its name.
    let rim = part.face(|face| face.reference.name == format!("{first}/cap/end"));
    assert!(near(rim.origin, [5.0, 10.0, 30.0]), "{rim:?}");
    assert_close(rim.area, 200.0 - 8.0 * 18.0);
}

#[test]
fn t_worker_02_shell_of_round_bodies() {
    let mut can = Part::new();
    let sketch = can.sketch(GROUND, |draw| {
        draw.circle([0.0, 0.0], 10.0);
    });
    can.add(extrude(sketch, 20.0, BodyOperation::NewBody));
    let openings = vec![can.face_facing([0.0, 0.0, 1.0])];
    can.add(FeatureKind::Shell { openings, thickness: 2.0, outward: false });
    assert_part(&can, 1, PI * (100.0 * 20.0 - 64.0 * 18.0));
}

/// An 80 x 50 x 28 mm housing with some edges rounded first, then hollowed out from the top.
/// A rounding larger than the wall leaves a smaller one inside, any other a sharp corner.
#[test]
fn t_worker_02_shell_of_rounded_bodies() {
    const WALL: f64 = 2.5;
    let is_upright = |edge: &EdgeInfo| edge.curve == CurveKind::Line && edge.direction[2].abs() > 0.9;
    let is_low = |edge: &EdgeInfo| edge.start[2] == 0.0 && edge.end[2] == 0.0;
    type Pick = fn(&EdgeInfo) -> bool;
    let cases: [(&str, Pick, f64, f64); 7] = [
        ("large upright", is_upright, 8.0, 25061.388),
        ("small upright", is_upright, 1.0, 25913.465),
        ("large low", is_low, 8.0, 24057.076),
        ("low", is_low, 4.0, 25183.890),
        ("low, a little smaller than the wall", is_low, 2.0, 25717.382),
        ("small low", is_low, 1.0, 25882.087),
        ("none", |_| false, 0.0, 25937.5),
    ];
    for (name, picks, radius, volume) in cases {
        let mut part = Part::new();
        add_block(&mut part, [0.0, 0.0], [80.0, 50.0], 28.0, BodyOperation::NewBody);
        let edges: Vec<_> =
            part.topology().bodies[0].edges.iter().filter(|e| picks(e)).map(|e| e.reference.clone()).collect();
        if !edges.is_empty() {
            assert_eq!(edges.len(), 4, "{name}");
            part.add(FeatureKind::Fillet { edges, radius });
        }
        let openings = vec![part.face_facing([0.0, 0.0, 1.0])];
        part.add(FeatureKind::Shell { openings, thickness: WALL, outward: false });
        assert!((part.volume() - volume).abs() < 0.01, "{name}: {} instead of {volume}", part.volume());
        assert_sound(&part);
    }
}

#[test]
fn t_worker_23_an_uneven_chamfer_is_measured_on_the_named_face() {
    for is_on_side in [true, false] {
        let (mut part, _) = block();
        let [front, side] = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0]].map(|direction| part.face_facing(direction));
        let edges = [part.edge_at([10.0, 0.0, 15.0])];
        part.add(uneven(&edges, 1.0, 3.0, if is_on_side { &side } else { &front }));
        assert_part(&part, 1, 6000.0 - 0.5 * 3.0 * 30.0);
        let area = |face: &ShapeRef| part.face(|found| found.reference.name == face.name).area;
        let (less_front, less_side) = if is_on_side { (1.0, 3.0) } else { (3.0, 1.0) };
        assert_close(area(&front), (10.0 - less_front) * 30.0);
        assert_close(area(&side), (20.0 - less_side) * 30.0);
    }
}

#[test]
fn t_worker_23_an_uneven_chamfer_runs_around_a_face() {
    let (mut part, _) = block();
    let (top, side) = (part.face_facing([0.0, 0.0, 1.0]), part.face_facing([1.0, 0.0, 0.0]));
    let edges = part.topology().bodies.remove(0).edges;
    let rim: Vec<ShapeRef> =
        edges.into_iter().filter(|edge| edge.origin[2] == 30.0).map(|edge| edge.reference).collect();
    assert_eq!(rim.len(), 4);
    let not_at_all = "the face for the second size is not at every one of the edges";
    assert_eq!(reason(&mut part, uneven(&rim, 1.0, 3.0, &side)), not_at_all);
    assert_eq!(reason(&mut part, uneven(&rim, 1.0, 0.0, &top)), "the second distance must be above 0");
    let too_large = reason(&mut part, uneven(&rim, 1.0, 6.0, &top));
    assert!(too_large.starts_with("a chamfer of 1 by 6 mm does not work on these edges"), "{too_large}");

    part.add(uneven(&rim, 1.0, 3.0, &top));
    // The uppermost millimetre shrinks evenly from 10 x 20 to 4 x 14 mm.
    assert_part(&part, 1, 6000.0 - (200.0 - (200.0 - 90.0 + 12.0)));
    assert_close(part.face(|face| face.reference.name == top.name).area, 4.0 * 14.0);
}

#[test]
fn t_worker_23_an_uneven_chamfer_runs_around_a_round_edge() {
    let can = || {
        let mut can = Part::new();
        let sketch = can.sketch(GROUND, |draw| {
            draw.circle([0.0, 0.0], 10.0);
        });
        can.add(extrude(sketch, 20.0, BodyOperation::NewBody));
        can
    };
    let edges = [can().edge(|edge| edge.curve == CurveKind::Circle && edge.origin[2] == 20.0).reference];
    let (top, wall) =
        (can().face_facing([0.0, 0.0, 1.0]), can().face(|face| face.surface == SurfaceKind::Cylinder).reference);
    // Pappus: the corner piece of 1.5 mm2 turns around the axis, with its middle a third of its width inside.
    for (on, width) in [(&top, 3.0), (&wall, 1.0)] {
        let mut can = can();
        can.add(uneven(&edges, 1.0, 3.0, on));
        assert_part(&can, 1, PI * 100.0 * 20.0 - 1.5 * 2.0 * PI * (10.0 - width / 3.0));
    }
}

#[test]
fn t_worker_23_walls_grow_outward_around_the_old_surface() {
    let (mut part, _) = block();
    let (top, side) = (part.face_facing([0.0, 0.0, 1.0]), part.face_facing([1.0, 0.0, 0.0]));
    let shell = part.add(around(&top, 1.0));
    assert_part(&part, 1, 12.0 * 22.0 * 31.0 - 6000.0);
    let inside = part.face(|face| face.reference.name == side.name);
    assert!(near(inside.origin, [10.0, 10.0, 15.0]) && near(inside.direction, [-1.0, 0.0, 0.0]), "{inside:?}");
    let outside = part.face(|face| face.reference.name == format!("{shell}/outer/{}", side.name));
    assert!(near(outside.origin, [11.0, 10.0, 14.5]) && near(outside.direction, [1.0, 0.0, 0.0]), "{outside:?}");

    let (mut part, _) = block();
    let openings = vec![part.face_facing([0.0, 0.0, 1.0]), part.face_facing([0.0, 0.0, -1.0])];
    part.add(FeatureKind::Shell { openings, thickness: 1.0, outward: true });
    assert_part(&part, 1, (12.0 * 22.0 - 200.0) * 30.0);
}

#[test]
fn t_worker_23_walls_grow_outward_around_round_bodies() {
    let mut can = Part::new();
    let sketch = can.sketch(GROUND, |draw| {
        draw.circle([0.0, 0.0], 10.0);
    });
    can.add(extrude(sketch, 20.0, BodyOperation::NewBody));
    let top = can.face_facing([0.0, 0.0, 1.0]);
    can.add(around(&top, 2.0));
    assert_part(&can, 1, PI * (144.0 * 22.0 - 100.0 * 20.0));

    let (mut part, _) = block();
    let upright = [[0.0, 0.0], [10.0, 0.0], [10.0, 20.0], [0.0, 20.0]];
    let edges = upright.map(|[x, y]| part.edge_at([x, y, 15.0])).to_vec();
    part.add(FeatureKind::Fillet { edges, radius: 3.0 });
    let top = part.face_facing([0.0, 0.0, 1.0]);
    part.add(around(&top, 1.0));
    assert_part(&part, 1, rounded(12.0, 22.0, 4.0) * 31.0 - rounded(10.0, 20.0, 3.0) * 30.0);
}

#[test]
fn t_worker_23_a_hole_as_narrow_as_the_walls_has_no_room_for_them() {
    let (mut part, _) = block();
    let sketch = part.sketch(GROUND, |draw| {
        draw.circle([5.0, 10.0], 1.0);
    });
    part.add(extrude(sketch, 30.0, CUT));
    let top = part.face_facing([0.0, 0.0, 1.0]);
    let refused = reason(&mut part, around(&top, 1.0));
    assert!(refused.contains("has the same radius"), "{refused}");
    for thickness in [1.5, 4.0] {
        let refused = reason(&mut part, around(&top, thickness));
        assert!(refused.ends_with("the walls do not fit around the body"), "{thickness}: {refused}");
    }
    part.add(around(&top, 0.5));
    // The walls of the hole keep half a millimetre of it open.
    assert_part(&part, 1, (11.0 * 21.0 * 30.5 - 6000.0) + PI * (0.75 * 30.0 - 0.25 * 0.5));
}
