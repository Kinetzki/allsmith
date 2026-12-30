//! Hand-made topologies. The same cases run against real geometry in the worker's tests.

use allsmith_doc_model::{BodyId, FeatureId, ShapeKind, ShapeRef};
use allsmith_kernel_proto::{BodyTopology, CurveKind, EdgeInfo, FaceInfo, SurfaceKind, Topology};
use allsmith_shape_refs::{RefError, ResolvedShape, names, resolve, resolve_in};

/// A face with its neighbours written as one space-separated string.
fn face(name: &str, neighbors: &str) -> ShapeRef {
    ShapeRef {
        kind: ShapeKind::Face,
        name: name.into(),
        neighbors: neighbors.split_whitespace().map(String::from).collect(),
    }
}

/// What the worker would report for these faces.
fn topology(mut faces: Vec<ShapeRef>) -> Vec<ShapeRef> {
    names::mark_shared_names(&mut faces.iter_mut().collect::<Vec<_>>());
    faces
}

fn find(reference: &ShapeRef, faces: &[ShapeRef]) -> Result<usize, RefError> {
    resolve(reference, &faces.iter().collect::<Vec<_>>())
}

#[test]
fn t_ref_01_a_unique_face_is_found_whatever_happens_around_it() {
    let before = topology(vec![face("base/end", "base/1 base/2 base/3 base/4 cut/1"), face("base/1", "base/end")]);
    let cases = [
        ("nothing changed", "base/1 base/2 base/3 base/4 cut/1"),
        ("features were added", "base/1 base/2 base/3 base/4 cut/1 hole/1 hole/2"),
        ("a feature was removed", "base/1 base/2 base/3 base/4"),
        ("every edge was filleted", "round/a round/b round/c round/d cut/1"),
        ("the profile was drawn again", "base/5 base/6 base/7 cut/1"),
        ("the face is all that is left", ""),
    ];
    for (change, neighbors) in cases {
        let after = topology(vec![face("base/1", "base/start"), face("base/end", neighbors)]);
        assert_eq!(find(&before[0], &after), Ok(1), "{change}");
    }
}

#[test]
fn a_reference_without_neighbours_needs_a_unique_name() {
    let typed = face("base/end", "");
    assert_eq!(find(&typed, &topology(vec![face("base/end", "base/1")])), Ok(0));
    let split = topology(vec![face("base/end", "base/1"), face("base/end", "base/2")]);
    assert_eq!(find(&typed, &split), Err(RefError::Ambiguous));
}

#[test]
fn t_ref_02_a_missing_name_is_lost() {
    let reference = face("base/end", "base/1");
    assert_eq!(find(&reference, &[]), Err(RefError::Lost));
    assert_eq!(find(&reference, &topology(vec![face("base/start", "base/1")])), Err(RefError::Lost));

    let edge = ShapeRef { kind: ShapeKind::Edge, ..reference.clone() };
    assert_eq!(find(&reference, &topology(vec![edge])), Err(RefError::Lost), "an edge is not a face");
}

#[test]
fn t_ref_03_a_split_face_is_ambiguous() {
    let whole = topology(vec![face("base/end", "base/1 base/2 base/3 base/4")]).remove(0);
    let split = topology(vec![
        face("base/end", "base/1 base/2 base/3 slot/left"),
        face("base/end", "base/1 base/3 base/4 slot/right"),
    ]);
    assert_eq!(find(&whole, &split), Err(RefError::Ambiguous));

    let twins = topology(vec![face("ring/end", "ring/1 hole/1 hole/2"), face("ring/end", "ring/1 hole/1 hole/2")]);
    assert_eq!(find(&twins[0], &twins), Err(RefError::Ambiguous), "pieces with equal surroundings");
}

/// A strip cut into pieces by `cuts` slots. Each slot is a feature of its own, or all are one.
fn strip(cuts: usize, one_feature: bool) -> Vec<ShapeRef> {
    let wall = |cut: usize, side: &str| {
        if one_feature { format!("slots/{cut}/{side}") } else { format!("slot{cut}/{side}") }
    };
    (0..=cuts)
        .map(|piece| {
            let left = if piece == 0 { "base/left".into() } else { wall(piece - 1, "b") };
            let right = if piece == cuts { "base/right".into() } else { wall(piece, "a") };
            face("base/end", &format!("base/front base/back {left} {right}"))
        })
        .collect()
}

