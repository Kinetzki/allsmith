use allsmith_doc_model::*;
use serde_json::json;
use uuid::Uuid;

use crate::common::*;

fn invalid_field(command: Command) -> String {
    match validate(&full_project(), &command) {
        Err(DocError::InvalidArgs { field, reason }) => {
            assert!(!reason.is_empty());
            field
        }
        other => panic!("{command:?}: {other:?}"),
    }
}

fn add(kind: FeatureKind) -> Command {
    Command::AddFeature { part: PART, feature: Feature::new(kind), after: None }
}

fn new_point(at: Point2) -> SketchEntity {
    SketchEntity::new(SketchGeometry::Point { at })
}

fn point(at: Point2) -> Command {
    edit_sketch(SketchEdit::AddEntity { entity: new_point(at) })
}

fn edit_sketch(edit: SketchEdit) -> Command {
    Command::EditSketch { part: PART, sketch: feature_id(SKETCH), edits: vec![edit] }
}

#[test]
fn t_doc_04_lengths_must_be_finite_positive_and_bounded() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.0, -0.0, -1.0, 1_000_000.1] {
        assert_eq!(invalid_field(add(extrude(value))), "feature.kind.distance", "{value}");
        let fillet = |radius| FeatureKind::Fillet { edges: vec![edge(EXTRUDE)], radius };
        assert_eq!(invalid_field(add(fillet(value))), "feature.kind.radius", "{value}");
        let (feature, kind) = (feature_id(FILLET), fillet(value));
        let edit = Command::EditFeature { part: PART, feature, kind, formulas: None };
        assert_eq!(invalid_field(edit), "kind.radius", "{value}");
    }
    for value in [f64::MIN_POSITIVE, 1.0, 1_000_000.0] {
        validate(&full_project(), &add(extrude(value))).unwrap();
    }
}

#[test]
fn t_doc_49_a_curve_stays_what_it_is() {
    let e = entity_id;
    let reshape = |entity, geometry| edit_sketch(SketchEdit::Reshape { entity: e(entity), geometry });
    let line = |start, end| SketchGeometry::Line { start: e(start), end: e(end) };
    let circle = |radius| SketchGeometry::Circle { center: e(11), radius };
    let cases = [
        (reshape(LINE_A, circle(1.0)), "edits[0].geometry"),
        (reshape(23, circle(1.0)), "edits[0].geometry"),
        (reshape(11, SketchGeometry::Point { at: [0.0, 0.0] }), "edits[0].entity"),
        (reshape(LINE_A, line(11, 11)), "edits[0].geometry.end"),
        (reshape(LINE_A, line(22, 11)), "edits[0].geometry.start"),
        (reshape(24, circle(0.0)), "edits[0].geometry.radius"),
    ];
    for (command, field) in cases {
        assert_eq!(invalid_field(command), field);
    }
}

#[test]
fn t_doc_04_coordinates_must_be_finite_and_bounded() {
    for value in [f64::NAN, f64::INFINITY, -1_000_000.1] {
        assert_eq!(invalid_field(point([0.0, value])), "edits[0].entity.geometry.at", "{value}");
    }
    validate(&full_project(), &point([0.0, -1_000_000.0])).unwrap();
}

#[test]
fn t_doc_04_pattern_counts_are_1_to_1000() {
    let linear = |count| {
        let source = feature_id(EXTRUDE);
        add(FeatureKind::LinearPattern { source, axis: AxisRef::X, spacing: 1.0, count })
    };
    let circular =
        |count| add(FeatureKind::CircularPattern { source: feature_id(EXTRUDE), axis: AxisRef::X, angle: 90.0, count });
    for count in [0, 1001] {
        assert_eq!(invalid_field(linear(count)), "feature.kind.count");
        assert_eq!(invalid_field(circular(count)), "feature.kind.count");
    }
    for count in [1, 1000] {
        validate(&full_project(), &linear(count)).unwrap();
        validate(&full_project(), &circular(count)).unwrap();
    }
}

