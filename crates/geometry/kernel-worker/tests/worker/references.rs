//! Saved references on real geometry. Each test builds a part twice, as an edit would, and
//! looks up in the second what was saved in the first.

use allsmith_doc_model::{AxisRef, BodyOperation, FeatureKind, HoleDepth, HoleStyle, PlaneRef, ShapeKind, ShapeRef};
use allsmith_kernel_proto::{BodyTopology, KernelError};
use allsmith_shape_refs::{RefError, ResolvedShape, resolve_in};

use crate::{
    checks::assert_close,
    part::{GROUND, Part, near},
    shapes::{CUT, JOIN, add_block, block, extrude},
};

const NEW: BodyOperation = BodyOperation::NewBody;

/// The middle of the shape that a reference now means.
fn find(part: &Part, reference: &ShapeRef) -> Result<[f64; 3], RefError> {
    Ok(match resolve_in(reference, &part.topology())? {
        ResolvedShape::Face(face) => face.origin,
        ResolvedShape::Edge(edge) => edge.origin,
    })
}

#[track_caller]
fn assert_found(part: &Part, reference: &ShapeRef, middle: [f64; 3]) {
    let found = find(part, reference);
    assert!(found.is_ok_and(|found| near(found, middle)), "{found:?}, expected {middle:?}");
}

/// A fillet accepts a reference only if the worker resolves it too.
fn fillet(part: &mut Part, edge: &ShapeRef) -> Result<(), KernelError> {
    part.try_add(FeatureKind::Fillet { edges: vec![edge.clone()], radius: 0.5 }).map(|_| ())
}

fn sized_block(width: f64, height: f64) -> Part {
    let mut part = Part::new();
    add_block(&mut part, [0.0, 0.0], [width, 20.0], height, NEW);
    part
}

#[test]
fn t_ref_01_references_follow_a_changed_dimension() {
    let saved = sized_block(10.0, 30.0);
    let (cap, side) = (saved.face_facing([0.0, 0.0, 1.0]), saved.face_facing([1.0, 0.0, 0.0]));
    let edge = saved.edge_at([10.0, 10.0, 30.0]);

    let mut changed = sized_block(14.0, 50.0);
    assert_found(&changed, &cap, [7.0, 10.0, 50.0]);
    assert_found(&changed, &side, [14.0, 10.0, 25.0]);
    assert_found(&changed, &edge, [14.0, 10.0, 50.0]);
    assert_eq!(fillet(&mut changed, &edge), Ok(()));
}

#[test]
fn t_seam_12_a_feature_on_a_saved_face_moves_with_it() {
    let face = sized_block(10.0, 30.0).face_facing([0.0, 0.0, 1.0]);
    for height in [30.0, 50.0] {
        let mut part = sized_block(10.0, height);
        let sketch = part.sketch(PlaneRef::on(face.clone()), |draw| {
            draw.rectangle([-1.0, -1.0], [1.0, 1.0]);
        });
        part.add(extrude(sketch, 3.0, JOIN));
        assert_close(part.volume(), 200.0 * height + 12.0);
        assert_close(part.topology().bodies[0].bounds_max[2], height + 3.0);
    }
}

#[test]
fn t_ref_02_a_removed_edge_is_lost() {
    let (mut part, _) = block();
    let (edge, neighbour) = (part.edge_at([10.0, 0.0, 15.0]), part.edge_at([0.0, 20.0, 15.0]));
    fillet(&mut part, &edge).unwrap();
    assert_eq!(find(&part, &edge), Err(RefError::Lost));
    assert_eq!(fillet(&mut part, &edge), Err(KernelError::RefLost { reference: edge }));
    assert_found(&part, &neighbour, [0.0, 20.0, 15.0]);
}

#[test]
fn t_ref_02_a_removed_face_is_lost() {
    let (mut part, _) = block();
    let top = part.face_facing([0.0, 0.0, 1.0]);
    let sketch = part.sketch(PlaneRef::Xy { offset: 20.0 }, |draw| {
        draw.rectangle([-1.0, -1.0], [11.0, 21.0]);
    });
    part.add(extrude(sketch, 20.0, CUT));
    assert_eq!(find(&part, &top), Err(RefError::Lost));
}

