use allsmith_doc_model::*;
use uuid::Uuid;

use crate::common::*;

fn edit(edits: Vec<SketchEdit>) -> Sketch {
    let command = Command::EditSketch { part: PART, sketch: feature_id(SKETCH), edits };
    let project = apply(&full_project(), &command).unwrap();
    let FeatureKind::Sketch { sketch } = &project.parts[0].features[0].kind else { panic!("not a sketch") };
    sketch.clone()
}

#[test]
fn t_doc_06_units_change_display_but_not_storage() {
    let before = full_project();
    for units in [DisplayUnits::Inches, DisplayUnits::Millimeters] {
        let after = apply(&before, &Command::SetUnits { units }).unwrap();
        assert_eq!((after.units, &after.parts), (units, &before.parts));
    }
    assert_eq!(DisplayUnits::Inches.from_millimeters(63.5), 2.5);
    assert_eq!(DisplayUnits::Millimeters.from_millimeters(2.0), 2.0);
}

#[test]
fn unnamed_features_get_the_next_free_number() {
    let mut project = Project::new("Test");
    project = apply(&project, &Command::AddPart { id: PART, name: "Part".into() }).unwrap();
    for (id, name) in [(1, ""), (2, "Sketch 3"), (3, ""), (4, " ")] {
        let feature = feature(id, name, FeatureKind::Sketch { sketch: sketch() });
        project = apply(&project, &Command::AddFeature { part: PART, feature, after: None }).unwrap();
    }
    let names: Vec<&str> = project.parts[0].features.iter().map(|feature| feature.name.as_str()).collect();
    assert_eq!(names, ["Sketch 1", "Sketch 3", "Sketch 2", "Sketch 4"]);
}

#[test]
fn instances_of_a_part_with_the_longest_name_get_names_that_load_again() {
    let mut project = full_project();
    let name = "Ü".repeat(200);
    project = apply(&project, &Command::RenamePart { part: PART, name }).unwrap();
    for _ in 0..11 {
        let instance = Instance {
            id: InstanceId::new(),
            member: Member::Part(PART),
            name: String::new(),
            placement: Transform::IDENTITY,
            grounded: false,
        };
        project = apply(&project, &Command::AddInstance { assembly: ASSEMBLY, instance }).unwrap();
    }
    let names: Vec<&str> = project.assemblies[0].instances[6..].iter().map(|instance| &*instance.name).collect();
    assert_eq!((names[0], names[10]), (&*format!("{} 1", "Ü".repeat(198)), &*format!("{} 11", "Ü".repeat(197))));
    assert_eq!(files::from_files(&files::to_files(&project)).unwrap(), project);
}

#[test]
fn a_name_is_made_from_text_that_was_not_typed_as_one() {
    assert_eq!(name_from(" Gear\tbox\n ").as_deref(), Some("Gearbox"));
    assert_eq!(name_from(&"図".repeat(300)), Some("図".repeat(200)));
    for nothing in ["", "  ", "\u{7}"] {
        assert_eq!(name_from(nothing), None);
    }
}

#[test]
fn features_can_be_inserted() {
    let command =
        Command::AddFeature { part: PART, feature: feature(50, "New", extrude(1.0)), after: Some(feature_id(2)) };
    let project = apply(&full_project(), &command).unwrap();
    assert_eq!(project.parts[0].features[2].id, feature_id(50));
    assert_eq!(project.parts[0].features.len(), 1 + every_feature().len());
}

#[test]
fn a_feature_keeps_its_type_when_edited() {
    let edit = |feature: u128, kind| {
        let feature = feature_id(feature);
        validate(&full_project(), &Command::EditFeature { part: PART, feature, kind, formulas: None })
    };
    edit(EXTRUDE, extrude(3.0)).unwrap();
    let chamfer = FeatureKind::Chamfer { edges: vec![edge(EXTRUDE)], distance: 1.0, second: None };
    assert!(matches!(edit(FILLET, chamfer), Err(DocError::InvalidArgs { field, .. }) if field == "kind.type"));
}

#[test]
fn t_rebuild_07_imported_geometry_cannot_be_edited() {
    let project = full_project();
    let feature = feature_id(IMPORTED);
    let edit = |kind| validate(&project, &Command::EditFeature { part: PART, feature, kind, formulas: None });
    let other = FeatureKind::Imported { file: "other.step".into(), source_name: "x".into() };
    assert!(matches!(edit(other), Err(DocError::InvalidArgs { .. })));
    let same = project.parts[0].features.iter().find(|step| step.id == feature).unwrap().kind.clone();
    assert!(matches!(same, FeatureKind::Imported { .. }));
    edit(same).expect("sending it again is how a crash while importing is tried once more");
}