#[test]
fn t_ref_03_no_piece_is_ever_mistaken_for_another() {
    for (cuts, one_feature) in (1..=5).flat_map(|cuts| [(cuts, true), (cuts, false)]) {
        let pieces = topology(strip(cuts, one_feature));
        for (wanted, reference) in pieces.iter().enumerate() {
            for survivors in 0..1_usize << pieces.len() {
                let kept: Vec<usize> = (0..pieces.len()).filter(|i| survivors & (1 << i) != 0).collect();
                let left = topology(kept.iter().map(|i| strip(cuts, one_feature)[*i].clone()).collect());
                let expected = match kept.iter().position(|i| *i == wanted) {
                    Some(index) => Ok(index),
                    None if kept.len() > 1 => Err(RefError::Ambiguous),
                    None => Err(RefError::Lost),
                };
                assert_eq!(find(reference, &left), expected, "{cuts} cuts, piece {wanted}, left {kept:?}");
            }
        }
    }
}

#[test]
fn a_piece_that_changed_its_surroundings_is_not_guessed() {
    let pieces = topology(vec![face("base/end", "base/1 slot/left"), face("base/end", "base/1 slot/right")]);
    let drilled = |other: &[ShapeRef]| {
        let mut faces = vec![face("base/end", "base/1 slot/left hole/1")];
        faces.extend_from_slice(other);
        topology(faces)
    };
    let both = drilled(&[face("base/end", "base/1 slot/right")]);
    assert_eq!(find(&pieces[0], &both), Err(RefError::Ambiguous));
    assert_eq!(find(&pieces[1], &both), Ok(1), "the piece that kept its surroundings");
    assert_eq!(find(&pieces[0], &drilled(&[])), Err(RefError::Lost));

    let healed = topology(vec![face("base/end", "base/1")]);
    assert_eq!(find(&pieces[0], &healed), Err(RefError::Lost), "the slot between the pieces is gone");
}

#[test]
fn shapes_are_found_in_any_body() {
    let info = |reference: &ShapeRef, radius| FaceInfo {
        reference: reference.clone(),
        surface: SurfaceKind::Cylinder,
        origin: [0.0; 3],
        direction: [0.0, 0.0, 1.0],
        x_direction: [1.0, 0.0, 0.0],
        area: 1.0,
        radius: Some(radius),
    };
    let edge = EdgeInfo {
        reference: ShapeRef { kind: ShapeKind::Edge, name: "a/1|a/2".into(), neighbors: vec!["a/1".into()] },
        curve: CurveKind::Line,
        start: [0.0; 3],
        end: [0.0, 0.0, 7.0],
        origin: [0.0, 0.0, 3.5],
        direction: [0.0, 0.0, 1.0],
        x_direction: [1.0, 0.0, 0.0],
        length: 7.0,
        radius: None,
    };
    let body = |faces, edges| BodyTopology {
        body: BodyId { feature: FeatureId::new(), index: 0 },
        volume: 1.0,
        area: 1.0,
        center: [0.0; 3],
        bounds_min: [0.0; 3],
        bounds_max: [1.0; 3],
        faces,
        edges,
    };
    let (first, second) = (face("a/1", "a/2"), face("b/1", "b/2"));
    let model =
        Topology { bodies: vec![body(vec![info(&first, 1.0)], vec![]), body(vec![info(&second, 2.0)], vec![edge])] };

    let Ok(ResolvedShape::Face(found)) = resolve_in(&second, &model) else { panic!("the face is in the second body") };
    assert_eq!(found.radius, Some(2.0));
    let wanted = ShapeRef { kind: ShapeKind::Edge, name: "a/1|a/2".into(), neighbors: vec![] };
    let Ok(ResolvedShape::Edge(found)) = resolve_in(&wanted, &model) else { panic!("the edge is in the second body") };
    assert_eq!(found.length, 7.0);
    assert_eq!(resolve_in(&face("a/1|a/2", ""), &model), Err(RefError::Lost));
}
