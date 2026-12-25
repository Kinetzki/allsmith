//! Parts and boards must agree on what a sketch encloses.

use std::{collections::BTreeSet, f64::consts::PI};

use allsmith_doc_model::{BodyOperation, FeatureKind};
use allsmith_sketch_outline::{Loop, SegmentKind, outline};

use crate::{
    checks::{assert_close, assert_part},
    part::{Drawing, GROUND, Part},
    shapes::extrude,
};

/// What the loop encloses, below 0 where it runs clockwise.
fn area(line: &Loop) -> f64 {
    let part = |curve: &allsmith_sketch_outline::Curve| {
        let segment = &curve.segment;
        let sign = if segment.clockwise { -1.0 } else { 1.0 };
        let round = segment.radius * segment.radius / 2.0;
        let straight = |from: [f64; 2], to: [f64; 2]| (from[0] * to[1] - from[1] * to[0]) / 2.0;
        match segment.kind {
            SegmentKind::Line => straight(segment.start, segment.end),
            SegmentKind::Circle => sign * 2.0 * PI * round,
            SegmentKind::Arc => {
                let angle = |at: [f64; 2]| (at[1] - segment.center[1]).atan2(at[0] - segment.center[0]);
                let turn = (sign * (angle(segment.end) - angle(segment.start))).rem_euclid(2.0 * PI);
                let pie = straight(segment.start, segment.center) + straight(segment.center, segment.end);
                sign * turn * round + pie
            }
        }
    };
    line.curves.iter().map(part).sum()
}

/// A board of 40 x 30 mm with one rounded corner, a notch in its right side, a slot and two round
/// holes.
fn board(draw: &mut Drawing) {
    let corners = [[5.0, 0.0], [40.0, 0.0], [40.0, 12.0], [35.0, 12.0], [35.0, 18.0], [40.0, 18.0], [40.0, 30.0]];
    for ends in corners.windows(2) {
        draw.line(ends[0], ends[1]);
    }
    draw.line([0.0, 30.0], [40.0, 30.0]);
    draw.line([0.0, 30.0], [0.0, 5.0]);
    draw.arc([5.0, 5.0], [0.0, 5.0], [5.0, 0.0]);

    draw.line([10.0, 20.0], [20.0, 20.0]);
    draw.arc([20.0, 22.0], [20.0, 20.0], [20.0, 24.0]);
    draw.line([20.0, 24.0], [10.0, 24.0]);
    draw.arc([10.0, 22.0], [10.0, 24.0], [10.0, 20.0]);
    draw.circle([8.0, 8.0], 1.6);
    draw.circle([30.0, 8.0], 1.6);
}

#[test]
fn t_seam_36_a_solid_has_the_loops_of_the_outline_of_its_sketch() {
    const THICKNESS: f64 = 1.6;
    let mut part = Part::new();
    let (sketch, drawn) = part.sketch_with(GROUND, board);
    let region = outline(&drawn).unwrap();
    let loops: Vec<&Loop> = std::iter::once(&region.edge).chain(&region.cutouts).collect();
    assert_eq!(loops.iter().map(|line| line.curves.len()).collect::<Vec<_>>(), [9, 4, 1, 1]);
    let enclosed: f64 = loops.iter().map(|line| area(line)).sum();
    let (corner, slot, hole) = ((1.0 - PI / 4.0) * 25.0, 40.0 + PI * 4.0, PI * 1.6 * 1.6);
    assert_close(enclosed, 1200.0 - 30.0 - corner - slot - 2.0 * hole);

    let solid = part.add(extrude(sketch, THICKNESS, BodyOperation::NewBody));
    assert_part(&part, 1, enclosed * THICKNESS);
    let names = part.topology().bodies.remove(0).faces.into_iter().map(|face| face.reference.name);
    let mut expected: BTreeSet<String> =
        loops.iter().flat_map(|line| &line.curves).map(|curve| format!("{solid}/side/{}", curve.entity)).collect();
    assert_eq!(expected.len(), 15);
    expected.extend(["start", "end"].map(|end| format!("{solid}/cap/{end}")));
    assert_eq!(names.collect::<BTreeSet<_>>(), expected);
}

type Draw = fn(&mut Drawing);

/// Several areas side by side make a part but no board. Apart from that, both refuse the same.
#[test]
fn t_seam_36_a_sketch_without_an_outline_makes_no_solid() {
    let cases: [(&str, Draw); 3] = [
        ("open", |draw| {
            draw.line([0.0, 0.0], [10.0, 0.0]);
            draw.line([10.0, 0.0], [10.0, 10.0]);
        }),
        ("crossing", |draw| {
            draw.rectangle([0.0, 0.0], [10.0, 10.0]);
            draw.rectangle([5.0, 5.0], [15.0, 15.0]);
        }),
        ("empty", |_| {}),
    ];
    for (name, draw) in cases {
        let mut part = Part::new();
        let (sketch, drawn) = part.sketch_with(GROUND, draw);
        assert!(outline(&drawn).is_err(), "{name}");
        let solid: FeatureKind = extrude(sketch, 1.0, BodyOperation::NewBody);
        assert!(part.try_add(solid).is_err(), "{name}");
    }
}
