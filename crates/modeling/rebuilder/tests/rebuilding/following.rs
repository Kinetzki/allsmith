//! Sketches that follow edges of the body below them (D147).

use allsmith_doc_model::{
    EntityId, Feature, FeatureId, FeatureKind, Part, PlaneRef, Point2, ShapeKind, ShapeRef, Sketch, SketchEntity,
    SketchGeometry,
};
use allsmith_kernel_proto::NotDrawn;
use allsmith_rebuilder::{BuiltPart, FailureCode, FeatureStatus};
use serde_json::json;

use crate::common::*;

/// The sides of a box as the fake kernel names them.
const LEFT: u32 = 1;
const RIGHT: u32 = 2;
const FRONT: u32 = 3;

fn rim(solid: FeatureId, side: u32) -> ShapeRef {
    ShapeRef { kind: ShapeKind::Edge, name: format!("{solid}/cap/end|{solid}/side/{side}"), neighbors: vec![] }
}

fn drawn(step: &Feature) -> &Sketch {
    match &step.kind {
        FeatureKind::Sketch { sketch } => sketch,
        other => panic!("{other:?} is no sketch"),
    }
}

/// A box, and a lid on it. The sketch of the lid follows the left, front and right edges of the box's top, and closes
/// the outline with a line of its own.
struct Lid {
    part: Part,
    /// The steps: the sketch of the box, the box, the sketch of the lid, the lid.
    ids: [FeatureId; 4],
    /// The left, front and right line.
    lines: [EntityId; 3],
}

fn lid(size: [f64; 3]) -> Lid {
    let [base, solid] = cube(0.0, size);
    let corners = [[0.0, size[1]], [0.0, 0.0], [size[0], 0.0], [size[0], size[1]]];
    let points = corners.map(|at| SketchEntity::new(SketchGeometry::Point { at }));
    let line = |from: usize, to: usize, follows| {
        let geometry = SketchGeometry::Line { start: points[from].id, end: points[to].id };
        SketchEntity { follows, ..SketchEntity::new(geometry) }
    };
    // The fake's edges run along the axes.
    let lines = [
        line(1, 0, Some(rim(solid.id, LEFT))),
        line(1, 2, Some(rim(solid.id, FRONT))),
        line(2, 3, Some(rim(solid.id, RIGHT))),
        line(3, 0, None),
    ];
    let ids = [0, 1, 2].map(|line: usize| lines[line].id);
    let entities = points.iter().cloned().chain(lines).collect();
    let outline = Sketch { plane: PlaneRef::Xy { offset: size[2] }, entities, constraints: vec![] };
    let outline = feature(FeatureKind::Sketch { sketch: outline });
    let top = extrude(outline.id, 2.0, Default::default());
    let steps = [base, solid, outline, top];
    Lid { ids: [0, 1, 2, 3].map(|step: usize| steps[step].id), lines: ids, part: part(steps) }
}

/// The part with a box of another size.
fn resized(part: &Part, size: [f64; 2]) -> Part {
    let mut changed = part.clone();
    let FeatureKind::Sketch { sketch } = &mut changed.features[0].kind else { panic!("the box begins with it") };
    let corners: [Point2; 4] = [[0.0, 0.0], [size[0], 0.0], size, [0.0, size[1]]];
    for (point, corner) in sketch.entities.iter_mut().zip(corners) {
        point.geometry = SketchGeometry::Point { at: corner };
    }
    changed
}

/// How far a body reaches.
fn reach(built: &BuiltPart, body: usize) -> [f64; 2] {
    let [x, y, _] = built.topology.bodies[body].bounds_max;
    [x, y]
}