#[test]
fn removing_a_point_removes_its_curves_and_their_constraints() {
    let sketch = edit(vec![SketchEdit::RemoveEntity { entity: entity_id(13) }]);
    let left: Vec<EntityId> = sketch.entities.iter().map(|entity| entity.id).collect();
    assert_eq!(left, [11, 12, 14, 21, 24].map(entity_id));
    let used: Vec<EntityId> = sketch.constraints.iter().flat_map(|constraint| constraint.rule.entities()).collect();
    assert!(used.iter().all(|id| left.contains(id)));
    assert_eq!(sketch.constraints.len(), 7);
}

#[test]
fn sketch_edits_see_the_ones_before_them() {
    let new_point = SketchEntity { id: entity_id(90), ..SketchEntity::new(SketchGeometry::Point { at: [1.0, 1.0] }) };
    let new_line = SketchEntity {
        id: entity_id(91),
        construction: true,
        ..SketchEntity::new(SketchGeometry::Line { start: entity_id(11), end: entity_id(90) })
    };
    let sketch = edit(vec![
        SketchEdit::AddEntity { entity: new_point },
        SketchEdit::AddEntity { entity: new_line.clone() },
        SketchEdit::MovePoint { point: entity_id(90), to: [2.0, 3.0] },
        SketchEdit::SetCircleRadius { circle: entity_id(24), radius: 7.0 },
        SketchEdit::SetConstraintValue { constraint: ConstraintId(Uuid::from_u128(0x108)), value: 33.0 },
        SketchEdit::RemoveConstraint { constraint: ConstraintId(Uuid::from_u128(0x100)) },
    ]);
    assert_eq!(sketch.entities[8].geometry, SketchGeometry::Point { at: [2.0, 3.0] });
    assert_eq!(sketch.entities[9], new_line);
    assert!(matches!(sketch.entities[7].geometry, SketchGeometry::Circle { radius: 7.0, .. }));
    assert!(matches!(sketch.constraints[7].rule, ConstraintRule::Distance { value: 33.0, .. }));
    assert_eq!(sketch.constraints.len(), 15);
}

#[test]
fn t_doc_49_a_curve_gets_another_shape_and_keeps_all_else() {
    let e = entity_id;
    let shapes = [
        (LINE_A, SketchGeometry::Line { start: e(11), end: e(13) }),
        (23, SketchGeometry::Arc { center: e(14), start: e(13), end: e(12) }),
        (24, SketchGeometry::Circle { center: e(11), radius: 3.5 }),
    ];
    for (id, geometry) in shapes {
        let mut expected = sketch();
        expected.entities.iter_mut().find(|entity| entity.id == e(id)).unwrap().geometry = geometry.clone();
        assert_eq!(edit(vec![SketchEdit::Reshape { entity: e(id), geometry }]), expected);
    }
}

#[test]
fn deleting_an_instance_removes_its_joints() {
    let project = apply(
        &full_project(),
        &Command::DeleteInstance { assembly: ASSEMBLY, instance: InstanceId(Uuid::from_u128(0x2103)) },
    )
    .unwrap();
    assert_eq!((project.assemblies[0].instances.len(), project.assemblies[0].joints.len()), (5, 4));
}

#[test]
fn deleting_a_view_removes_what_hangs_on_it() {
    let command = Command::DeleteView { drawing: DRAWING, view: ViewId(Uuid::from_u128(0x3101)) };
    let drawing = apply(&full_project(), &command).unwrap().drawings.remove(0);
    assert_eq!(drawing.views.iter().map(|view| view.id.0.as_u128()).collect::<Vec<_>>(), [0x3102]);
    assert_eq!(drawing.dimensions.iter().map(|item| item.id.0.as_u128()).collect::<Vec<_>>(), [0x3203]);
}

