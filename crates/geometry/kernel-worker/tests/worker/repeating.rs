//! Several steps that are repeated together, also in two directions.

use std::{collections::BTreeMap, f64::consts::PI};

use allsmith_doc_model::{
    AxisRef, BodyId, ExtrudeDirection, FeatureId, FeatureKind, HoleDepth, HoleStyle, PlaneRef, Point2, SecondRow,
};
use allsmith_kernel_proto::KernelError;

use crate::{
    checks::{assert_close, assert_part},
    part::{Part, near},
    shapes::{CUT, JOIN, NEW, add_block, extrude},
};

const PLATE: f64 = 300.0 * 300.0 * 5.0;
/// What a block of 10 x 10 x 10 mm adds, with a hole through it and the plate, and a pocket of 4 x 10 x 2 mm.
const EACH: f64 = 1000.0 - PI * 4.0 * 15.0 - 80.0;

fn drill(part: &mut Part, at: Point2, height: f64) -> FeatureId {
    let sketch = part.sketch(PlaneRef::Xy { offset: height }, |draw| {
        draw.point(at);
    });
    let (depth, style) = (HoleDepth::Through, HoleStyle::Simple);
    part.add(FeatureKind::Hole { sketch, diameter: 4.0, depth, style, thread: None, target: None })
}

/// A plate that reaches from -100 to 200 mm. On it stands a block with a hole through both, and beside it is a pocket.
/// The steps are named in another order than the one in which they were made.
fn plate_with_three_steps() -> (Part, Vec<FeatureId>) {
    let mut part = Part::new();
    add_block(&mut part, [-100.0, -100.0], [200.0, 200.0], 5.0, NEW);
    let top = PlaneRef::Xy { offset: 5.0 };
    let outline = part.sketch(top.clone(), |draw| {
        draw.rectangle([10.0, 10.0], [20.0, 20.0]);
    });
    let block = part.add(extrude(outline, 10.0, JOIN));
    let hole = drill(&mut part, [15.0, 15.0], 15.0);
    let sketch = part.sketch(top, |draw| {
        draw.rectangle([22.0, 10.0], [26.0, 20.0]);
    });
    let direction = ExtrudeDirection::Reverse;
    let (until, other_side) = (None, None);
    let pocket = part.add(FeatureKind::Extrude { sketch, distance: 2.0, direction, until, other_side, operation: CUT });
    assert_part(&part, 1, PLATE + EACH);
    (part, vec![pocket, block, hole])
}

fn row(source: Vec<FeatureId>, spacing: f64, count: u32) -> FeatureKind {
    FeatureKind::LinearPattern { source, axis: AxisRef::X, spacing, count, second: None }
}

fn grid(source: Vec<FeatureId>, spacing: f64, [count, rows]: [u32; 2]) -> FeatureKind {
    let second = Some(SecondRow { axis: AxisRef::Y, spacing, count: rows });
    FeatureKind::LinearPattern { source, axis: AxisRef::X, spacing, count, second }
}

/// Where the ends of the holes' walls lie that this pattern made, by the name of their place.
fn holes(part: &Part, pattern: FeatureId, hole: FeatureId) -> BTreeMap<String, [f64; 3]> {
    let faces = part.topology().bodies.into_iter().flat_map(|body| body.faces);
    let of_copy = faces.filter_map(|face| {
        let rest = face.reference.name.strip_prefix(&format!("{pattern}/copy/"))?;
        let (place, source) = rest.split_once('/')?;
        source.starts_with(&format!("{hole}/side/")).then(|| (place.to_owned(), face.origin))
    });
    of_copy.collect()
}

#[test]
fn t_worker_26_each_copy_has_all_the_steps_whatever_their_order() {
    let (mut part, source) = plate_with_three_steps();
    let steps = source.clone();
    let pattern = part.add(row(source, 30.0, 4));
    assert_part(&part, 1, PLATE + 4.0 * EACH);
    let faces = part.topology().bodies.remove(0).faces;
    for copy in 1..4 {
        for step in &steps {
            let prefix = format!("{pattern}/copy/{copy}/{step}/");
            assert!(faces.iter().any(|face| face.reference.name.starts_with(&prefix)), "{prefix}");
        }
    }
    let holes = holes(&part, pattern, steps[2]);
    assert_eq!(holes.keys().collect::<Vec<_>>(), ["1", "2", "3"]);
    assert!(near(holes["3"], [105.0, 15.0, 7.5]), "{holes:?}");
}

