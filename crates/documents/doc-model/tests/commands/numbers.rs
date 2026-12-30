//! Named numbers, and the steps and sketches that follow them.

use allsmith_doc_model::{
    files::{from_files, from_mixed_files, to_files},
    limits::MAX_NUMBERS,
    *,
};

use crate::{common::*, files::saved};

fn set(name: &str, formula: &str) -> NumberEdit {
    NumberEdit::Set { name: name.into(), formula: formula.into(), note: None }
}

fn edited(project: &Project, edits: Vec<NumberEdit>) -> Result<Project, DocError> {
    apply(project, &Command::EditNumbers { edits })
}

fn numbered(numbers: &[(&str, &str)]) -> Result<Project, DocError> {
    edited(&Project::new("Box"), numbers.iter().map(|(name, formula)| set(name, formula)).collect())
}

fn results(project: &Project) -> Vec<(&str, f64)> {
    project.numbers.iter().map(|number| (&*number.name, number.value)).collect()
}

fn formulas(all: &[(&str, &str)]) -> Formulas {
    all.iter().map(|(place, formula)| ((*place).to_owned(), (*formula).to_owned())).collect()
}

#[track_caller]
fn assert_refused(result: Result<Project, DocError>, expected_field: &str, expected_reason: &str) {
    match result {
        Err(DocError::InvalidArgs { field, reason }) => {
            assert_eq!(field, expected_field, "{reason}");
            assert!(reason.contains(expected_reason), "{reason:?} does not contain {expected_reason:?}");
        }
        other => panic!("{other:?}"),
    }
}

const WIDTH: ConstraintId = ConstraintId(uuid::Uuid::from_u128(0x500));

/// A plate whose width, height, hole and row of holes follow `wall`, `size` and `holes`.
fn plate() -> Project {
    let numbers = numbered(&[("wall", "2"), ("size", "10 * wall"), ("holes", "3")]).unwrap();
    let rule = ConstraintRule::HorizontalDistance { a: entity_id(11), b: entity_id(12), value: 1.0 };
    let width = SketchConstraint { id: WIDTH, rule, formula: Some("2 * size".into()) };
    let outline = Sketch { constraints: vec![width], ..sketch() };
    let spots = Sketch { constraints: Vec::new(), ..sketch() };
    let hole = FeatureKind::Hole {
        sketch: feature_id(3),
        diameter: 6.0,
        depth: HoleDepth::Blind { depth: 1.0 },
        style: HoleStyle::Simple,
        thread: None,
        target: None,
    };
    let row = FeatureKind::LinearPattern {
        source: vec![feature_id(4)],
        axis: AxisRef::X,
        spacing: 8.0,
        count: 1,
        second: None,
    };
    let steps = [
        (feature(1, "Outline", FeatureKind::Sketch { sketch: outline }), formulas(&[])),
        (feature(2, "Plate", extrude(1.0)), formulas(&[("distance", "size / 2")])),
        (feature(3, "Spots", FeatureKind::Sketch { sketch: spots }), formulas(&[("sketch.plane.offset", "size / 2")])),
        (feature(4, "Hole", hole), formulas(&[("depth.depth", "size / 2 - wall")])),
        (feature(5, "Row", row), formulas(&[("count", "holes")])),
    ];
    let add_part = Command::AddPart { id: PART, name: "Box".into() };
    steps.into_iter().fold(apply(&numbers, &add_part).unwrap(), |project, (step, formulas)| {
        let feature = Feature { formulas, ..step };
        apply(&project, &Command::AddFeature { part: PART, feature, after: None }).unwrap()
    })
}

fn step(project: &Project, id: u128) -> &Feature {
    project.parts[0].features.iter().find(|step| step.id == feature_id(id)).unwrap()
}

fn width(project: &Project) -> &SketchConstraint {
    let FeatureKind::Sketch { sketch } = &step(project, 1).kind else { panic!("it is a sketch") };
    &sketch.constraints[0]
}

/// The width of the outline, the height of the plate, the plane of the hole, its depth, and how many there are.
fn plate_numbers(project: &Project) -> [f64; 5] {
    let ConstraintRule::HorizontalDistance { value: width, .. } = width(project).rule else {
        panic!("it is the width")
    };
    let FeatureKind::Extrude { distance, .. } = step(project, 2).kind else { panic!("it is the plate") };
    let FeatureKind::Sketch { sketch: Sketch { plane: PlaneRef::Xy { offset }, .. } } = step(project, 3).kind else {
        panic!("it is the plane of the hole")
    };
    let FeatureKind::Hole { depth: HoleDepth::Blind { depth }, .. } = step(project, 4).kind else {
        panic!("it is the hole")
    };
    let FeatureKind::LinearPattern { count, .. } = step(project, 5).kind else { panic!("it is the row") };
    [width, distance, offset, depth, f64::from(count)]
}