#[test]
fn t_rebuild_24_a_sketch_stands_where_the_edges_are_before_it_is_solved() {
    let rig = Rig::new();
    let Lid { part, ids: [base, _, outline, _], .. } = lid([30.0, 20.0, 10.0]);
    let before = rig.build(&part);
    assert_eq!(reach(&before, 1), [30.0, 20.0]);

    let (built, sent) = rig.edit(&resized(&part, [40.0, 25.0]), &before, base);
    let built = built.unwrap();
    assert_eq!(sent, ids(&part), "everything stands on the sketch of the box");
    assert_eq!((reach(&built, 0), reach(&built, 1)), ([40.0, 25.0], [40.0, 25.0]));
    let solved = built.solved_sketch(&part.features[2]).unwrap();
    let at = |entity: &SketchEntity| match entity.geometry {
        SketchGeometry::Point { at } => Some(at),
        _ => None,
    };
    let corners: Vec<Point2> = solved.entities.iter().filter_map(at).collect();
    assert_eq!(corners, [[0.0, 25.0], [0.0, 0.0], [40.0, 0.0], [40.0, 25.0]]);
    let FeatureStatus::Ok { under_constrained, .. } = &built.statuses[&outline] else { panic!("it was solved") };
    assert_eq!(under_constrained, &[], "all of its corners lie on edges");
}

#[test]
fn t_rebuild_24_the_kernel_is_asked_only_when_the_body_below_has_changed() {
    let rig = Rig::new();
    let Lid { part: following, ids: [base, _, _, top], .. } = lid([30.0, 20.0, 10.0]);
    let mut ordinary = following.clone();
    let FeatureKind::Sketch { sketch } = &mut ordinary.features[2].kind else { panic!("that of the lid") };
    sketch.entities.iter_mut().for_each(|entity| entity.follows = None);

    for (part, outlines) in [(&ordinary, 0), (&following, 1)] {
        let before = rig.build(part);
        let calls = |changed: &Part, edited| {
            let (built, sent) = rig.edit(changed, &before, edited);
            built.unwrap();
            // Every edit also asks what the part looks like, for its faces and for its meshes.
            rig.kernel.calls() - sent.len() - 2
        };
        let mut thicker = part.clone();
        set_distance(&mut thicker.features[3], 3.0);
        assert_eq!(calls(&thicker, top), 0, "a later step");
        assert_eq!(calls(&resized(part, [40.0, 25.0]), base), outlines, "a step before it");
    }
}

#[test]
fn t_rebuild_24_a_sketch_whose_edge_is_gone_or_changed_is_flagged_and_names_it() {
    let one = "an edge that the sketch follows";
    let cases = [
        (&[(LEFT, NotDrawn::Lost)][..], FailureCode::RefLost, format!("{one} no longer exists")),
        (&[(RIGHT, NotDrawn::Ambiguous)], FailureCode::RefAmbiguous, format!("{one} now matches several edges")),
        (&[(FRONT, NotDrawn::Free)], FailureCode::BuildFailed, format!("{one} is neither straight nor round")),
        (&[(FRONT, NotDrawn::Point)], FailureCode::BuildFailed, format!("{one} stands at a right angle to the sketch")),
        (
            &[(FRONT, NotDrawn::Free), (RIGHT, NotDrawn::Lost)],
            FailureCode::RefLost,
            "2 edges that the sketch follows are gone or have another form".to_owned(),
        ),
    ];
    for (spoiled, code, message) in cases {
        let rig = Rig::new();
        let Lid { part, ids: [base, solid, outline, top], lines } = lid([30.0, 20.0, 10.0]);
        let before = rig.build(&part);
        spoiled.iter().for_each(|(side, reason)| rig.kernel.spoil(&rim(solid, *side).name, *reason));
        let built = rig.edit(&resized(&part, [40.0, 25.0]), &before, base).0.unwrap();

        let failure = &built.failures[&outline];
        assert_eq!((failure.code, &failure.message), (code, &message));
        let line = |side| lines[[LEFT, FRONT, RIGHT].iter().position(|known| *known == side).unwrap()];
        let named = spoiled.iter().map(|(side, reason)| {
            json!({ "entity": line(*side), "reference": rim(solid, *side), "reason": reason.to_string() })
        });
        assert_eq!(failure.details, json!({ "edges": named.collect::<Vec<_>>() }));
        assert_eq!(built.strays[&outline], spoiled.iter().map(|(side, _)| line(*side)).collect::<Vec<_>>());
        assert_eq!(built.statuses[&top], FeatureStatus::Skipped { blocked_by: outline });
        assert_eq!(reach(&built, 0), [40.0, 25.0], "the box itself has changed");
    }
}