#[test]
fn t_worker_26_a_second_direction_makes_a_grid() {
    let (mut part, source) = plate_with_three_steps();
    let hole = source[2];
    let pattern = part.add(grid(source, 30.0, [3, 2]));
    assert_part(&part, 1, PLATE + 6.0 * EACH);
    let holes = holes(&part, pattern, hole);
    let expected =
        [("0x1", [0.0, 1.0]), ("1", [1.0, 0.0]), ("1x1", [1.0, 1.0]), ("2", [2.0, 0.0]), ("2x1", [2.0, 1.0])];
    assert_eq!(holes.len(), expected.len());
    for (name, [x, y]) in expected {
        assert!(near(holes[name], [15.0 + 30.0 * x, 15.0 + 30.0 * y, 7.5]), "{name}: {holes:?}");
    }
}

#[test]
#[ignore = "slow"]
fn t_worker_26_ten_by_ten_places() {
    let (mut part, source) = plate_with_three_steps();
    part.add(grid(source, 18.0, [10, 10]));
    assert_part(&part, 1, PLATE + 100.0 * EACH);
}

#[test]
fn t_worker_26_steps_go_around_an_axis_and_to_the_other_side_together() {
    let (mut part, source) = plate_with_three_steps();
    let hole = source[2];
    let ring = part.add(FeatureKind::CircularPattern { source, axis: AxisRef::Z, angle: 360.0, count: 4 });
    assert_part(&part, 1, PLATE + 4.0 * EACH);
    let around = holes(&part, ring, hole);
    assert!(near(around["1"], [-15.0, 15.0, 7.5]) && near(around["3"], [15.0, -15.0, 7.5]), "{around:?}");

    let (mut part, source) = plate_with_three_steps();
    let mirror = part.add(FeatureKind::Mirror { source, plane: PlaneRef::Yz { offset: 0.0 } });
    assert_part(&part, 1, PLATE + 2.0 * EACH);
    assert!(near(holes(&part, mirror, hole)["1"], [-15.0, 15.0, 7.5]));
}

/// Two blocks of 10 x 10 x 10 mm, of which the first one has a hole, and what makes them.
fn two_bodies() -> (Part, Vec<FeatureId>) {
    let mut part = Part::new();
    let first = add_block(&mut part, [0.0, 0.0], [10.0, 10.0], 10.0, NEW);
    let hole = drill(&mut part, [5.0, 5.0], 10.0);
    let second = add_block(&mut part, [0.0, 20.0], [10.0, 30.0], 10.0, NEW);
    (part, vec![hole, second, first])
}

#[test]
fn t_worker_26_what_changes_a_body_changes_its_copy_at_the_same_place() {
    let drilled = 1000.0 - PI * 4.0 * 10.0;
    let build = |counts| {
        let (mut part, source) = two_bodies();
        let feature = part.add(grid(source, 50.0, counts));
        let [count, rows] = counts;
        assert_part(&part, (2 * count * rows) as usize, f64::from(count * rows) * (drilled + 1000.0));
        let bodies = part.topology().bodies.into_iter().filter(|body| body.body.feature == feature);
        bodies.map(|body| (body.body, body.bounds_min)).collect::<BTreeMap<_, _>>()
    };
    let (small, large) = (build([2, 2]), build([3, 2]));
    assert_eq!((small.len(), large.len()), (6, 10));
    // A longer row gives none of the copies another number.
    for (body, at) in &small {
        assert!(near(large[body], *at), "{body:?} went from {at:?} to {:?}", large[body]);
    }

    let (mut part, source) = two_bodies();
    let feature = part.add(row(source, 50.0, 2));
    let volumes: BTreeMap<_, _> = part.topology().bodies.iter().map(|body| (body.body, body.volume)).collect();
    assert_close(volumes[&BodyId { feature, index: 0 }], drilled);
    assert_close(volumes[&BodyId { feature, index: 1 }], 1000.0);
}

#[test]
fn t_worker_26_patterns_that_cannot_be_made_are_refused() {
    let (mut part, source) = plate_with_three_steps();
    let gone = FeatureId::new();
    let named = |second: Vec<FeatureId>| source.iter().copied().chain(second).collect::<Vec<_>>();
    for (kind, expected) in [
        (row(named(vec![gone]), 30.0, 2), "a feature to repeat does not exist at this point"),
        (grid(source.clone(), 1.0, [40, 30]), "the count must be between 1 and 1000"),
        (grid(source.clone(), 1.0, [2, 0]), "the count must be between 1 and 1000"),
        (grid(source.clone(), 0.0, [2, 2]), "the spacing must be above 0"),
    ] {
        match part.try_add(kind) {
            Err(KernelError::Rejected { reason }) => assert_eq!(reason, expected),
            other => panic!("{expected}: {other:?}"),
        }
    }
    assert_part(&part, 1, PLATE + EACH);
}