/// The steps that are built in another way after a change.
fn changed_steps(before: &Project, after: &Project) -> Vec<String> {
    let steps = before.parts[0].features.iter().zip(&after.parts[0].features);
    steps.filter(|(old, new)| !old.builds_like(new)).map(|(_, step)| step.name.clone()).collect()
}

#[test]
fn t_doc_41_numbers_are_worked_out_after_those_that_they_use() {
    let numbers = [("outer", "inner + 2 * wall"), ("inner", "10 * wall"), ("wall", "2"), ("gap", "0.3")];
    let project = numbered(&numbers).unwrap();
    assert_eq!(results(&project), [("outer", 24.0), ("inner", 20.0), ("wall", 2.0), ("gap", 0.3)]);
    let thicker = edited(&project, vec![set("wall", " 3 mm ")]).unwrap();
    assert_eq!(results(&thicker), [("outer", 36.0), ("inner", 30.0), ("wall", 3.0), ("gap", 0.3)]);
    assert_eq!(thicker.numbers[2].formula, "3 mm");

    let plate = plate();
    let one_more = edited(&plate, vec![set("holes", "4")]).unwrap();
    assert_eq!(changed_steps(&plate, &one_more), ["Row"]);
    let same_result = edited(&plate, vec![set("holes", "1 + 2")]).unwrap();
    assert!(changed_steps(&plate, &same_result).is_empty());
}

#[test]
fn t_doc_41_circles_and_unknown_names_are_refused() {
    let cases = [
        (&[("a", "b"), ("b", "2 * c"), ("c", "a + 1")][..], "numbers.a", "in a circle: a, b, c"),
        (&[("a", "1"), ("b", "b + a")], "numbers.b", "it needs itself"),
        (&[("a", "1"), ("b", "a + wide")], "numbers.b", "no number called `wide` (character 5)"),
        (&[("a", "1 / b"), ("b", "0")], "numbers.a", "divides by zero"),
        (&[("a", "2 +")], "numbers.a", "ends too early"),
        (&[("a", "1"), ("A", "2")], "edits[1].name", "already a number called a"),
        (&[("mm", "1")], "edits[0].name", "is a unit"),
    ];
    for (numbers, field, reason) in cases {
        assert_refused(numbered(numbers), field, reason);
    }
    assert_refused(numbered(&[]), "edits", "must not be empty");
}

#[test]
fn t_doc_41_a_project_has_at_most_1000_numbers() {
    let chain = |count: usize| {
        let formula = |at| if at + 1 == count { "1".to_owned() } else { format!("n{} + 1", at + 1) };
        edited(&Project::new("Box"), (0..count).map(|at| set(&format!("n{at}"), &formula(at))).collect())
    };
    assert_eq!(chain(MAX_NUMBERS).unwrap().numbers[0].value, 1000.0);
    let refused = chain(MAX_NUMBERS + 1);
    assert!(matches!(refused, Err(DocError::LimitReached { limit: MAX_NUMBERS, .. })), "{refused:?}");
}

#[test]
fn t_doc_42_steps_and_sketches_follow_the_numbers() {
    let plate = plate();
    assert_eq!(plate_numbers(&plate), [40.0, 10.0, 10.0, 8.0, 3.0]);
    let thicker = edited(&plate, vec![set("wall", "3"), set("holes", "10 / 5")]).unwrap();
    assert_eq!(plate_numbers(&thicker), [60.0, 15.0, 15.0, 12.0, 2.0]);
    assert_eq!(changed_steps(&plate, &thicker), ["Outline", "Plate", "Spots", "Hole", "Row"]);
}

