//! Curves of a sketch that follow edges of the body (D147).

use std::collections::BTreeMap;

use allsmith_doc_model::*;

use crate::common::*;

/// The step that holds the sketch, after a box that is step 3 of the part.
const ON_BOX: u128 = 90;
/// Follows the edge of the box, between points 41 and 42.
const TAKEN: u128 = 51;
/// Follows a round edge around point 43.
const TAKEN_CIRCLE: u128 = 52;
/// Drawn by hand from point 42 to point 44.
const OWN: u128 = 53;

fn point(id: u128, at: Point2) -> SketchEntity {
    SketchEntity { id: entity_id(id), ..SketchEntity::new(SketchGeometry::Point { at }) }
}

fn curve(id: u128, geometry: SketchGeometry, follows: Option<ShapeRef>) -> SketchEntity {
    SketchEntity { id: entity_id(id), follows, ..SketchEntity::new(geometry) }
}

fn on_box() -> Sketch {
    let e = entity_id;
    let entities = vec![
        point(41, [0.0, 0.0]),
        point(42, [10.0, 0.0]),
        point(43, [5.0, 5.0]),
        point(44, [10.0, 9.0]),
        curve(TAKEN, SketchGeometry::Line { start: e(41), end: e(42) }, Some(edge(EXTRUDE))),
        curve(TAKEN_CIRCLE, SketchGeometry::Circle { center: e(43), radius: 2.0 }, Some(edge(EXTRUDE))),
        curve(OWN, SketchGeometry::Line { start: e(42), end: e(44) }, None),
    ];
    Sketch { plane: PlaneRef::Xy { offset: 5.0 }, entities, constraints: vec![] }
}

fn add(sketch: Sketch) -> Command {
    let feature = feature(ON_BOX, "On box", FeatureKind::Sketch { sketch });
    Command::AddFeature { part: PART, feature, after: None }
}

fn project() -> Project {
    apply(&full_project(), &add(on_box())).unwrap()
}

fn edited(edits: Vec<SketchEdit>) -> Result<Sketch, DocError> {
    let step = edited_sketch(&project(), PART, feature_id(ON_BOX), &edits)?;
    let FeatureKind::Sketch { sketch } = step.kind else { panic!("it stays a sketch") };
    Ok(sketch)
}