#[test]
fn t_doc_07_views_projected_from_a_moved_view_keep_their_distance_to_it() {
    let id = |number: u128| ViewId(Uuid::from_u128(number));
    let view =
        |number, position, kind: &ViewKind| DrawingView { id: id(number), ..DrawingView::new(kind.clone(), position) };
    let projected = |parent, side| ViewKind::Projected { parent: id(parent), side };
    let base = ViewKind::Base { model: ModelRef::Part(PART), direction: ViewDirection::Front, exploded: 0.0 };
    let (beside, below) = (projected(1, ViewSide::Right), projected(2, ViewSide::Below));
    let section = ViewKind::Section { parent: id(1), origin: [0.0; 3], normal: [0.0, 1.0, 0.0] };
    let mut project = full_project();
    project.drawings[0].dimensions.clear();
    project.drawings[0].views = vec![
        view(3, [-7.0, 40.0], &below),
        view(1, [100.0, 100.0], &base),
        view(2, [200.0, 100.0], &beside),
        view(4, [300.0, 200.0], &section),
        view(5, [300.0, 260.0], &projected(4, ViewSide::Above)),
    ];
    let edit = |view| Command::EditView { drawing: DRAWING, view };
    let positions = |view| -> Vec<Point2> {
        let changed = apply(&project, &edit(view)).unwrap();
        changed.drawings[0].views.iter().map(|view| view.position).collect()
    };
    let [below_at, base_at, beside_at, section_at, above_at] =
        [0, 1, 2, 3, 4].map(|n| project.drawings[0].views[n].position);

    let moved = positions(view(1, [110.0, 120.0], &base));
    assert_eq!(moved, [[3.0, 60.0], [110.0, 120.0], [210.0, 120.0], section_at, above_at], "the whole chain");
    let moved = positions(view(2, [230.0, 999.0], &beside));
    assert_eq!(
        moved,
        [[23.0, 40.0], base_at, [230.0, 999.0], section_at, above_at],
        "only along the line to its parent"
    );
    let moved = positions(view(2, [100.0, 190.0], &projected(1, ViewSide::Above)));
    assert_eq!(moved, [[-107.0, 130.0], base_at, [100.0, 190.0], section_at, above_at], "to another side");
    let moved = positions(view(4, [310.0, 190.0], &section));
    assert_eq!(moved, [below_at, base_at, beside_at, [310.0, 190.0], [310.0, 250.0]], "a section and what hangs on it");
    let renamed = positions(DrawingView { name: "Front".into(), ..view(1, base_at, &base) });
    assert_eq!(renamed, [below_at, base_at, beside_at, section_at, above_at], "a new name moves nothing");

    let too_far = edit(view(1, [-999_999.0, 100.0], &base));
    assert!(
        matches!(validate(&project, &too_far), Err(DocError::InvalidArgs { field, .. }) if field == "view.position")
    );
}

#[test]
fn rotations_are_stored_normalized() {
    let placement = Transform { translation: [0.0; 3], rotation: [0.0, 0.0, 0.6003, 0.8004] };
    let instance = InstanceId(Uuid::from_u128(0x2101));
    let place = |placement| Command::PlaceInstance { assembly: ASSEMBLY, instance, placement, grounded: true };
    let project = apply(&full_project(), &place(placement)).unwrap();
    let rotation = project.assemblies[0].instances[0].placement.rotation;
    assert!((rotation[3] - 0.8).abs() < 1e-15, "{rotation:?}");
    let zero = Transform { translation: [0.0; 3], rotation: [0.0; 4] };
    assert!(validate(&full_project(), &place(zero)).is_err());
}

#[test]
fn t_doc_27_parts_are_left_out_of_an_export_of_several_and_put_back() {
    let [lid, foot] = [9, 10].map(|number| PartId(Uuid::from_u128(number)));
    let added = [(lid, "Lid"), (foot, "Foot")].map(|(id, name)| Command::AddPart { id, name: name.into() });
    let before = added.iter().fold(full_project(), |project, command| apply(&project, command).unwrap());
    let choose = |parts: &[PartId], chosen| {
        let items = parts.iter().copied().map(ExportItem::Part).collect();
        apply(&before, &Command::ChooseForExport { items, chosen })
    };
    let is_said = |project: &Project, part: PartId| {
        files::to_files(project)[&format!("parts/{part}.json")].contains("left_out_of_export")
    };
    assert!([PART, lid, foot].iter().all(|part| !is_said(&before, *part)), "files from before B86 stay as they are");

    let left_out = choose(&[PART, lid, lid], false).unwrap();
    assert_eq!([PART, lid, foot].map(|part| is_said(&left_out, part)), [true, true, false]);
    assert_eq!([PART, lid, foot].map(|part| left_out.part(part).unwrap().left_out_of_export), [true, true, false]);
    assert_eq!(files::from_files(&files::to_files(&left_out)).unwrap(), left_out);
    let items = vec![ExportItem::Part(PART), ExportItem::Part(lid)];
    let back = apply(&left_out, &Command::ChooseForExport { items, chosen: true }).unwrap();
    assert_eq!(back, before, "nothing else has changed");
    assert_eq!(choose(&[lid], true).unwrap(), before, "it was not left out");

    assert!(matches!(choose(&[], false), Err(DocError::InvalidArgs { field, .. }) if field == "items"));
    let nobody = PartId(Uuid::from_u128(11));
    assert!(matches!(choose(&[lid, nobody], false), Err(DocError::NotFound { what: "part", .. })));
}