#[test]
fn t_doc_42_a_result_that_a_step_cannot_have_is_refused_with_its_place() {
    let plate = plate();
    let cases = [
        (set("holes", "2.5"), "count of Row in Box", "has to be a whole number, and the formula gives 2.5"),
        (set("holes", "-1"), "count of Row in Box", "has to be a whole number"),
        (set("holes", "0"), "count of Row in Box", "1000"),
        (set("size", "4"), "depth.depth of Hole in Box", "above 0"),
        (set("wall", "2e6"), "sketch.constraints[0].rule.value of Outline in Box", "1000000"),
    ];
    for (edit, field, reason) in cases {
        assert_refused(edited(&plate, vec![edit]), field, reason);
    }

    let add = |kind, all: &[(&str, &str)]| {
        let feature = Feature { formulas: formulas(all), ..Feature::new(kind) };
        apply(&plate, &Command::AddFeature { part: PART, feature, after: None })
    };
    let row = || step(&plate, 5).kind.clone();
    let solid = || step(&plate, 2).kind.clone();
    assert_refused(add(solid(), &[("height", "2")]), "feature.kind.height", "only distance");
    assert_refused(add(row(), &[("source", "2")]), "feature.kind.source", "only spacing, count");
    assert_refused(add(row(), &[("spacing", "wide")]), "feature.kind.spacing", "no number called `wide`");
    let sweep = FeatureKind::Sweep { profile: feature_id(1), path: feature_id(3), operation: BodyOperation::NewBody };
    assert_refused(add(sweep, &[("distance", "2")]), "feature.kind.distance", "no number that can follow");

    let follow = |constraint, formula: &str| {
        let edits = vec![SketchEdit::SetConstraintFormula { constraint, formula: formula.into() }];
        apply(&plate, &Command::EditSketch { part: PART, sketch: feature_id(1), edits })
    };
    assert_refused(follow(WIDTH, "2 * 3 ft"), "edits[0].formula", "`ft` is no unit");
    assert_refused(follow(WIDTH, "2e6"), "edits[0].formula", "1000000");
    let constraint = SketchConstraint {
        formula: Some("wall".into()),
        ..SketchConstraint::new(ConstraintRule::Fixed { point: entity_id(11), at: [0.0, 0.0] })
    };
    let edits = vec![SketchEdit::AddConstraint { constraint }];
    let refused = apply(&plate, &Command::EditSketch { part: PART, sketch: feature_id(1), edits });
    assert_refused(refused, "edits[0].constraint.formula", "only a distance, radius, diameter or angle");
}

/// The new sizes start with numbers that the formulas replace.
#[test]
fn t_doc_46_planes_ends_and_second_sizes_follow_numbers() {
    let plate = plate();
    let extrusion = |until, other_side| FeatureKind::Extrude {
        sketch: feature_id(1),
        distance: 1.0,
        direction: ExtrudeDirection::Normal,
        until,
        other_side,
        operation: BodyOperation::NewBody,
    };
    let up_to = extrusion(Some(ExtrudeEnd::Face { face: face(2), offset: 1.0 }), None);
    let turned = |from| PlaneRef::Turned { from, around: AxisRef::X, angle: 1.0, offset: 1.0 };
    let tilted = turned(BasePlane::Face { face: face(2) });
    let second = Some(SecondSize { distance: 1.0, on: face(2) });
    let cases = [
        (up_to.clone(), formulas(&[("until.offset", "-wall")])),
        (extrusion(None, Some(1.0)), formulas(&[("distance", "size"), ("other_side", "wall / 4")])),
        (
            FeatureKind::Chamfer { edges: vec![edge(2)], distance: 1.0, second },
            formulas(&[("distance", "wall"), ("second.distance", "3 * wall")]),
        ),
        (
            FeatureKind::Mirror { source: vec![feature_id(2)], plane: tilted.clone() },
            formulas(&[("plane.angle", "size + 10"), ("plane.offset", "wall")]),
        ),
        (
            FeatureKind::Sketch { sketch: Sketch { plane: tilted, constraints: Vec::new(), ..sketch() } },
            formulas(&[("sketch.plane.angle", "-size"), ("sketch.plane.offset", "wall")]),
        ),
    ];
    let expected = [vec![-2.0], vec![20.0, 0.5], vec![2.0, 6.0], vec![30.0, 2.0], vec![-20.0, 2.0]];
    let numbers = |kind: &FeatureKind| match kind {
        FeatureKind::Extrude { until: Some(ExtrudeEnd::Face { offset, .. }), .. } => vec![*offset],
        FeatureKind::Extrude { distance, other_side, .. } => vec![*distance, other_side.unwrap()],
        FeatureKind::Chamfer { distance, second, .. } => vec![*distance, second.as_ref().unwrap().distance],
        FeatureKind::Mirror { plane: PlaneRef::Turned { angle, offset, .. }, .. }
        | FeatureKind::Sketch { sketch: Sketch { plane: PlaneRef::Turned { angle, offset, .. }, .. } } => {
            vec![*angle, *offset]
        }
        other => panic!("{other:?}"),
    };
    for ((kind, formulas), expected) in cases.into_iter().zip(expected) {
        let feature = Feature { formulas, ..Feature::new(kind) };
        let added = apply(&plate, &Command::AddFeature { part: PART, feature, after: None }).unwrap();
        assert_eq!(numbers(&added.parts[0].features[5].kind), expected);
    }

    let feature = Feature { formulas: formulas(&[("distance", "size")]), ..Feature::new(up_to) };
    let refused = apply(&plate, &Command::AddFeature { part: PART, feature, after: None });
    assert_refused(refused, "feature.kind.distance", "only until.offset");
}