#[test]
fn t_doc_04_a_sketch_has_at_most_4000_entities_and_2000_constraints() {
    let level = || SketchConstraint::new(ConstraintRule::Horizontal { line: entity_id(LINE_A) });
    let drawn = sketch();
    let filled = |entities, constraints| {
        let mut sketch = drawn.clone();
        sketch.entities.resize_with(entities, || new_point([0.0, 0.0]));
        sketch.constraints.resize_with(constraints, level);
        add(FeatureKind::Sketch { sketch })
    };
    validate(&full_project(), &filled(4000, 2000)).unwrap();
    assert_eq!(invalid_field(filled(4001, 2000)), "feature.kind.sketch.entities");
    assert_eq!(invalid_field(filled(4000, 2001)), "feature.kind.sketch.constraints");

    let edited = |edits| Command::EditSketch { part: PART, sketch: feature_id(SKETCH), edits };
    let points = |count| (0..count).map(|_| SketchEdit::AddEntity { entity: new_point([0.0, 0.0]) }).collect();
    let rules = |count| (0..count).map(|_| SketchEdit::AddConstraint { constraint: level() }).collect();
    let (points_left, rules_left) = (4000 - drawn.entities.len(), 2000 - drawn.constraints.len());
    validate(&full_project(), &edited(points(points_left))).unwrap();
    validate(&full_project(), &edited(rules(rules_left))).unwrap();
    assert_eq!(invalid_field(edited(points(points_left + 1))), format!("edits[{points_left}].entities"));
    assert_eq!(invalid_field(edited(rules(rules_left + 1))), format!("edits[{rules_left}].constraints"));
}

#[test]
fn t_doc_04_combinations_that_make_no_sense_are_refused() {
    let hole = |depth, style, thread: Option<&str>| {
        add(FeatureKind::Hole {
            sketch: feature_id(SKETCH),
            diameter: 6.0,
            depth,
            style,
            thread: thread.map(str::to_owned),
            target: None,
        })
    };
    let blind = HoleDepth::Blind { depth: 10.0 };
    let revolve = |angle| {
        add(FeatureKind::Revolve {
            sketch: feature_id(SKETCH),
            axis: AxisRef::Z,
            angle,
            operation: BodyOperation::NewBody,
        })
    };
    let boolean = |tools| add(FeatureKind::Boolean { target: body(3), tools, operation: BooleanOperation::Union });
    let loft = |profiles| add(FeatureKind::Loft { profiles, ruled: false, operation: BodyOperation::NewBody });
    let imported = |file: &str| add(FeatureKind::Imported { file: file.into(), source_name: "x".into() });
    let cases = [
        (hole(blind, HoleStyle::Counterbore { diameter: 6.0, depth: 2.0 }, None), "feature.kind.style.diameter"),
        (hole(blind, HoleStyle::Counterbore { diameter: 9.0, depth: 10.0 }, None), "feature.kind.style.depth"),
        (
            hole(HoleDepth::Through, HoleStyle::Countersink { diameter: 5.0, angle: 90.0 }, None),
            "feature.kind.style.diameter",
        ),
        (
            hole(HoleDepth::Through, HoleStyle::Countersink { diameter: 9.0, angle: 180.0 }, None),
            "feature.kind.style.angle",
        ),
        (hole(blind, HoleStyle::Simple, Some(" ")), "feature.kind.thread"),
        (revolve(0.0), "feature.kind.angle"),
        (revolve(360.1), "feature.kind.angle"),
        (boolean(vec![]), "feature.kind.tools"),
        (boolean(vec![body(3)]), "feature.kind.tools"),
        (boolean(vec![body(4), body(4)]), "feature.kind.tools"),
        (boolean(vec![body(1)]), "feature.kind.tools[0]"),
        (loft(vec![feature_id(1)]), "feature.kind.profiles"),
        (loft(vec![feature_id(1), feature_id(1)]), "feature.kind.profiles"),
        (loft(vec![feature_id(1), feature_id(3)]), "feature.kind.profiles[1]"),
        (add(FeatureKind::Fillet { edges: vec![], radius: 1.0 }), "feature.kind.edges"),
        (add(FeatureKind::Fillet { edges: vec![face(3)], radius: 1.0 }), "feature.kind.edges[0]"),
        (
            add(FeatureKind::Shell { openings: vec![edge(3)], thickness: 1.0, outward: false }),
            "feature.kind.openings[0]",
        ),
        (
            add(FeatureKind::Mirror { source: feature_id(11), plane: PlaneRef::Xy { offset: 0.0 } }),
            "feature.kind.source",
        ),
        (imported("../a.step"), "feature.kind.file"),
        (imported("a/b.step"), "feature.kind.file"),
        (imported("a\\b.step"), "feature.kind.file"),
        (imported("C:a.step"), "feature.kind.file"),
        (imported(""), "feature.kind.file"),
    ];
    for (command, field) in cases {
        assert_eq!(invalid_field(command), field);
    }
}

