//! Where parts can be seen in a view.

use allsmith_doc_model::{BodyOperation, Point2, Transform};
use allsmith_kernel_proto::{KernelError, KernelRequest, KernelResponse, PlacedState, SectionPlane, ViewRequest};

use crate::{
    part::{GROUND, Kernel, Part},
    shapes::{CUT, add_block, extrude},
    views::{FRONT, TOP},
};

const BOTTOM: ViewRequest = ViewRequest::new([0.0, 0.0, -1.0], [0.0, 1.0, 0.0]);

fn sightings(
    kernel: &Kernel,
    items: Vec<PlacedState>,
    groups: &[u32],
    view: ViewRequest,
) -> Result<Vec<Vec<Point2>>, KernelError> {
    match kernel.call(KernelRequest::Sightings { items, groups: groups.to_vec(), view })? {
        KernelResponse::Sightings(found) => Ok(found),
        other => panic!("{other:?}"),
    }
}

/// With a corner at the origin.
fn block(kernel: &Kernel, [x, y, z]: [f64; 3]) -> Part {
    let mut part = Part::on(kernel);
    add_block(&mut part, [0.0, 0.0], [x, y], z, BodyOperation::NewBody);
    part
}

fn is_within(points: &[Point2], low: Point2, high: Point2) -> bool {
    !points.is_empty() && points.iter().all(|at| (0..2).all(|axis| (low[axis]..=high[axis]).contains(&at[axis])))
}

#[test]
fn t_worker_35_points_lie_on_what_shows_of_a_part() {
    let kernel = Kernel::default();
    let (plate, post) = (block(&kernel, [100.0, 60.0, 5.0]), block(&kernel, [20.0, 20.0, 10.0]));
    let items = || vec![plate.placed("plate", [0.0; 3]), post.placed("post", [30.0, 20.0, 5.0])];
    let [seen_plate, seen_post] = &sightings(&kernel, items(), &[0, 1], TOP).unwrap()[..] else { panic!() };
    assert!(is_within(seen_post, [30.0, 20.0], [50.0, 40.0]), "{seen_post:?}");
    assert!(is_within(seen_plate, [0.0, 0.0], [100.0, 60.0]), "{seen_plate:?}");
    let is_on_the_post = |at: &Point2| (30.0..50.0).contains(&at[0]) && (20.0..40.0).contains(&at[1]);
    assert!(!seen_plate.iter().any(is_on_the_post), "{seen_plate:?}");
    let right_end = seen_plate.iter().filter(|at| at[0] > 80.0).count();
    assert!(right_end > 0 && right_end < seen_plate.len(), "spread over all of it: {seen_plate:?}");

    let [seen_plate, seen_post] = &sightings(&kernel, items(), &[0, 1], FRONT).unwrap()[..] else { panic!() };
    assert!(is_within(seen_plate, [0.0, 0.0], [100.0, 5.0]), "{seen_plate:?}");
    assert!(is_within(seen_post, [30.0, 5.0], [50.0, 15.0]), "{seen_post:?}");
}

#[test]
fn t_worker_35_hidden_parts_have_no_points() {
    let kernel = Kernel::default();
    let (cover, chip) = (block(&kernel, [50.0, 50.0, 10.0]), block(&kernel, [10.0, 10.0, 3.0]));
    let below = || vec![cover.placed("cover", [0.0; 3]), chip.placed("chip", [20.0, 20.0, -3.0])];
    let from_above = sightings(&kernel, below(), &[0, 1], TOP).unwrap();
    assert!(!from_above[0].is_empty() && from_above[1].is_empty(), "{from_above:?}");
    let from_below = sightings(&kernel, below(), &[0, 1], BOTTOM).unwrap();
    // From below, X points left.
    assert!(is_within(&from_below[1], [-30.0, 20.0], [-20.0, 30.0]), "{from_below:?}");

    let inside = vec![chip.placed("chip", [20.0, 20.0, 3.0]), cover.placed("cover", [0.0; 3])];
    let seen = sightings(&kernel, inside, &[0, 1], TOP).unwrap();
    assert!(seen[0].is_empty() && !seen[1].is_empty(), "{seen:?}");

    // It shows only through a gap of a few hundredths of a millimetre.
    let halves = [0.0, 50.06].map(|x| cover.placed("cover", [x, 0.0, 0.0]));
    let items = halves.into_iter().chain([chip.placed("chip", [45.0, 20.0, -3.0])]).collect();
    let seen = sightings(&kernel, items, &[0, 0, 1], TOP).unwrap();
    assert!(!seen[0].is_empty() && seen[1].is_empty(), "{seen:?}");
}

