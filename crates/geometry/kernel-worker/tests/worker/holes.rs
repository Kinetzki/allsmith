use std::f64::consts::PI;

use allsmith_doc_model::{FeatureId, FeatureKind, HoleDepth, HoleStyle, PlaneRef, Point2};

use crate::{checks::assert_part, part::Part, shapes::block};

const BLIND: HoleDepth = HoleDepth::Blind { depth: 20.0 };

fn drill(part: &mut Part, points: &[Point2], depth: HoleDepth, style: HoleStyle) -> FeatureId {
    let top = part.face_facing([0.0, 0.0, 1.0]);
    let sketch = part.sketch(PlaneRef::Face { face: top }, |draw| {
        for at in points {
            draw.point(*at);
        }
    });
    part.add(FeatureKind::Hole { sketch, diameter: 4.0, depth, style, thread: Some("M5".into()), target: None })
}

#[test]
fn t_worker_02_three_hole_types() {
    let counterbore = HoleStyle::Counterbore { diameter: 8.0, depth: 3.0 };
    // A 90 degree cone from radius 4 to radius 2 is 2 mm deep.
    let countersink = HoleStyle::Countersink { diameter: 8.0, angle: 90.0 };
    let cone = PI * 2.0 / 3.0 * (16.0 + 8.0 + 4.0);
    let cases = [
        (BLIND, HoleStyle::Simple, PI * 4.0 * 20.0, 6 + 2),
        (HoleDepth::Through, HoleStyle::Simple, PI * 4.0 * 30.0, 6 + 1),
        (BLIND, counterbore, PI * (16.0 * 3.0 + 4.0 * 17.0), 6 + 4),
        (HoleDepth::Through, counterbore, PI * (16.0 * 3.0 + 4.0 * 27.0), 6 + 3),
        (BLIND, countersink, cone + PI * 4.0 * 18.0, 6 + 3),
        (HoleDepth::Through, countersink, cone + PI * 4.0 * 28.0, 6 + 2),
    ];
    for (depth, style, removed, faces) in cases {
        let (mut part, _) = block();
        drill(&mut part, &[[0.0, 0.0]], depth, style);
        assert_part(&part, 1, 6000.0 - removed);
        assert_eq!(part.topology().bodies[0].faces.len(), faces, "{depth:?} {style:?}");
    }
}

#[test]
fn a_hole_is_drilled_at_every_free_point() {
    let (mut part, _) = block();
    let hole = drill(&mut part, &[[0.0, -5.0], [0.0, 5.0]], BLIND, HoleStyle::Simple);
    assert_part(&part, 1, 6000.0 - 2.0 * PI * 4.0 * 20.0);
    let names: Vec<String> = part.topology().bodies[0].faces.iter().map(|face| face.reference.name.clone()).collect();
    let count = |role: &str| names.iter().filter(|name| name.starts_with(&format!("{hole}/{role}/"))).count();
    assert_eq!((count("side"), count("floor")), (2, 2), "{names:#?}");
}