#[test]
fn t_doc_04_names_must_not_be_empty_or_huge() {
    for name in ["", "  \t", "a\nb", &"x".repeat(201)] {
        assert_eq!(invalid_field(Command::RenameProject { name: name.into() }), "name", "{name:?}");
    }
    let project = apply(&full_project(), &Command::RenameProject { name: "  Gear box ".into() }).unwrap();
    assert_eq!(project.name, "Gear box");
}

#[test]
fn t_doc_04_sketch_constraints_need_fitting_entities() {
    use ConstraintRule::*;
    let e = entity_id;
    let cases = [
        (Horizontal { line: e(11) }, "line"),
        (Coincident { a: e(11), b: e(21) }, "b"),
        (Coincident { a: e(11), b: e(11) }, "b"),
        (Tangent { a: e(21), b: e(22) }, "b"),
        (Equal { a: e(21), b: e(24) }, "b"),
        (Distance { a: e(21), b: e(22), value: 1.0 }, "b"),
        (Distance { a: e(11), b: e(12), value: 0.0 }, "value"),
        (Radius { curve: e(21), value: 1.0 }, "curve"),
        (Angle { a: e(21), b: e(22), degrees: f64::NAN }, "degrees"),
        (PointOn { point: e(11), curve: e(12) }, "curve"),
        (Fixed { point: e(11), at: [f64::NAN, 0.0] }, "at"),
    ];
    for (rule, field) in cases {
        let constraint = SketchConstraint::new(rule);
        let command = edit_sketch(SketchEdit::AddConstraint { constraint });
        assert_eq!(invalid_field(command), format!("edits[0].constraint.rule.{field}"));
    }
}

fn on_plane(plane: PlaneRef) -> Command {
    add(FeatureKind::Sketch { sketch: Sketch { plane, ..sketch() } })
}

fn turned(from: BasePlane, around: AxisRef, angle: f64) -> PlaneRef {
    PlaneRef::Turned { from, around, angle, offset: 0.0 }
}

#[test]
fn t_doc_46_planes_that_make_no_sense_are_refused() {
    let around_x = |angle| turned(BasePlane::Xy {}, AxisRef::X, angle);
    let middle = |first, second| PlaneRef::Middle { first, second, offset: 0.0 };
    for (plane, field) in [
        (around_x(361.0), "angle"),
        (around_x(-360.1), "angle"),
        (around_x(f64::NAN), "angle"),
        (turned(BasePlane::Face { face: edge(3) }, AxisRef::X, 10.0), "from.face"),
        (turned(BasePlane::Xz {}, AxisRef::Edge { edge: face(3) }, 10.0), "around.edge"),
        (middle(face(3), face(3)), "second"),
        (middle(edge(3), face(4)), "first"),
        (middle(face(3), edge(4)), "second"),
        (PlaneRef::Face { face: face(3), offset: f64::INFINITY }, "offset"),
        (PlaneRef::Turned { from: BasePlane::Xy {}, around: AxisRef::X, angle: 1.0, offset: 2e6 }, "offset"),
    ] {
        assert_eq!(invalid_field(on_plane(plane.clone())), format!("feature.kind.sketch.plane.{field}"));
        let mirror = add(FeatureKind::Mirror { source: feature_id(EXTRUDE), plane });
        assert_eq!(invalid_field(mirror), format!("feature.kind.plane.{field}"));
    }
    for plane in [
        around_x(360.0),
        around_x(-360.0),
        turned(BasePlane::Face { face: face(3) }, AxisRef::Edge { edge: edge(4) }, 0.0),
        middle(face(3), face(4)),
        PlaneRef::Face { face: face(3), offset: -5.0 },
    ] {
        validate(&full_project(), &on_plane(plane)).unwrap();
    }
}