#[test]
fn t_rebuild_24_edges_that_no_longer_meet_are_noticed() {
    let rig = Rig::new();
    let [[low_base, low], [high_base, high]] = [0.0, 10.0].map(|offset| cube(offset, [30.0, 20.0, 10.0]));
    let points = [[0.0, 0.0], [30.0, 0.0], [30.0, 20.0]].map(|at| SketchEntity::new(SketchGeometry::Point { at }));
    let line = |from: usize, edge| {
        let geometry = SketchGeometry::Line { start: points[from].id, end: points[from + 1].id };
        SketchEntity { follows: Some(edge), ..SketchEntity::new(geometry) }
    };
    let lines = [line(0, rim(low.id, FRONT)), line(1, rim(high.id, RIGHT))];
    let second = lines[1].id;
    let entities = points.iter().cloned().chain(lines).collect();
    let corner = Sketch { plane: PlaneRef::Xy { offset: 0.0 }, entities, constraints: vec![] };
    let corner = feature(FeatureKind::Sketch { sketch: corner });
    let (base, corner_id) = (low_base.id, corner.id);
    let part = part([low_base, low, high_base, high, corner]);
    let before = rig.build(&part);
    assert!(is_ok(&before, corner_id));

    // Now the lower box is wider than the one on it.
    let built = rig.edit(&resized(&part, [40.0, 20.0]), &before, base).0.unwrap();
    let failure = &built.failures[&corner_id];
    let expected = (FailureCode::BuildFailed, "an edge that the sketch follows no longer meets the edge next to it");
    assert_eq!((failure.code, failure.message.as_str()), expected);
    assert_eq!(built.strays[&corner_id], [second]);
}

#[test]
fn t_rebuild_24_lines_of_a_deleted_step_are_named_too() {
    let rig = Rig::new();
    let Lid { mut part, ids: [_, solid, outline, _], lines } = lid([30.0, 20.0, 10.0]);
    let before = rig.build(&part);
    part.features.retain(|step| step.id != solid);
    let built = rig.rebuild(&part, Some(&before), None).unwrap();
    assert_eq!(built.failures[&outline].details, json!({ "missing_feature": solid }));
    assert_eq!(built.strays[&outline], lines);
}

#[test]
fn t_rebuild_24_a_new_sketch_that_cannot_follow_is_refused() {
    let rig = Rig::new();
    let Lid { part, ids: [_, solid, outline, _], .. } = lid([30.0, 20.0, 10.0]);
    let mut without = part.clone();
    without.features.truncate(2);
    let before = rig.build(&without);
    rig.kernel.spoil(&rim(solid, LEFT).name, NotDrawn::Lost);
    let refused = rig.edit(&part, &before, outline).0.unwrap_err();
    assert_eq!((refused.feature, refused.code), (outline, FailureCode::RefLost));
}

#[test]
fn t_rebuild_24_a_line_that_is_let_go_builds_nothing_again() {
    let rig = Rig::new();
    let Lid { mut part, ids: [_, _, outline, _], .. } = lid([30.0, 20.0, 10.0]);
    let before = rig.build(&part);
    let FeatureKind::Sketch { sketch } = &mut part.features[2].kind else { panic!("that of the lid") };
    sketch.entities.iter_mut().for_each(|entity| entity.follows = None);
    let (built, sent) = rig.edit(&part, &before, outline);
    let built = built.unwrap();
    assert_eq!(sent, [], "it lies where it was");
    assert_eq!(built.final_state, before.final_state);
    let FeatureStatus::Ok { under_constrained, .. } = &built.statuses[&outline] else { panic!("it was solved") };
    let points = drawn(&part.features[2]).entities.iter().take(4).map(|point| point.id).collect::<Vec<_>>();
    assert_eq!(under_constrained, &points, "nothing holds it any more");
}
