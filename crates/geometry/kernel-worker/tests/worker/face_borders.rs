//! The borders of flat faces, as laser cutters need them.

use allsmith_doc_model::{AxisRef, BasePlane, FeatureKind, KeptHalves, PlaneRef, Point2, ShapeRef};
use allsmith_kernel_proto::{KernelError, KernelRequest, KernelResponse, OutlineCurve, OutlineEnd, SurfaceKind};

use crate::{
    part::{GROUND, Part, first_body},
    shapes::{CUT, NEW, add_block, extrude},
};

const WITHIN: f64 = 0.01;

fn try_borders(part: &Part, face: ShapeRef, within: f64) -> Result<Vec<Vec<OutlineCurve>>, KernelError> {
    let request = KernelRequest::Borders { state: part.state.unwrap(), face, within };
    part.kernel.call(request).map(|answer| match answer {
        KernelResponse::Borders(borders) => borders,
        other => panic!("{other:?}"),
    })
}

fn ends(curve: OutlineCurve) -> [OutlineEnd; 2] {
    match curve {
        OutlineCurve::Line { start, end } | OutlineCurve::Arc { start, end, .. } => [start, end],
        OutlineCurve::Circle { .. } => panic!("a circle has no ends"),
    }
}

fn distance(a: Point2, b: Point2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// A shaft with a radius of 10 mm that ends in a plane which leans over by 30 degrees.
fn cut_at_an_angle(draw: impl FnOnce(&mut crate::part::Drawing)) -> (Part, ShapeRef) {
    let mut part = Part::new();
    let profile = part.sketch(GROUND, draw);
    let shaft = part.add(extrude(profile, 40.0, NEW));
    let plane = PlaneRef::Turned { from: BasePlane::Xy {}, around: AxisRef::X, angle: 30.0, offset: 17.0 };
    let split = part.add(FeatureKind::SplitBody { body: first_body(shaft), plane, keep: KeptHalves::Back });
    let cut = part.face(|face| face.reference.name.starts_with(&format!("{split}/cut/"))).reference;
    (part, cut)
}

/// How far a line on the slanted face gets away from the shaft's surface.
fn farthest_from_the_shaft([start, end]: [OutlineEnd; 2]) -> f64 {
    let gap = |share: f64| {
        let along = |axis: usize| start.in_space[axis] + (end.in_space[axis] - start.in_space[axis]) * share;
        // The face is longer than the shaft is wide, and so is the way to its border.
        (10.0 - along(0).hypot(along(1))).abs() / 30.0_f64.to_radians().cos()
    };
    (0..=8_u8).map(|step| gap(f64::from(step) / 8.0)).fold(0.0, f64::max)
}

#[test]
fn t_flatfile_01_the_borders_of_a_face_are_seen_from_outside_of_the_body() {
    let mut part = Part::new();
    add_block(&mut part, [0.0, 0.0], [40.0, 30.0], 5.0, NEW);
    let hole = part.sketch(GROUND, |draw| {
        draw.circle([10.0, 10.0], 3.0);
    });
    part.add(extrude(hole, 5.0, CUT));
    for side in [1.0, -1.0] {
        let borders = try_borders(&part, part.face_facing([0.0, 0.0, side]), WITHIN).unwrap();
        let (rim, hole) = if borders[0].len() == 4 { (&borders[0], &borders[1]) } else { (&borders[1], &borders[0]) };
        let [OutlineCurve::Circle { center, radius: 3.0 }] = hole[..] else { panic!("{hole:?}") };
        let corner = |x: f64, y: f64| {
            let is_it = |end: &OutlineEnd| (end.in_space[0] - x).hypot(end.in_space[1] - y) < 1e-6;
            rim.iter().flat_map(|line| ends(*line)).find(is_it).unwrap().at
        };
        let (near, wide) = (corner(0.0, 0.0), corner(40.0, 0.0));
        assert!((distance(near, wide) - 40.0).abs() < 1e-6 && (distance(near, center) - 200.0_f64.sqrt()).abs() < 1e-6);
        let turn = (wide[0] - near[0]) * (center[1] - near[1]) - (wide[1] - near[1]) * (center[0] - near[0]);
        assert!((turn - side * 400.0).abs() < 1e-6, "the hole is on the other side when seen from below: {turn}");
    }
}

#[test]
fn t_flatfile_01_free_curves_become_lines_that_lead_around() {
    let (part, cut) = cut_at_an_angle(|draw| {
        draw.circle([0.0, 0.0], 10.0);
    });
    let [border] = &try_borders(&part, cut, WITHIN).unwrap()[..] else { panic!("one border") };
    let lines: Vec<_> = border.iter().map(|line| ends(*line)).collect();
    assert!((40..200).contains(&lines.len()), "{}", lines.len());
    for (line, next) in lines.iter().zip(lines.iter().cycle().skip(1)) {
        assert!(distance(line[1].at, next[0].at) < 1e-6, "{line:?}, {next:?}");
        assert!(farthest_from_the_shaft(*line) <= WITHIN, "{line:?}");
    }
}

#[test]
fn t_flatfile_01_free_curves_and_straight_edges_follow_one_another() {
    let (part, cut) = cut_at_an_angle(|draw| {
        draw.arc([0.0, 0.0], [6.0, 8.0], [6.0, -8.0]);
        draw.line([6.0, -8.0], [6.0, 8.0]);
    });
    let [border] = &try_borders(&part, cut, WITHIN).unwrap()[..] else { panic!("one border") };
    let lines: Vec<_> = border.iter().map(|line| ends(*line)).collect();
    let is_flat_side = |[start, end]: [OutlineEnd; 2]| distance(start.at, end.at) > 10.0;
    assert_eq!(lines.iter().filter(|line| is_flat_side(**line)).count(), 1, "{lines:?}");
    for (line, next) in lines.iter().zip(lines.iter().cycle().skip(1)) {
        let meets = line.iter().any(|end| next.iter().any(|other| distance(end.at, other.at) < 1e-6));
        assert!(meets, "{line:?}, {next:?}");
        assert!(is_flat_side(*line) || farthest_from_the_shaft(*line) <= WITHIN, "{line:?}");
    }
}

#[test]
fn t_flatfile_01_only_a_flat_face_has_borders_to_cut_along() {
    let (part, cut) = cut_at_an_angle(|draw| {
        draw.circle([0.0, 0.0], 10.0);
    });
    let refused = |face, within| match try_borders(&part, face, within) {
        Err(KernelError::Rejected { reason }) => reason,
        other => panic!("{other:?}"),
    };
    let round = part.face(|face| face.surface == SurfaceKind::Cylinder).reference;
    assert_eq!(refused(round, WITHIN), "only a flat face can be cut out");
    assert!(refused(cut, 0.0).contains("above 0"));
}