#[test]
fn t_doc_46_ends_that_make_no_sense_are_refused() {
    use ExtrudeDirection::{Normal, Reverse, Symmetric};
    let ending = |distance, direction, until: Option<&ExtrudeEnd>, other_side, operation| {
        let (sketch, until) = (feature_id(SKETCH), until.cloned());
        add(FeatureKind::Extrude { sketch, distance, direction, until, other_side, operation })
    };
    let (through, at) = (ExtrudeEnd::ThroughAll, |face, offset| ExtrudeEnd::Face { face, offset });
    let (new, join) = (BodyOperation::NewBody, BodyOperation::Join { target: None });
    let (cut, share) = (BodyOperation::Cut { target: None }, BodyOperation::Intersect { target: None });
    let top = at(face(3), 0.0);
    for (command, field) in [
        (ending(0.0, Normal, Some(&through), None, new), "until"),
        (ending(0.0, Normal, Some(&through), None, join), "until"),
        (ending(0.0, Symmetric, Some(&top), None, new), "direction"),
        (ending(0.0, Normal, Some(&at(edge(3), 0.0)), None, new), "until.face"),
        (ending(0.0, Normal, Some(&at(face(3), f64::NAN)), None, new), "until.offset"),
        (ending(-1.0, Normal, Some(&top), None, new), "distance"),
        (ending(0.0, Normal, None, None, new), "distance"),
        (ending(0.0, Normal, Some(&top), Some(2.0), new), "other_side"),
        (ending(0.0, Normal, Some(&through), Some(2.0), cut), "other_side"),
        (ending(5.0, Symmetric, None, Some(2.0), new), "other_side"),
        (ending(5.0, Normal, None, Some(0.0), new), "other_side"),
    ] {
        assert_eq!(invalid_field(command), format!("feature.kind.{field}"));
    }
    for command in [
        ending(0.0, Symmetric, Some(&through), None, cut),
        ending(0.0, Reverse, Some(&through), None, share),
        ending(5.0, Reverse, Some(&at(face(3), -5.0)), None, new),
        ending(5.0, Reverse, None, Some(2.0), join),
    ] {
        validate(&full_project(), &command).unwrap();
    }
}

#[test]
fn t_doc_46_second_sizes_and_diameters_that_make_no_sense_are_refused() {
    let chamfer = |distance, on| {
        let second = Some(SecondSize { distance, on });
        add(FeatureKind::Chamfer { edges: vec![edge(3)], distance: 1.0, second })
    };
    assert_eq!(invalid_field(chamfer(0.0, face(3))), "feature.kind.second.distance");
    assert_eq!(invalid_field(chamfer(1.0, edge(3))), "feature.kind.second.on");
    validate(&full_project(), &chamfer(3.0, face(3))).unwrap();

    let diameter = |curve, value| {
        let constraint = SketchConstraint::new(ConstraintRule::Diameter { curve: entity_id(curve), value });
        edit_sketch(SketchEdit::AddConstraint { constraint })
    };
    assert_eq!(invalid_field(diameter(LINE_A, 1.0)), "edits[0].constraint.rule.curve");
    assert_eq!(invalid_field(diameter(24, 0.0)), "edits[0].constraint.rule.value");
    for round in [23, 24] {
        validate(&full_project(), &diameter(round, 5.0)).unwrap();
    }
}

