use std::f64::consts::PI;

use allsmith_doc_model::{BodyOperation, FeatureKind};
use allsmith_kernel_proto::{CurveKind, EdgeInfo, SurfaceKind};

use crate::{
    checks::{assert_close, assert_part, assert_sound},
    part::{GROUND, Part, near},
    shapes::{add_block, block, extrude},
};

#[test]
fn t_worker_02_fillet_and_chamfer() {
    let edges = |part: &Part| vec![part.edge_at([10.0, 0.0, 15.0])];
    let (mut part, _) = block();
    let fillet = part.add(FeatureKind::Fillet { edges: edges(&part), radius: 2.0 });
    assert_part(&part, 1, 6000.0 - (1.0 - PI / 4.0) * 4.0 * 30.0);
    let round = part.face(|face| face.surface == SurfaceKind::Cylinder).reference.name;
    assert!(round.starts_with(&format!("{fillet}/fillet/(")), "{round}");

    let (mut part, _) = block();
    let chamfer = part.add(FeatureKind::Chamfer { edges: edges(&part), distance: 2.0 });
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
    let shell = part.add(FeatureKind::Shell { openings, thickness: 1.0 });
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
    can.add(FeatureKind::Shell { openings, thickness: 2.0 });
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
        part.add(FeatureKind::Shell { openings, thickness: WALL });
        assert!((part.volume() - volume).abs() < 0.01, "{name}: {} instead of {volume}", part.volume());
        assert_sound(&part);
    }
}
