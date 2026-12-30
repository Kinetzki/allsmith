use std::f64::consts::PI;

use allsmith_doc_model::{AxisRef, BodyId, BodyOperation, FeatureId, FeatureKind, HoleDepth, HoleStyle, PlaneRef};

use crate::{
    checks::{assert_close, assert_part},
    part::{Part, near},
    shapes::{CUT, JOIN, add_block, extrude},
};

/// A plate of 100 x 20 x 5 mm with a 4 mm hole through it at (10, 10).
fn drilled_plate() -> (Part, FeatureId) {
    let mut part = Part::new();
    add_block(&mut part, [0.0, 0.0], [100.0, 20.0], 5.0, BodyOperation::NewBody);
    let sketch = part.sketch(PlaneRef::Xy { offset: 5.0 }, |draw| {
        draw.point([10.0, 10.0]);
    });
    let (depth, style) = (HoleDepth::Through, HoleStyle::Simple);
    let hole = part.add(FeatureKind::Hole { sketch, diameter: 4.0, depth, style, thread: None, target: None });
    (part, hole)
}

#[test]
fn t_worker_02_linear_pattern_repeats_a_hole() {
    let (mut part, source) = drilled_plate();
    let pattern = part.add(FeatureKind::LinearPattern {
        source: vec![source],
        axis: AxisRef::X,
        spacing: 20.0,
        count: 4,
        second: None,
    });
    assert_part(&part, 1, 10_000.0 - 4.0 * PI * 4.0 * 5.0);
    let names: Vec<String> = part.topology().bodies[0].faces.iter().map(|face| face.reference.name.clone()).collect();
    for copy in 1..4 {
        let prefix = format!("{pattern}/copy/{copy}/{source}/side/");
        assert_eq!(names.iter().filter(|name| name.starts_with(&prefix)).count(), 1, "{names:#?}");
    }
    let third = part.face(|face| face.reference.name.starts_with(&format!("{pattern}/copy/2/")));
    assert!(near(third.origin, [50.0, 10.0, 2.5]), "{third:?}");
}

#[test]
fn a_pattern_can_run_along_an_edge() {
    let (mut part, source) = drilled_plate();
    let axis = AxisRef::Edge { edge: part.edge_at([50.0, 0.0, 5.0]) };
    part.add(FeatureKind::LinearPattern { source: vec![source], axis, spacing: 20.0, count: 4, second: None });
    assert_part(&part, 1, 10_000.0 - 4.0 * PI * 4.0 * 5.0);
}

/// A round plate with one 2 x 2 x 10 mm peg standing on it, 8 mm from the middle.
fn pegged_plate(operation: BodyOperation) -> (Part, FeatureId) {
    let mut part = Part::new();
    let sketch = part.sketch(PlaneRef::Xy { offset: 0.0 }, |draw| {
        draw.circle([0.0, 0.0], 20.0);
    });
    part.add(extrude(sketch, 5.0, BodyOperation::NewBody));
    let sketch = part.sketch(PlaneRef::Xy { offset: 5.0 }, |draw| {
        draw.rectangle([7.0, -1.0], [9.0, 1.0]);
    });
    let peg = part.add(extrude(sketch, 10.0, operation));
    (part, peg)
}

#[test]
fn t_worker_02_circular_pattern_repeats_a_boss() {
    let plate = PI * 400.0 * 5.0;
    for (angle, last_direction) in [(360.0, [0.0, -8.0]), (90.0, [0.0, 8.0])] {
        let (mut part, source) = pegged_plate(JOIN);
        let pattern =
            part.add(FeatureKind::CircularPattern { source: vec![source], axis: AxisRef::Z, angle, count: 4 });
        assert_part(&part, 1, plate + 4.0 * 40.0);
        let last = part.face(|face| face.reference.name == format!("{pattern}/copy/3/{source}/cap/end"));
        assert!(near(last.origin, [last_direction[0], last_direction[1], 15.0]), "{angle}: {last:?}");
    }
}

#[test]
fn copies_of_a_new_body_are_bodies_of_the_pattern() {
    let (mut part, source) = pegged_plate(BodyOperation::NewBody);
    let feature =
        part.add(FeatureKind::CircularPattern { source: vec![source], axis: AxisRef::Z, angle: 360.0, count: 3 });
    let ids: Vec<BodyId> = part.topology().bodies.iter().map(|body| body.body).collect();
    assert_eq!(
        ids[1..],
        [BodyId { feature: source, index: 0 }, BodyId { feature, index: 0 }, BodyId { feature, index: 1 }]
    );
    assert_close(part.volume(), PI * 400.0 * 5.0 + 3.0 * 40.0);
}

#[test]
fn a_pattern_of_one_is_the_original() {
    let (mut part, source) = drilled_plate();
    let before = part.topology();
    part.add(FeatureKind::LinearPattern {
        source: vec![source],
        axis: AxisRef::X,
        spacing: 20.0,
        count: 1,
        second: None,
    });
    assert_eq!(part.topology(), before);
}

#[test]
fn t_worker_02_mirror_repeats_a_cut_on_the_other_side() {
    let mut part = Part::new();
    add_block(&mut part, [-50.0, 0.0], [50.0, 20.0], 5.0, BodyOperation::NewBody);
    let source = add_block(&mut part, [30.0, 5.0], [40.0, 10.0], 5.0, CUT);
    let mirror = part.add(FeatureKind::Mirror { source: vec![source], plane: PlaneRef::Yz { offset: 0.0 } });
    assert_part(&part, 1, 10_000.0 - 2.0 * 250.0);
    let is_far_wall = |name: &str, x: f64| name.starts_with(&format!("{mirror}/")) && (x + 40.0).abs() < 1e-6;
    let wall = part.face(|face| is_far_wall(&face.reference.name, face.origin[0]));
    assert!(near(wall.direction, [1.0, 0.0, 0.0]), "walls of a pocket face into it: {wall:?}");
}

#[test]
#[ignore = "slow"]
fn the_largest_pattern_is_built() {
    let mut part = Part::new();
    add_block(&mut part, [0.0, 0.0], [10_010.0, 20.0], 5.0, BodyOperation::NewBody);
    let sketch = part.sketch(PlaneRef::Xy { offset: 5.0 }, |draw| {
        draw.point([10.0, 10.0]);
    });
    let (depth, style) = (HoleDepth::Through, HoleStyle::Simple);
    let source = part.add(FeatureKind::Hole { sketch, diameter: 4.0, depth, style, thread: None, target: None });
    part.add(FeatureKind::LinearPattern {
        source: vec![source],
        axis: AxisRef::X,
        spacing: 10.0,
        count: 1000,
        second: None,
    });
    assert_close(part.volume(), 10_010.0 * 100.0 - 1000.0 * PI * 4.0 * 5.0);
}