#[test]
fn t_doc_46_planes_are_turned_once() {
    let read = |from| {
        let plane = json!({ "type": "turned", "from": from, "around": { "type": "x" }, "angle": 10 });
        serde_json::from_value::<PlaneRef>(plane).map_err(|error| error.to_string())
    };
    assert_eq!(read(json!({ "type": "xy" })), Ok(turned(BasePlane::Xy {}, AxisRef::X, 10.0)));
    let nested = read(json!({ "type": "turned", "from": { "type": "xy" }, "around": { "type": "y" }, "angle": 5 }));
    assert_eq!(nested.unwrap_err(), "unknown variant `turned`, expected one of `xy`, `xz`, `yz`, `face`");
    assert!(read(json!({ "type": "xy", "offset": 3 })).unwrap_err().contains("unknown field `offset`"));
}

#[test]
fn t_doc_46_what_is_not_used_is_left_out_of_the_file() {
    let step = |kind| serde_json::to_value::<FeatureKind>(kind).unwrap();
    let (sketch, edge, face) = (feature_id(SKETCH), edge(3), face(3));
    let chamfer = FeatureKind::Chamfer { edges: vec![edge.clone()], distance: 1.0, second: None };
    let shell = FeatureKind::Shell { openings: vec![face.clone()], thickness: 1.0, outward: false };
    let mirror = FeatureKind::Mirror { source: sketch, plane: PlaneRef::on(face.clone()) };
    for (kind, expected) in [
        (
            extrude(2.0),
            json!({
                "type": "extrude", "sketch": sketch, "distance": 2.0, "direction": "symmetric",
                "operation": { "type": "new_body" },
            }),
        ),
        (chamfer, json!({ "type": "chamfer", "edges": [edge], "distance": 1.0 })),
        (shell, json!({ "type": "shell", "openings": [face], "thickness": 1.0 })),
        (mirror, json!({ "type": "mirror", "source": sketch, "plane": { "type": "face", "face": face } })),
    ] {
        assert_eq!(step(kind.clone()), expected);
        assert_eq!(serde_json::from_value::<FeatureKind>(expected).unwrap(), kind);
    }
}

#[test]
fn t_doc_04_dimensions_say_which_instance_they_measure() {
    let dimension = |view, instance| Command::AddDimension {
        drawing: DRAWING,
        dimension: Dimension {
            id: DimensionId::new(),
            view: ViewId(Uuid::from_u128(view)),
            kind: DimensionKind::Linear { a: DimensionTarget { instance, shape: edge(3) }, b: None },
            text_at: [0.0, 0.0],
        },
    };
    let instance = Some(InstanceId(Uuid::from_u128(0x2102)));
    assert_eq!(invalid_field(dimension(0x3101, instance)), "dimension.kind.a.instance");
    assert_eq!(invalid_field(dimension(0x3102, None)), "dimension.kind.a.instance");
    validate(&full_project(), &dimension(0x3102, instance)).unwrap();
    validate(&full_project(), &dimension(0x3104, None)).unwrap();
}

