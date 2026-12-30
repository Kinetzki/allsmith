//! Sketch tools through the session (D146).

use allsmith_doc_model::{
    ConstraintRule, EntityId, FeatureId, FeatureKind, PartId, Sketch, SketchConstraint, SketchEdit, SketchEntity,
    SketchGeometry,
};
use allsmith_session::{
    Actor, ErrorCode, SessionError, SketchPlace, SketchTool, SketchToolRequest, Sketched, testing::samples::BoxPart,
};
use serde_json::json;

use crate::common::{Rig, code};

fn sketch(rig: &Rig, part: &BoxPart) -> Sketch {
    let snapshot = rig.session.snapshot();
    let steps = &snapshot.project.part(part.part).unwrap().features;
    let FeatureKind::Sketch { sketch } = &steps[0].kind else { panic!("a box begins with its sketch") };
    sketch.clone()
}

/// The corners of a box, counter-clockwise from its origin, and its sides from there on.
fn corners_and_sides(rig: &Rig, part: &BoxPart) -> (Vec<EntityId>, Vec<EntityId>) {
    let mut ids: Vec<_> = sketch(rig, part).entities.iter().map(|entity| entity.id).collect();
    let sides = ids.split_off(4);
    (ids, sides)
}

fn request(part: &BoxPart, tool: SketchTool) -> SketchToolRequest {
    let (part, sketch) = (part.part, part.sketch);
    SketchToolRequest { actor: Actor::User, base_revision: None, part, sketch, points: vec![], tool }
}

fn draw(rig: &Rig, part: &BoxPart, tool: SketchTool) -> Result<Sketched, SessionError> {
    rig.session.use_sketch_tool(request(part, tool))
}

/// How far the part reaches along x.
fn reach(rig: &Rig, part: PartId) -> [f64; 2] {
    let topology = rig.session.view().topology(part).unwrap();
    [topology.bodies[0].bounds_min[0], topology.bodies[0].bounds_max[0]]
}

#[test]
fn t_session_113_a_sketch_tool_is_one_undo_step_and_the_step_on_the_sketch_follows() {
    let rig = Rig::app();
    let part = rig.add_box("Plate", [40.0, 30.0, 10.0]);
    let (_, sides) = corners_and_sides(&rig, &part);
    let (before, revision) = (sketch(&rig, &part), rig.revision());

    let tool = SketchTool::Offset { curves: sides, distance: 5.0, closed: false };
    let Sketched { outcome, made, rules, dropped } = draw(&rig, &part, tool).unwrap();
    assert_eq!((outcome.revision, outcome.failures.len()), (revision + 1, 0));
    assert_eq!(reach(&rig, part.part), [-5.0, 45.0]);

    let after = sketch(&rig, &part);
    assert_eq!(after.entities.len(), before.entities.len() + made.len());
    assert!(made.iter().all(|entity| after.entities.contains(entity)), "as they stand in the sketch");
    assert_eq!(made.iter().filter(|entity| matches!(entity.geometry, SketchGeometry::Line { .. })).count(), 4);
    let sizes: Vec<_> = rules.iter().filter_map(|constraint| constraint.rule.number()).collect();
    assert_eq!(sizes, [5.0]);
    assert_eq!((after.constraints, dropped), (rules, vec![]));

    assert_eq!(rig.session.snapshot().undo.as_ref().unwrap().label, "Offset curves");
    rig.session.undo(Actor::User, None).unwrap();
    assert_eq!((sketch(&rig, &part), reach(&rig, part.part)), (before, [0.0, 40.0]));
}