/// Cuts a slot across the top, which leaves two pieces of it.
fn slotted(from: f64, to: f64, end: f64) -> Part {
    let (mut part, _) = block();
    let sketch = part.sketch(PlaneRef::Xy { offset: 25.0 }, |draw| {
        draw.rectangle([-1.0, from], [end, to]);
    });
    part.add(extrude(sketch, 10.0, CUT));
    part
}

fn piece_of_top(part: &Part, y: f64) -> ShapeRef {
    part.face(|face| near(face.origin, [5.0, y, 30.0])).reference
}

#[test]
fn t_ref_03_a_split_face_is_ambiguous() {
    let top = block().0.face_facing([0.0, 0.0, 1.0]);
    for (from, to) in [(8.0, 12.0), (3.0, 5.0)] {
        let mut part = slotted(from, to, 11.0);
        assert_eq!(find(&part, &top), Err(RefError::Ambiguous));
        let shell = FeatureKind::Shell { openings: vec![top.clone()], thickness: 1.0, outward: false };
        assert_eq!(part.try_add(shell), Err(KernelError::RefAmbiguous { reference: top.clone() }));
    }
}

#[test]
fn t_ref_03_a_piece_is_never_taken_for_the_other() {
    let part = slotted(8.0, 12.0, 11.0);
    let (left, right) = (piece_of_top(&part, 4.0), piece_of_top(&part, 16.0));
    let moved = slotted(6.0, 12.0, 11.0);
    assert_found(&moved, &left, [5.0, 3.0, 30.0]);
    assert_found(&moved, &right, [5.0, 16.0, 30.0]);

    // A slot over the whole of one side leaves a single piece that has the right name.
    let half_gone = slotted(8.0, 21.0, 11.0);
    assert_found(&half_gone, &half_gone.face(|face| near(face.origin, [5.0, 4.0, 30.0])).reference, [5.0, 4.0, 30.0]);
    assert_eq!(find(&half_gone, &right), Err(RefError::Lost));
}

#[test]
fn t_ref_03_a_split_edge_is_ambiguous_and_its_pieces_are_told_apart() {
    let edge = block().0.edge_at([10.0, 10.0, 30.0]);
    let mut part = slotted(8.0, 12.0, 11.0);
    assert_eq!(find(&part, &edge), Err(RefError::Ambiguous));
    assert_eq!(fillet(&mut part, &edge), Err(KernelError::RefAmbiguous { reference: edge }));

    let piece = part.edge_at([10.0, 4.0, 30.0]);
    assert_found(&slotted(6.0, 12.0, 11.0), &piece, [10.0, 3.0, 30.0]);
}

#[test]
fn t_ref_04_an_unrelated_earlier_feature_changes_no_reference() {
    // A cut, a bump and a fillet elsewhere, all inserted before the pocket.
    let build = |is_edited: bool| {
        let (mut part, _) = block();
        if is_edited {
            part.insert(|part| {
                add_block(part, [0.0, 0.0], [3.0, 3.0], 5.0, CUT);
                let side = part.face_facing([1.0, 0.0, 0.0]);
                let sketch = part.sketch(PlaneRef::on(side), |draw| {
                    draw.circle([0.0, 0.0], 2.0);
                });
                part.add(extrude(sketch, 4.0, JOIN));
                let edge = part.edge_at([0.0, 20.0, 15.0]);
                fillet(part, &edge).unwrap();
            });
        }
        let sketch = part.sketch(PlaneRef::Xy { offset: 30.0 }, |draw| {
            draw.rectangle([4.0, 8.0], [6.0, 12.0]);
        });
        let reverse = allsmith_doc_model::ExtrudeDirection::Reverse;
        part.add(FeatureKind::Extrude {
            sketch,
            distance: 6.0,
            direction: reverse,
            until: None,
            other_side: None,
            operation: CUT,
        });
        part
    };
    let (saved, edited) = (build(false), build(true));
    assert!(edited.topology().bodies[0].faces.len() > saved.topology().bodies[0].faces.len() + 3);

    let (floor, top, side) = ([5.0, 10.0, 24.0], [5.0, 10.0, 30.0], [10.0, 10.0, 15.0]);
    for middle in [floor, top, side] {
        assert_found(&edited, &saved.face(|face| near(face.origin, middle)).reference, middle);
    }
    for middle in [[10.0, 10.0, 30.0], [5.0, 8.0, 30.0]] {
        assert_found(&edited, &saved.edge_at(middle), middle);
    }
}