#[test]
fn t_doc_05_missing_ids_are_not_found() {
    let gone = feature_id(0xdead);
    let missing_line = AxisRef::SketchLine { sketch: feature_id(SKETCH), line: entity_id(0xdead) };
    let on_missing_face = Sketch { plane: PlaneRef::on(face(0xdead)), ..sketch() };
    let cases = [
        (Command::DeleteFeature { part: PART, feature: gone }, "feature"),
        (Command::RenameFeature { part: PART, feature: gone, name: "x".into() }, "feature"),
        (Command::DeletePart { part: PartId::new() }, "part"),
        (Command::AddFeature { part: PART, feature: feature(50, "", extrude(1.0)), after: Some(gone) }, "feature"),
        (
            add(FeatureKind::Extrude {
                sketch: gone,
                distance: 1.0,
                direction: ExtrudeDirection::Normal,
                until: None,
                other_side: None,
                operation: BodyOperation::NewBody,
            }),
            "feature",
        ),
        (add(FeatureKind::Fillet { edges: vec![edge(0xdead)], radius: 1.0 }), "feature"),
        (
            add(FeatureKind::Revolve {
                sketch: feature_id(SKETCH),
                axis: missing_line,
                angle: 90.0,
                operation: BodyOperation::NewBody,
            }),
            "sketch entity",
        ),
        (add(FeatureKind::Sketch { sketch: on_missing_face }), "feature"),
        (edit_sketch(SketchEdit::SetPlane { plane: PlaneRef::on(face(0xdead)), formulas: None }), "feature"),
        (edit_sketch(SketchEdit::MovePoint { point: entity_id(0xdead), to: [0.0, 0.0] }), "sketch entity"),
        (edit_sketch(SketchEdit::RemoveConstraint { constraint: ConstraintId::new() }), "constraint"),
        (
            edit_sketch(SketchEdit::Reshape {
                entity: entity_id(LINE_A),
                geometry: SketchGeometry::Line { start: entity_id(11), end: entity_id(0xdead) },
            }),
            "sketch entity",
        ),
        (Command::DeleteAssembly { assembly: AssemblyId::new() }, "assembly"),
        (Command::DeleteInstance { assembly: ASSEMBLY, instance: InstanceId::new() }, "instance"),
        (Command::DeleteJoint { assembly: ASSEMBLY, joint: JointId::new() }, "joint"),
        (Command::DeleteDrawing { drawing: DrawingId::new() }, "drawing"),
        (Command::DeleteView { drawing: DRAWING, view: ViewId::new() }, "view"),
        (Command::DeleteDimension { drawing: DRAWING, dimension: DimensionId::new() }, "dimension"),
    ];
    for (command, expected) in cases {
        match validate(&full_project(), &command) {
            Err(DocError::NotFound { what, .. }) => assert_eq!(what, expected, "{command:?}"),
            other => panic!("{command:?}: {other:?}"),
        }
    }
}

/// Everything in the drawing and the joints has lost what it refers to.
fn project_without_its_part() -> Project {
    let project = apply(&full_project(), &Command::DeleteFeature { part: PART, feature: feature_id(EXTRUDE) }).unwrap();
    apply(&project, &Command::DeletePart { part: PART }).unwrap()
}

#[test]
fn broken_items_can_be_moved_and_repaired_but_not_pointed_at_something_missing() {
    let project = project_without_its_part();
    let (drawing, assembly) = (&project.drawings[0], &project.assemblies[0]);
    let not_found = |command: Command| match validate(&project, &command) {
        Err(DocError::NotFound { .. }) => {}
        other => panic!("{command:?}: {other:?}"),
    };
    for view in &drawing.views {
        let moved = DrawingView { name: "Moved".into(), position: [1.0, 2.0], ..view.clone() };
        validate(&project, &Command::EditView { drawing: DRAWING, view: moved }).unwrap();
    }
    for dimension in &drawing.dimensions {
        let moved = Dimension { text_at: [1.0, 2.0], ..dimension.clone() };
        validate(&project, &Command::EditDimension { drawing: DRAWING, dimension: moved }).unwrap();
    }
    for joint in &assembly.joints {
        let renamed = Joint { name: "Renamed".into(), flip: !joint.flip, ..joint.clone() };
        validate(&project, &Command::EditJoint { assembly: ASSEMBLY, joint: renamed }).unwrap();
    }

    let elsewhere = ViewKind::Base { model: ModelRef::Part(PART), direction: ViewDirection::Back, exploded: 0.0 };
    not_found(Command::EditView {
        drawing: DRAWING,
        view: DrawingView { kind: elsewhere, ..drawing.views[0].clone() },
    });
    let target = DimensionTarget { instance: None, shape: edge(4) };
    let kind = DimensionKind::Linear { a: target, b: None };
    not_found(Command::EditDimension {
        drawing: DRAWING,
        dimension: Dimension { kind, ..drawing.dimensions[0].clone() },
    });
    let joint = &assembly.joints[0];
    let swapped = Joint { parent: joint.child.clone(), child: joint.parent.clone(), ..joint.clone() };
    not_found(Command::EditJoint { assembly: ASSEMBLY, joint: swapped });
}