#[test]
fn t_doc_43_a_formula_stays_until_its_number_is_changed() {
    let plate = plate();
    let edit = |id, kind, formulas| {
        let project = apply(&plate, &Command::EditFeature { part: PART, feature: feature_id(id), kind, formulas });
        step(&project.unwrap(), id).clone()
    };
    let row = |spacing, count| FeatureKind::LinearPattern {
        source: vec![feature_id(4)],
        axis: AxisRef::X,
        spacing,
        count,
        second: None,
    };
    let kept = edit(5, row(9.0, 3), None);
    assert_eq!((kept.formulas, kept.kind), (formulas(&[("count", "holes")]), row(9.0, 3)));
    let ended = edit(5, row(8.0, 7), None);
    assert_eq!((ended.formulas, ended.kind), (formulas(&[]), row(8.0, 7)));
    let replaced = edit(5, row(8.0, 3), Some(formulas(&[("spacing", "4 * wall + 1")])));
    assert_eq!((replaced.formulas, replaced.kind), (formulas(&[("spacing", "4 * wall + 1")]), row(9.0, 3)));
    let mut through = step(&plate, 4).kind.clone();
    if let FeatureKind::Hole { depth, .. } = &mut through {
        *depth = HoleDepth::Through;
    }
    assert!(edit(4, through, None).formulas.is_empty());

    let sketch = |edit| {
        let edits = vec![edit];
        apply(&plate, &Command::EditSketch { part: PART, sketch: feature_id(1), edits }).unwrap()
    };
    let (constraint, value) = (WIDTH, 55.0);
    let ended = sketch(SketchEdit::SetConstraintValue { constraint, value });
    assert_eq!((plate_numbers(&ended)[0], &width(&ended).formula), (55.0, &None));
    let replaced = sketch(SketchEdit::SetConstraintFormula { constraint, formula: " size + 1 ".into() });
    assert_eq!((plate_numbers(&replaced)[0], width(&replaced).formula.as_deref()), (21.0, Some("size + 1")));

    let spots = |plane, formulas| {
        let edits = vec![SketchEdit::SetPlane { plane, formulas }];
        let project = apply(&plate, &Command::EditSketch { part: PART, sketch: feature_id(3), edits }).unwrap();
        step(&project, 3).formulas.clone()
    };
    assert_eq!(spots(PlaneRef::Xz { offset: 10.0 }, None), formulas(&[("sketch.plane.offset", "size / 2")]));
    assert!(spots(PlaneRef::Xy { offset: 4.0 }, None).is_empty());
    let other = formulas(&[("sketch.plane.offset", "wall")]);
    assert_eq!(spots(PlaneRef::Xy { offset: 4.0 }, Some(other.clone())), other);
}

#[test]
fn t_doc_44_projects_without_numbers_keep_their_files_and_one_with_them_changes_only_what_uses_them() {
    let before = saved("version-3");
    let project = from_files(&before).unwrap();
    assert!(project.numbers.is_empty());
    assert_eq!(to_files(&project), before);
    let mut everything = full_project();
    everything.numbers = numbered(&[("wall", "2 * 5.25")]).unwrap().numbers;
    let files = to_files(&everything);
    let without = to_files(&full_project());
    let differ = |other: &std::collections::BTreeMap<String, String>| {
        let paths = other.iter().filter(|(path, text)| without[*path] != **text).map(|(path, _)| path.clone());
        paths.collect::<Vec<_>>()
    };
    assert_eq!(differ(&files), ["project.json"]);

    let feature = feature_id(EXTRUDE);
    let (kind, formulas) = (extrude(1.0), Some(formulas(&[("distance", "10 + 1/2")])));
    let followed = apply(&full_project(), &Command::EditFeature { part: PART, feature, kind, formulas }).unwrap();
    assert_eq!(differ(&to_files(&followed)), [format!("parts/{PART}.json")]);
    assert_eq!(from_files(&to_files(&followed)).unwrap(), followed);
}