#[test]
fn t_session_113_what_a_tool_refuses_changes_nothing() {
    let rig = Rig::app();
    let part = rig.add_box("Plate", [40.0, 30.0, 10.0]);
    let (corners, _) = corners_and_sides(&rig, &part);
    let round = |radius| SketchTool::RoundCorner { point: corners[2], radius };
    let before = rig.fingerprint();

    let too_large = draw(&rig, &part, round(50.0)).unwrap_err();
    let at_most = too_large.details["at_most"].as_f64().unwrap();
    assert_eq!(too_large.code, ErrorCode::InvalidArgs);
    assert!((at_most - 30.0).abs() < 1e-3, "{at_most}");
    let no_number = draw(&rig, &part, round(f64::NAN)).unwrap_err();
    assert_eq!((no_number.code, no_number.details), (ErrorCode::InvalidArgs, json!({ "field": "radius" })));

    let use_on = |request| code(rig.session.use_sketch_tool(request));
    let other_step = SketchToolRequest { sketch: part.extrude, ..request(&part, round(2.0)) };
    assert_eq!(use_on(other_step), ErrorCode::InvalidArgs);
    let no_step = SketchToolRequest { sketch: FeatureId::new(), ..request(&part, round(2.0)) };
    assert_eq!(use_on(no_step), ErrorCode::NotFound);
    let no_part = SketchToolRequest { part: PartId::new(), ..request(&part, round(2.0)) };
    assert_eq!(use_on(no_part), ErrorCode::NotFound);
    let agent = |base_revision| SketchToolRequest { actor: Actor::Agent, base_revision, ..request(&part, round(2.0)) };
    assert_eq!(use_on(agent(Some(rig.revision() - 1))), ErrorCode::StaleRevision);
    assert_eq!(use_on(agent(None)), ErrorCode::InvalidArgs);
    assert_eq!(rig.fingerprint(), before);
    rig.session.use_sketch_tool(agent(rig.base())).unwrap();
}

#[test]
fn t_session_113_a_later_step_that_breaks_is_kept_and_flagged() {
    let rig = Rig::app();
    let part = rig.add_box("Plate", [40.0, 30.0, 10.0]);
    let (_, sides) = corners_and_sides(&rig, &part);
    let middles = [[40.0, 15.0], [20.0, 30.0], [0.0, 15.0]];
    let trims = sides[1..].iter().zip(middles).map(|(side, at)| SketchTool::Trim { curve: *side, at });
    let failed = trims.map(|trim| draw(&rig, &part, trim).unwrap().outcome.failures);
    let failed: Vec<Vec<_>> = failed.map(|failures| failures.iter().map(|failure| failure.feature).collect()).collect();
    assert_eq!(failed, [vec![], vec![], vec![part.extrude]], "the fake kernel only sees how far the lines reach");
}

#[test]
fn t_session_113_what_has_nothing_to_do_is_refused() {
    let rig = Rig::app();
    let part = rig.add_box("Plate", [40.0, 30.0, 10.0]);
    let (corners, sides) = corners_and_sides(&rig, &part);
    let before = rig.fingerprint();
    let onto_itself = SketchTool::Mirror { entities: vec![corners[0]], line: sides[0] };
    let refused = draw(&rig, &part, onto_itself).unwrap_err();
    assert_eq!((refused.code, refused.details), (ErrorCode::InvalidArgs, json!({ "field": "entities" })));
    assert_eq!(rig.fingerprint(), before);
}

#[test]
fn t_session_113_points_to_go_around_come_in_the_same_step() {
    let rig = Rig::app();
    let part = rig.add_box("Plate", [40.0, 30.0, 10.0]);
    let (before, revision) = (sketch(&rig, &part), rig.revision());
    let point =
        SketchEntity { id: EntityId::new(), construction: false, geometry: SketchGeometry::Point { at: [9.0, 9.0] } };
    let held = SketchConstraint::new(ConstraintRule::Fixed { point: point.id, at: [9.0, 9.0] });
    let tool = |center| SketchTool::Polygon { center, sides: 6, across: 8.0, angle: 90.0, construction: false };
    let around = |points, center| {
        rig.session.use_sketch_tool(SketchToolRequest { points, ..request(&part, tool(SketchPlace::Point(center))) })
    };

    let points =
        vec![SketchEdit::AddEntity { entity: point.clone() }, SketchEdit::AddConstraint { constraint: held.clone() }];
    let Sketched { outcome, made, rules, .. } = around(points.clone(), point.id).unwrap();
    assert_eq!((outcome.revision, outcome.failures.len()), (revision + 1, 0), "a hole in the plate");
    assert_eq!((made.len(), &made[0]), (1 + 1 + 6 + 6, &point), "the centre, a circle, corners and sides");
    assert!(rules.contains(&held));
    rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(sketch(&rig, &part), before);

    let fingerprint = rig.fingerprint();
    assert_eq!(code(around(points, EntityId::new())), ErrorCode::InvalidArgs, "another point than the new one");
    assert_eq!(code(around(vec![SketchEdit::RemoveEntity { entity: point.id }], point.id)), ErrorCode::NotFound);
    assert_eq!(rig.fingerprint(), fingerprint);
}