#[test]
fn a_radius_can_be_measured_on_a_round_face() {
    let target = |shape| DimensionTarget { instance: None, shape };
    let dimension = |kind| {
        let view = full_project().drawings[0].views[0].id;
        let dimension = Dimension { id: DimensionId::new(), view, kind, text_at: [0.0, 0.0] };
        Command::AddDimension { drawing: DRAWING, dimension }
    };
    for shape in [face(EXTRUDE), edge(EXTRUDE)] {
        validate(&full_project(), &dimension(DimensionKind::Radial { edge: target(shape.clone()) })).unwrap();
        validate(&full_project(), &dimension(DimensionKind::Diameter { edge: target(shape) })).unwrap();
    }
    let length_of_a_face = dimension(DimensionKind::Linear { a: target(face(EXTRUDE)), b: None });
    assert_eq!(invalid_field(length_of_a_face), "dimension.kind.a.shape");
}

#[test]
fn features_may_only_use_earlier_ones() {
    let fillet = FeatureKind::Fillet { edges: vec![edge(4)], radius: 1.0 };
    let early =
        Command::AddFeature { part: PART, feature: feature(50, "", fillet.clone()), after: Some(feature_id(EXTRUDE)) };
    assert_eq!(invalid_field(early), "feature.kind.edges[0]");
    let late = Command::AddFeature { part: PART, feature: feature(50, "", fillet), after: Some(feature_id(4)) };
    validate(&full_project(), &late).unwrap();

    let early = |kind| {
        invalid_field(Command::AddFeature { part: PART, feature: feature(50, "", kind), after: Some(feature_id(3)) })
    };
    let FeatureKind::Extrude { sketch, distance, direction: _, operation, .. } = extrude(1.0) else { unreachable!() };
    let until = Some(ExtrudeEnd::Face { face: face(4), offset: 0.0 });
    let up_to =
        FeatureKind::Extrude { sketch, distance, direction: Default::default(), until, other_side: None, operation };
    assert_eq!(early(up_to), "feature.kind.until.face");
    let second = Some(SecondSize { distance: 1.0, on: face(4) });
    let chamfer = FeatureKind::Chamfer { edges: vec![edge(3)], distance: 1.0, second };
    assert_eq!(early(chamfer), "feature.kind.second.on");
}

#[test]
fn a_deleted_id_cannot_return_behind_its_users() {
    let project = apply(&full_project(), &Command::DeleteFeature { part: PART, feature: feature_id(SKETCH) }).unwrap();
    let sketch = || feature(SKETCH, "", FeatureKind::Sketch { sketch: sketch() });
    let add = |after| Command::AddFeature { part: PART, feature: sketch(), after };
    assert!(
        matches!(validate(&project, &add(None)), Err(DocError::InvalidArgs { field, .. }) if field == "feature.id")
    );
}

#[test]
fn shape_references_name_the_features_of_their_faces() {
    let named = |kind, name: String| ShapeRef { kind, name, neighbors: vec![] }.features();
    let (a, b, c) = (feature_id(3), feature_id(4), feature_id(7));
    assert_eq!(named(ShapeKind::Face, format!("{a}/cap/end")), [a]);
    assert_eq!(named(ShapeKind::Edge, format!("{a}/cap/end|{b}/side/x")), [a, b]);
    assert_eq!(named(ShapeKind::Face, format!("{c}/fillet/({a}/1|{b}/2)")), [c]);
    assert_eq!(named(ShapeKind::Edge, format!("{a}/1|{c}/fillet/({a}/1|{b}/2)")), [a, c]);
    for bad in ["", "face", "x/cap", "3/cap|"] {
        assert_eq!(named(ShapeKind::Face, bad.into()), [], "{bad}");
    }
    let edge = ShapeRef { kind: ShapeKind::Edge, name: format!("{a}/cap/end|{b}/side/0"), neighbors: vec![] };
    let fillet = feature(50, "", FeatureKind::Fillet { edges: vec![edge], radius: 1.0 });
    let early = Command::AddFeature { part: PART, feature: fillet, after: Some(a) };
    assert_eq!(invalid_field(early), "feature.kind.edges[0]");
}