/// Uses every way a face can get its name.
pub fn build_all_kinds(part: &mut Part) {
    add_block(part, [0.0, 0.0], [60.0, 40.0], 20.0, NEW);
    let sketch = part.sketch(PlaneRef::Xy { offset: 20.0 }, |draw| {
        draw.point([10.0, 10.0]);
    });
    let style = HoleStyle::Counterbore { diameter: 8.0, depth: 3.0 };
    let depth = HoleDepth::Blind { depth: 12.0 };
    let hole = part.add(FeatureKind::Hole { sketch, diameter: 4.0, depth, style, thread: None, target: None });
    part.add(FeatureKind::LinearPattern {
        source: vec![hole],
        axis: AxisRef::X,
        spacing: 15.0,
        count: 3,
        second: None,
    });
    // The slot splits the top.
    let slot = part.sketch(PlaneRef::Xy { offset: 15.0 }, |draw| {
        draw.rectangle([-1.0, 20.0], [61.0, 24.0]);
    });
    part.add(extrude(slot, 10.0, CUT));
    let edges = vec![part.edge_at([0.0, 0.0, 10.0]), part.edge_at([60.0, 0.0, 10.0])];
    part.add(FeatureKind::Fillet { edges, radius: 3.0 });
    let edges = vec![part.edge_at([0.0, 40.0, 10.0])];
    part.add(FeatureKind::Chamfer { edges, distance: 2.0, second: None });

    let ring = part.sketch(PlaneRef::Xz { offset: 0.0 }, |draw| {
        draw.rectangle([100.0, 0.0], [110.0, 5.0]);
    });
    part.add(FeatureKind::Revolve { sketch: ring, axis: AxisRef::Z, angle: 90.0, operation: NEW });
    let square = part.sketch(GROUND, |draw| {
        draw.rectangle([-30.0, -30.0], [-20.0, -20.0]);
    });
    let smaller = part.sketch(PlaneRef::Xy { offset: 10.0 }, |draw| {
        draw.rectangle([-28.0, -28.0], [-22.0, -22.0]);
    });
    part.add(FeatureKind::Loft { profiles: vec![square, smaller], ruled: true, operation: NEW });
    let openings = vec![part.face(|face| near(face.origin, [-25.0, -25.0, 10.0])).reference];
    part.add(FeatureKind::Shell { openings, thickness: 1.0, outward: false });
}

/// References with the middles of their shapes, sorted so that the order does not matter.
pub fn places(bodies: &[BodyTopology]) -> Vec<(ShapeKind, ShapeRef, [i64; 3])> {
    let round = |middle: [f64; 3]| middle.map(|value| (value * 1e6).round() as i64);
    let faces = bodies.iter().flat_map(|body| &body.faces).map(|face| (&face.reference, face.origin));
    let edges = bodies.iter().flat_map(|body| &body.edges).map(|edge| (&edge.reference, edge.origin));
    let mut places: Vec<_> =
        faces.chain(edges).map(|(reference, middle)| (reference.kind, reference.clone(), round(middle))).collect();
    places.sort_unstable();
    places
}

#[test]
fn t_ref_05_a_new_worker_gives_the_same_references() {
    let build = || {
        let mut part = Part::new();
        build_all_kinds(&mut part);
        part.topology().bodies
    };
    let first = build();
    assert_eq!(first.len(), 3);
    assert!(first.iter().flat_map(|body| &body.faces).all(|face| !face.reference.name.contains("/patch/")));
    assert_eq!(places(&first), places(&build()));
}