#[test]
fn t_doc_44_a_formula_wins_over_a_number_that_was_changed_in_the_file() {
    let plate = plate();
    let mut files = to_files(&plate);
    assert_eq!(from_files(&files).unwrap(), plate);
    let index = files.get_mut("project.json").unwrap();
    assert_eq!(index.matches("20.0").count(), 1, "{index}");
    *index = index.replace("20.0", "99.0");
    let part = files.get_mut(&format!("parts/{PART}.json")).unwrap();
    let distance = "\"distance\": 10.0";
    assert_eq!(part.matches(distance).count(), 1, "{part}");
    *part = part.replace(distance, "\"distance\": 77.0");
    assert_eq!(from_files(&files).unwrap(), plate);

    *files.get_mut("project.json").unwrap() = to_files(&plate)["project.json"].replace("10 * wall", "10 * wide");
    let damaged = from_files(&files).unwrap_err();
    assert!(
        matches!(&damaged, DocError::CorruptFile { file, reason } if file == "project.json" && reason.contains("wide"))
    );
}

#[test]
fn a_formula_whose_number_is_gone_ends_when_files_are_mixed() {
    let plate = plate();
    let mut files = to_files(&plate);
    files.insert("project.json".into(), to_files(&Project::new("Box"))["project.json"].clone());
    assert!(matches!(from_files(&files), Err(DocError::CorruptFile { .. })));
    let mixed = from_mixed_files(&files).unwrap();
    assert_eq!(plate_numbers(&mixed), plate_numbers(&plate));
    assert!(mixed.parts[0].features.iter().all(|step| step.formulas.is_empty()));
    assert_eq!(width(&mixed).formula, None);
}

#[test]
fn t_doc_45_a_new_name_reaches_every_formula() {
    let rename = |name: &str, to: &str| vec![NumberEdit::Rename { name: name.into(), to: to.into() }];
    let plate = plate();
    let renamed = edited(&plate, rename("size", "groesse")).unwrap();
    assert_eq!(results(&renamed), [("wall", 2.0), ("groesse", 20.0), ("holes", 3.0)]);
    assert_eq!(plate_numbers(&renamed), plate_numbers(&plate));
    assert_eq!(width(&renamed).formula.as_deref(), Some("2 * groesse"));
    assert_eq!(step(&renamed, 4).formulas["depth.depth"], "groesse / 2 - wall");
    assert_eq!(edited(&plate, rename("wall", "Wall")).unwrap().numbers[1].formula, "10 * Wall");

    assert_refused(edited(&plate, rename("size", "WALL")), "edits[0].to", "already a number called wall");
    assert_refused(edited(&plate, rename("size", "2nd")), "edits[0].to", "must begin with a letter");
    let missing = edited(&plate, rename("height", "h"));
    assert!(matches!(&missing, Err(DocError::NotFound { what: "number", id }) if id == "height"), "{missing:?}");
}

#[test]
fn t_doc_45_a_number_in_use_is_not_deleted() {
    let delete = |name: &str| NumberEdit::Delete { name: name.into() };
    let users = |project: &Project, name| match edited(project, vec![delete(name)]) {
        Err(DocError::InUse { what: "number", by }) => by,
        other => panic!("{other:?}"),
    };
    let plate = plate();
    assert_eq!(users(&plate, "holes"), ["Row in Box"]);
    assert_eq!(users(&plate, "wall"), ["size", "Hole in Box"]);
    let more = ["a", "b", "c"].map(|name| set(name, "size")).to_vec();
    let more = edited(&plate, more).unwrap();
    assert_eq!(users(&more, "size"), ["a", "b", "c", "Outline in Box", "Plate in Box", "2 more"]);

    let freed = edited(&more, vec![set("a", "1"), delete("b"), delete("a")]).unwrap();
    assert_eq!(freed.numbers.iter().map(|number| &*number.name).collect::<Vec<_>>(), ["wall", "size", "holes", "c"]);
}

#[test]
fn a_note_stays_until_it_is_replaced() {
    let set = |note: Option<&str>| {
        vec![NumberEdit::Set { name: "wall".into(), formula: "2".into(), note: note.map(str::to_owned) }]
    };
    let noted = edited(&Project::new("Box"), set(Some(" of the case "))).unwrap();
    assert_eq!(noted.numbers[0].note, "of the case");
    assert_eq!(edited(&noted, set(None)).unwrap(), noted);
    assert_eq!(edited(&noted, set(Some(""))).unwrap().numbers[0].note, "");
}