#[track_caller]
fn assert_refused(result: Result<impl std::fmt::Debug, DocError>, place: &str, why: &str) {
    match result.unwrap_err() {
        DocError::InvalidArgs { field, reason } => {
            assert_eq!(field, place);
            assert!(reason.contains(why), "{reason}");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn t_doc_49_the_body_alone_moves_a_curve_that_follows_an_edge() {
    let e = entity_id;
    let line = |start, end| SketchGeometry::Line { start: e(start), end: e(end) };
    let first = "let go of the edge first";
    let reshaped = SketchEdit::Reshape { entity: e(TAKEN), geometry: line(41, 44) };
    assert_refused(edited(vec![reshaped.clone()]), "edits[0].entity", first);
    for point in [41, 42, 43] {
        assert_refused(edited(vec![SketchEdit::MovePoint { point: e(point), to: [1.0; 2] }]), "edits[0].point", first);
    }
    let resized = SketchEdit::SetCircleRadius { circle: e(TAKEN_CIRCLE), radius: 3.0 };
    assert_refused(edited(vec![resized]), "edits[0].circle", first);

    // What is drawn by hand can change, also where it is tied to an edge.
    let own = SketchEdit::Reshape { entity: e(OWN), geometry: line(41, 44) };
    let moved = SketchEdit::MovePoint { point: e(44), to: [1.0, 2.0] };
    let marked = SketchEdit::SetConstruction { entity: e(TAKEN), construction: true };
    let sketch = edited(vec![own, moved, marked]).unwrap();
    assert_eq!((&sketch.entities[3], &sketch.entities[6].geometry), (&point(44, [1.0, 2.0]), &line(41, 44)));
    assert_eq!((sketch.entities[4].construction, &sketch.entities[4].follows), (true, &Some(edge(EXTRUDE))));
}

#[test]
fn a_curve_that_is_let_go_stays_where_it_is_and_is_an_ordinary_one() {
    let e = entity_id;
    let let_go = SketchEdit::LetGo { entity: e(TAKEN) };
    let mut expected = on_box();
    expected.entities[4].follows = None;
    assert_eq!(edited(vec![let_go.clone()]).unwrap(), expected);

    let moved = SketchEdit::MovePoint { point: e(41), to: [-3.0, 0.0] };
    expected.entities[0] = point(41, [-3.0, 0.0]);
    assert_eq!(edited(vec![let_go.clone(), moved]).unwrap(), expected, "from then on it can be changed");

    for (edits, place) in [
        (vec![let_go.clone(), let_go], "edits[1].entity"),
        (vec![SketchEdit::LetGo { entity: e(OWN) }], "edits[0].entity"),
        (vec![SketchEdit::LetGo { entity: e(41) }], "edits[0].entity"),
    ] {
        assert_refused(edited(edits), place, "does not follow an edge");
    }
    let without = edited(vec![SketchEdit::RemoveEntity { entity: e(41) }]).unwrap();
    assert_eq!(without.followers().map(|(curve, _)| curve.id).collect::<Vec<_>>(), [e(TAKEN_CIRCLE)]);
}

#[test]
fn only_curves_follow_and_only_edges_from_before_the_sketch() {
    let follows = |at: usize, reference: ShapeRef| {
        let mut sketch = on_box();
        sketch.entities[at].follows = Some(reference);
        apply(&full_project(), &add(sketch))
    };
    let place = |at: usize| format!("feature.kind.sketch.entities[{at}].follows");
    assert_refused(follows(3, edge(EXTRUDE)), &place(3), "only for lines, arcs and circles");
    assert_refused(follows(6, face(EXTRUDE)), &place(6), "must be an edge");
    let gone = follows(6, edge(77)).unwrap_err();
    assert!(matches!(&gone, DocError::NotFound { what: "feature", .. }), "{gone:?}");

    let feature = feature(ON_BOX, "On box", FeatureKind::Sketch { sketch: on_box() });
    let too_early = Command::AddFeature { part: PART, feature, after: Some(feature_id(SKETCH)) };
    assert_refused(apply(&full_project(), &too_early), &place(4), "earlier");
}

#[test]
fn a_sketch_needs_the_steps_whose_edges_it_follows() {
    let project = project();
    let steps = &project.part(PART).unwrap().features;
    let at = steps.iter().position(|step| step.id == feature_id(ON_BOX)).unwrap();
    assert_eq!(needs(steps, at), [feature_id(EXTRUDE); 4], "both faces of both edges");

    let before = Command::MoveFeature { part: PART, feature: feature_id(ON_BOX), before: Some(feature_id(EXTRUDE)) };
    assert!(apply(&project, &before).is_err(), "it would come before the box");

    let copy = PartId::new();
    let copied = apply(&project, &Command::DuplicatePart { part: PART, id: copy, name: String::new() }).unwrap();
    let steps = &copied.part(copy).unwrap().features;
    let FeatureKind::Sketch { sketch } = &steps[at].kind else { panic!("in the same place") };
    let box_of_copy = steps.iter().find(|step| step.kind.label() == "Extrude").unwrap().id;
    let followed: Vec<_> = sketch.followers().flat_map(|(_, edge)| edge.features()).collect();
    assert_eq!(followed, [box_of_copy; 4], "a copy follows its own box");
}

#[test]
fn files_name_edges_only_where_curves_follow_them() {
    let sketch = on_box();
    let json = serde_json::to_value(&sketch).unwrap();
    let names: Vec<bool> = (0..7).map(|at| json["entities"][at].get("follows").is_some()).collect();
    assert_eq!(names, [false, false, false, false, true, true, false]);
    assert_eq!(serde_json::from_value::<Sketch>(json).unwrap(), sketch);
}

#[test]
fn a_solved_sketch_is_stored_as_a_whole_or_not_at_all() {
    let e = entity_id;
    let before = project();
    let settled = |points: &[(u128, Point2)], radii: &[(u128, f64)]| {
        let mut project = before.clone();
        let points = points.iter().map(|(id, at)| (e(*id), *at)).collect();
        let radii: BTreeMap<_, _> = radii.iter().map(|(id, radius)| (e(*id), *radius)).collect();
        let result = settle(&mut project, PART, feature_id(ON_BOX), &points, &radii);
        (result, project)
    };
    let same = settled(&[(41, [0.0, 0.0]), (44, [10.0, 9.0])], &[(TAKEN_CIRCLE, 2.0)]);
    assert_eq!(same, (Ok(false), before.clone()));

    let (result, project) = settled(&[(41, [1.0, 0.0]), (44, [10.0, 9.0])], &[(TAKEN_CIRCLE, 2.5)]);
    let mut expected = on_box();
    expected.entities[0] = point(41, [1.0, 0.0]);
    expected.entities[5].geometry = SketchGeometry::Circle { center: e(43), radius: 2.5 };
    let steps = &project.part(PART).unwrap().features;
    assert_eq!(result, Ok(true));
    assert_eq!(steps.last().unwrap().kind, FeatureKind::Sketch { sketch: expected }, "also what follows edges");

    let too_far = limits::MAX_LENGTH_MM * 2.0;
    for (points, radii) in [
        (vec![(41, [1.0, 1.0]), (44, [too_far, 0.0])], vec![]),
        (vec![(41, [1.0, f64::NAN])], vec![]),
        (vec![(41, [1.0, 1.0])], vec![(TAKEN_CIRCLE, 0.0)]),
    ] {
        let (result, project) = settled(&points, &radii);
        assert!(result.is_err(), "{points:?} {radii:?}");
        assert_eq!(project, before);
    }
}
