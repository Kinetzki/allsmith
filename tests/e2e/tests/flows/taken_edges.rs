//! A sketch that follows edges of the body, on real geometry (D147).

use allsmith_doc_model::{
    BodyOperation, Command, Feature, FeatureKind, PlaneRef, ShapeKind, ShapeRef, Sketch, SketchEdit, SketchGeometry,
};
use allsmith_session::{
    Actor, HostMode, Session, TakeEdgesRequest,
    testing::samples::{BoxPart, box_part, extrude},
};
use serde_json::json;

use crate::support::{add, assert_near, edge, is_front_top, open, user};

/// Moves the far side of the box.
fn lengthen(session: &Session, part: &BoxPart, length: f64) {
    let project = session.snapshot().project.clone();
    let FeatureKind::Sketch { sketch } = &project.part(part.part).unwrap().features[0].kind else { unreachable!() };
    let far = sketch.entities.iter().filter_map(|entity| match entity.geometry {
        SketchGeometry::Point { at: [x, y] } if x > 0.0 => Some((entity.id, y)),
        _ => None,
    });
    let edits = far.map(|(point, y)| SketchEdit::MovePoint { point, to: [length, y] }).collect();
    let outcome = user(session, vec![Command::EditSketch { part: part.part, sketch: part.sketch, edits }]).unwrap();
    assert_eq!(outcome.failures, []);
}

/// How much material the box and its lid hold, and how far they reach along X.
fn sizes(session: &Session, part: &BoxPart) -> [[f64; 2]; 2] {
    let topology = session.view().topology(part.part).unwrap();
    let [case, lid] = &topology.bodies[..] else { panic!("a box and a lid, not {} bodies", topology.bodies.len()) };
    [case, lid].map(|body| {
        let ends = body.edges.iter().flat_map(|edge| [edge.start, edge.end]);
        [body.volume, ends.map(|[x, ..]| x).fold(f64::NEG_INFINITY, f64::max)]
    })
}

#[test]
fn t_seam_112_a_lid_follows_the_rim_of_its_box() {
    let folder = tempfile::tempdir().unwrap();
    let session = open(folder.path(), HostMode::App);
    let part = box_part("Box", [30.0, 20.0, 10.0]);
    user(&session, part.commands.clone()).unwrap();
    let rim = edge(&session, part.part, |edge| is_front_top(edge, 10.0));
    let top = ShapeRef { kind: ShapeKind::Face, name: format!("{}/cap/end", part.extrude), neighbors: vec![] };
    let empty = Sketch { plane: PlaneRef::Face { face: top.clone() }, entities: vec![], constraints: vec![] };
    let (sketch, draw) = add(part.part, FeatureKind::Sketch { sketch: empty });
    user(&session, vec![draw]).unwrap();
    let request = TakeEdgesRequest {
        actor: Actor::User,
        base_revision: None,
        part: part.part,
        sketch,
        shapes: vec![top],
        construction: false,
    };
    let taken = session.take_edges(request).unwrap();
    assert_eq!((taken.made.len(), taken.left_out), (8, vec![]), "four corners and four lines");
    let add_step = |feature: Feature, after| vec![Command::AddFeature { part: part.part, feature, after }];
    user(&session, add_step(extrude(sketch, 3.0, BodyOperation::NewBody), None)).unwrap();
    let assert_sizes = |expected: [[f64; 2]; 2]| {
        let sizes = sizes(&session, &part);
        sizes.concat().into_iter().zip(expected.concat()).for_each(|(made, expected)| assert_near(made, expected));
    };
    assert_sizes([[6000.0, 30.0], [1800.0, 30.0]]);

    lengthen(&session, &part, 40.0);
    assert_sizes([[8000.0, 40.0], [2400.0, 40.0]]);

    let round = Feature::new(FeatureKind::Fillet { edges: vec![rim.clone()], radius: 2.0 });
    let outcome = user(&session, add_step(round, Some(part.extrude))).unwrap();
    let flagged = outcome.failures.iter().find(|failure| failure.feature == sketch).unwrap();
    let expected = (json!("REF_LOST"), "an edge that the sketch follows no longer exists");
    assert_eq!((json!(flagged.code), &*flagged.message), expected);
    assert_eq!(flagged.details["edges"][0]["reference"]["name"], json!(rim.name));
    let strays = session.snapshot().parts[&part.part].strays[&sketch].clone();
    assert_eq!(strays.len(), 1);

    let let_go = strays.into_iter().map(|entity| SketchEdit::LetGo { entity }).collect();
    let repaired = user(&session, vec![Command::EditSketch { part: part.part, sketch, edits: let_go }]).unwrap();
    assert_eq!(repaired.failures, []);
    // The sides of the lid still follow their edges, which end where the rounding begins.
    let [_, lid] = sizes(&session, &part);
    assert_near(lid[0], 40.0 * 18.0 * 3.0);
}