/// The pin and the wall of its hole lie on the same surface.
#[test]
fn t_worker_35_a_cut_shows_what_lies_inside() {
    let kernel = Kernel::default();
    let mut housing = block(&kernel, [40.0, 40.0, 30.0]);
    let hole = housing.sketch(GROUND, |draw| {
        draw.circle([20.0, 20.0], 6.0);
    });
    housing.add(extrude(hole, 20.0, CUT));
    let mut pin = Part::on(&kernel);
    let round = pin.sketch(GROUND, |draw| {
        draw.circle([20.0, 20.0], 6.0);
    });
    pin.add(extrude(round, 20.0, BodyOperation::NewBody));
    let clip = block(&kernel, [40.0, 5.0, 30.0]);
    let items = || {
        let front = clip.placed("clip", [0.0, -5.0, 0.0]);
        vec![housing.placed("housing", [0.0; 3]), pin.placed("pin", [0.0; 3]), front]
    };
    let whole = sightings(&kernel, items(), &[0, 1, 2], FRONT).unwrap();
    assert!(whole[0].is_empty() && whole[1].is_empty() && !whole[2].is_empty(), "{whole:?}");

    let section = Some(SectionPlane { origin: [0.0, 20.0, 0.0], normal: [0.0, -1.0, 0.0] });
    let cut = sightings(&kernel, items(), &[0, 1, 2], ViewRequest { section, ..FRONT }).unwrap();
    assert!(is_within(&cut[1], [14.0, 0.0], [26.0, 20.0]), "{:?}", cut[1]);
    assert!(is_within(&cut[0], [0.0, 0.0], [40.0, 30.0]), "{:?}", cut[0]);
    let is_on_the_pin = |at: &Point2| (14.1..25.9).contains(&at[0]) && at[1] < 19.9;
    assert!(!cut[0].iter().any(is_on_the_pin), "{:?}", cut[0]);
    assert!(cut[2].is_empty(), "it lies in front of the plane");
}

#[test]
fn t_worker_35_items_of_one_group_are_one_thing_wherever_they_stand() {
    let kernel = Kernel::default();
    let part = block(&kernel, [30.0, 10.0, 5.0]);
    let turned = PlacedState {
        transform: Transform { translation: [100.0, 0.0, 0.0], rotation: [0.0, 0.0, 0.5_f64.sqrt(), 0.5_f64.sqrt()] },
        ..part.placed("turned", [0.0; 3])
    };
    let items = || vec![part.placed("part", [0.0; 3]), turned.clone()];
    let apart = sightings(&kernel, items(), &[1, 0], TOP).unwrap();
    assert!(is_within(&apart[1], [0.0, 0.0], [30.0, 10.0]) && is_within(&apart[0], [90.0, 0.0], [100.0, 30.0]));
    let together = sightings(&kernel, items(), &[0, 0], TOP).unwrap();
    assert_eq!(together.len(), 1);
    assert_eq!(together[0].len(), apart.concat().len());
    assert_eq!(sightings(&kernel, vec![], &[], TOP).unwrap(), Vec::<Vec<Point2>>::new());
}

#[test]
fn t_worker_35_what_makes_no_sense_is_refused() {
    let kernel = Kernel::default();
    let part = block(&kernel, [10.0, 10.0, 10.0]);
    let items = || vec![part.placed("part", [0.0; 3])];
    let sideways = ViewRequest::new([0.0, 0.0, 1.0], [0.0, 0.0, 1.0]);
    let no_plane = Some(SectionPlane { origin: [0.0; 3], normal: [0.0; 3] });
    for (what, groups, view) in [
        ("no group", vec![], TOP),
        ("a group too many", vec![0, 0], TOP),
        ("a group that is too high", vec![u32::MAX], TOP),
        ("no direction that is up", vec![0], sideways),
        ("a plane without a direction", vec![0], ViewRequest { section: no_plane, ..TOP }),
    ] {
        let refused = sightings(&kernel, items(), &groups, view).unwrap_err();
        assert!(matches!(refused, KernelError::Rejected { .. }), "{what}: {refused:?}");
    }
}