#[test]
fn t_session_113_rules_that_have_to_go_are_handed_back() {
    let rig = Rig::app();
    let part = rig.add_box("Plate", [40.0, 30.0, 10.0]);
    let (corners, _) = corners_and_sides(&rig, &part);
    let round = SketchTool::RoundCorner { point: corners[2], radius: 4.0 };
    let made = draw(&rig, &part, round).unwrap().made;
    let arc = made.iter().find(|entity| matches!(entity.geometry, SketchGeometry::Arc { .. })).unwrap().id;

    let trimmed = draw(&rig, &part, SketchTool::Trim { curve: arc, at: [39.0, 29.0] }).unwrap();
    let is_radius = |constraint: &SketchConstraint| matches!(constraint.rule, ConstraintRule::Radius { .. });
    assert!(trimmed.dropped.iter().any(is_radius), "{:?}", trimmed.dropped);
    let left = sketch(&rig, &part);
    assert!(trimmed.dropped.iter().all(|gone| !left.constraints.contains(gone)));
    let about = |rule: &ConstraintRule| rule.entities().contains(&arc);
    assert!(!left.constraints.iter().any(|constraint| about(&constraint.rule)));
}

#[test]
fn t_session_113_several_tools_of_a_script_are_one_undo_step() {
    let rig = Rig::app();
    let part = rig.add_box("Plate", [40.0, 30.0, 10.0]);
    let (corners, _) = corners_and_sides(&rig, &part);
    let (before, base) = (sketch(&rig, &part), rig.revision());
    let ((), outcome) = rig
        .session
        .transaction(Actor::Agent, Some(base), "Round all corners", |script| {
            for point in corners {
                let round = SketchTool::RoundCorner { point, radius: 3.0 };
                let sketched = script.use_sketch_tool(part.part, part.sketch, &round)?;
                assert_eq!(sketched.outcome.revision, base, "nothing is committed yet");
                assert!(!sketched.made.is_empty());
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(outcome.revision, base + 1);
    let arcs = |sketch: Sketch| {
        sketch.entities.iter().filter(|entity| matches!(entity.geometry, SketchGeometry::Arc { .. })).count()
    };
    assert_eq!(arcs(sketch(&rig, &part)), 4);
    rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(sketch(&rig, &part), before);
}

#[test]
fn t_session_113_a_preview_shows_what_would_come_and_go() {
    let rig = Rig::app();
    let part = rig.add_box("Plate", [40.0, 30.0, 10.0]);
    let (corners, sides) = corners_and_sides(&rig, &part);
    let before = rig.fingerprint();
    let view = rig.session.view();
    let preview = |tool| view.preview_sketch_tool(part.part, part.sketch, &tool);

    let round = preview(SketchTool::RoundCorner { point: corners[2], radius: 5.0 }).unwrap();
    assert_eq!(round.replaced, [sides[1], sides[2]]);
    assert!(round.dropped.is_empty());
    let ids: Vec<_> = round.entities.iter().map(|entity| entity.id).collect();
    assert!(!ids.contains(&corners[0]), "nothing drawn goes through it");
    for entity in &round.entities {
        assert!(entity.geometry.points().iter().all(|point| ids.contains(point)), "{entity:?} has its points with it");
    }
    let curves = round.entities.iter().filter(|entity| !entity.geometry.points().is_empty());
    assert_eq!(curves.count(), 3, "an arc and two shorter sides");

    let trim = preview(SketchTool::Trim { curve: sides[0], at: [20.0, 0.0] }).unwrap();
    assert_eq!((trim.entities, trim.replaced), (vec![], vec![sides[0]]));
    assert_eq!(code(preview(SketchTool::RoundCorner { point: corners[2], radius: 50.0 })), ErrorCode::InvalidArgs);
    assert_eq!(rig.fingerprint(), before);
}
