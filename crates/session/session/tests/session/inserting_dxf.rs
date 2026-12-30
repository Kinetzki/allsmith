//! What another program has drawn becomes points and curves of a sketch (A768 to A770).

use std::{collections::BTreeSet, path::Path};

use allsmith_doc_model::{
    Command, EntityId, Feature, FeatureId, FeatureKind, PartId, PlaneRef, Point2, Sketch, SketchEntity, SketchGeometry,
};
use allsmith_session::{
    Actor, DxfInsertion, ErrorCode, FeatureStatus, FlatFileKind, FlatFileUnit, InsertDxfRequest, InsertedDxf,
    LeftOutOfFlatFile, SessionError,
};
use serde_json::json;

use crate::common::{Rig, add, add_part, code};

const INCHES: &str = "9 $INSUNITS|70 1";

/// A plate of 60 x 40 with a round corner at the top right, a hole, and a text.
const PLATE: &str = "0 LINE|8 0|10 0|20 0|11 60|21 0|0 LINE|8 0|10 60|20 0|11 60|21 30|0 ARC|8 0|10 50|20 30|40 10|50 0|\
    51 90|0 LINE|8 0|10 50|20 40|11 0|21 40|0 LINE|8 0|10 0|20 40|11 0|21 0|0 CIRCLE|8 0|10 20|20 20|40 4|0 TEXT|8 0|\
    10 0|20 -9|40 5|1 Plate";

/// Code and value of each tag, divided by `|`.
fn dxf(header: &str, entities: &str) -> String {
    let tags = format!("0 SECTION|2 HEADER|{header}|0 ENDSEC|0 SECTION|2 ENTITIES|{entities}|0 ENDSEC|0 EOF");
    let tags = tags.split('|').filter(|tag| !tag.is_empty()).map(|tag| tag.split_once(' ').unwrap());
    tags.map(|(code, value)| format!("{code}\n{value}\n")).collect()
}

/// Lines that do not touch each other.
fn lines(count: usize) -> String {
    let line = |index: usize| format!("0 LINE|8 0|10 {index}|20 0|11 {index}|21 5");
    dxf("", &(0..count).map(line).collect::<Vec<_>>().join("|"))
}

struct Bench {
    rig: Rig,
    part: PartId,
    sketch: FeatureId,
}

impl Bench {
    /// A part with a sketch that has nothing in it, beside some files.
    fn with(files: &[(&str, String)]) -> Self {
        let rig = Rig::app();
        for (path, contents) in files {
            rig.repository.add_external(*path, contents.as_str());
        }
        let new_part = add_part("Plate");
        let Command::AddPart { id: part, .. } = new_part else { unreachable!() };
        let empty = Sketch { plane: PlaneRef::Xy { offset: 0.0 }, entities: vec![], constraints: vec![] };
        let step = Feature::new(FeatureKind::Sketch { sketch: empty });
        let sketch = step.id;
        rig.user(vec![new_part, add(part, step)]).unwrap();
        Self { rig, part, sketch }
    }

    fn insert_as(&self, actor: Actor, base: Option<u64>, insertion: DxfInsertion) -> Result<InsertedDxf, SessionError> {
        let (part, sketch) = (self.part, self.sketch);
        self.rig.session.insert_dxf(InsertDxfRequest { actor, base_revision: base, part, sketch, insertion })
    }

    fn insert(&self, insertion: DxfInsertion) -> Result<InsertedDxf, SessionError> {
        self.insert_as(Actor::User, None, insertion)
    }

    fn drawn(&self) -> Vec<SketchEntity> {
        let snapshot = self.rig.session.snapshot();
        let step = &snapshot.project.part(self.part).unwrap().features[0];
        let FeatureKind::Sketch { sketch } = &step.kind else { panic!("it is a sketch") };
        sketch.entities.clone()
    }
}

/// As the file has it, unless a test says otherwise.
fn file(path: &str) -> DxfInsertion {
    DxfInsertion { path: path.into(), unit: None, center: None, construction: false }
}

/// How many points, lines, arcs and circles there are.
fn kinds(entities: &[SketchEntity]) -> [usize; 4] {
    let mut counts = [0; 4];
    for entity in entities {
        counts[match entity.geometry {
            SketchGeometry::Point { .. } => 0,
            SketchGeometry::Line { .. } => 1,
            SketchGeometry::Arc { .. } => 2,
            SketchGeometry::Circle { .. } => 3,
        }] += 1;
    }
    counts
}

fn at(entities: &[SketchEntity], id: EntityId) -> Point2 {
    let point = entities.iter().find(|entity| entity.id == id).unwrap();
    let SketchGeometry::Point { at } = point.geometry else { panic!("{point:?} is no point") };
    at
}

#[test]
fn t_session_121_a_dxf_file_becomes_curves_that_share_their_corners_in_one_undo_step() {
    let bench = Bench::with(&[("vendor/plate.dxf", dxf("", PLATE))]);
    let revision = bench.rig.revision();
    let InsertedDxf { outcome, drawing } = bench.insert(file("vendor/plate.dxf")).unwrap();
    assert_eq!((outcome.revision, outcome.failures.len()), (revision + 1, 0));
    assert_eq!(kinds(&drawing.entities), [5 + 2, 4, 1, 1], "five corners, and the centres of the arc and the hole");
    assert_eq!(drawing.entities, bench.drawn(), "as they stand in the sketch");
    assert_eq!(drawing.corners, [[0.0, 0.0], [60.0, 40.0]]);
    assert_eq!((drawing.unit, drawing.names_unit, drawing.joined), (FlatFileUnit::Millimetre, false, 0));
    assert_eq!(drawing.left_out, [LeftOutOfFlatFile { kind: FlatFileKind::Text, count: 1 }]);

    let status = &bench.rig.session.snapshot().parts[&bench.part].features[&bench.sketch];
    assert!(matches!(status, FeatureStatus::Ok { .. }), "{status:?}");
    let snapshot = bench.rig.session.snapshot();
    assert_eq!(snapshot.undo.as_ref().unwrap().label, "Insert DXF file");
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.drawn(), []);
}

#[test]
fn t_session_121_the_unit_is_that_of_the_file_until_another_one_is_chosen() {
    let bench = Bench::with(&[("inches.dxf", dxf(INCHES, PLATE))]);
    let read = |unit| {
        let drawing = bench.rig.session.read_dxf(Path::new("inches.dxf"), unit).unwrap();
        (drawing.unit, drawing.names_unit, drawing.corners[1])
    };
    assert_eq!(read(None), (FlatFileUnit::Inch, true, [1524.0, 1016.0]));
    assert_eq!(read(Some(FlatFileUnit::Centimetre)), (FlatFileUnit::Centimetre, true, [600.0, 400.0]));
    let chosen = DxfInsertion { unit: Some(FlatFileUnit::Centimetre), ..file("inches.dxf") };
    assert_eq!(bench.insert(chosen).unwrap().drawing.corners[1], [600.0, 400.0]);
}

#[test]
fn t_session_121_its_middle_goes_where_it_is_wanted() {
    let bench = Bench::with(&[("plate.dxf", dxf("", PLATE))]);
    let wanted = DxfInsertion { center: Some([100.0, -5.0]), construction: true, ..file("plate.dxf") };
    let drawing = bench.insert(wanted).unwrap().drawing;
    assert_eq!(drawing.corners, [[70.0, -25.0], [130.0, 15.0]]);
    let drawn = bench.drawn();
    let SketchGeometry::Circle { center, radius } = drawn.last().unwrap().geometry else { panic!("the hole is last") };
    assert_eq!((at(&drawn, center), radius), ([90.0, -5.0], 4.0));
    let (points, curves): (Vec<_>, Vec<_>) =
        drawn.iter().partition(|entity| matches!(entity.geometry, SketchGeometry::Point { .. }));
    assert!(curves.iter().all(|curve| curve.construction) && !points.iter().any(|point| point.construction));
}

/// Files round their numbers. A solver that made up for it would pull at whatever the arcs hang on.
#[test]
fn t_session_121_nothing_moves_when_the_sketch_is_solved() {
    let bent = "0 LWPOLYLINE|8 0|90 4|70 1|10 0.1234567|20 0.7654321|42 0.3334|10 33.3333333|20 7.7777777|42 -0.1111|\
        10 41.4142135|20 27.1828182|42 0.7071|10 3.1415926|20 21.7172737|42 0.0123";
    let bench = Bench::with(&[("bent.dxf", dxf("", bent))]);
    let wanted = DxfInsertion { center: Some([12.3, -45.6]), ..file("bent.dxf") };
    let drawing = bench.insert(wanted).unwrap().drawing;
    assert_eq!(kinds(&drawing.entities), [8, 0, 4, 0]);
    assert_eq!(bench.drawn(), drawing.entities);
    for entity in &drawing.entities {
        let SketchGeometry::Arc { center, start, end } = entity.geometry else { continue };
        let [center, start, end] = [center, start, end].map(|id| at(&drawing.entities, id));
        let radius = |end: Point2| (end[0] - center[0]).hypot(end[1] - center[1]);
        assert!((radius(start) - radius(end)).abs() < 1e-9, "{} and {}", radius(start), radius(end));
    }
    let snapshot = bench.rig.session.snapshot();
    let solved = &snapshot.parts[&bench.part].sketch_points[&bench.sketch];
    assert!(solved.iter().all(|(id, place)| *place == at(&drawing.entities, *id)));
}

#[test]
fn t_session_121_what_cannot_be_read_or_does_not_fit_changes_nothing() {
    let bench = Bench::with(&[
        ("broken.dxf", "0\nSECTION\n2\nENTITIES\n0\nLINE\n10\n".to_owned()),
        ("drawing.dwg", "AC1027 and so on".to_owned()),
        ("words.dxf", dxf("", "0 TEXT|8 0|10 0|20 0|40 5|1 Only words")),
        ("map.dxf", lines(4_001)),
        ("comb.dxf", lines(1_500)),
        ("far.dxf", dxf("", "0 LINE|8 0|10 4500000|20 0|11 4500010|21 5")),
        ("plate.dxf", dxf("", PLATE)),
    ]);
    let before = bench.rig.fingerprint();
    for (path, expected, words) in [
        ("broken.dxf", ErrorCode::ImportFailed, "cannot be read as DXF"),
        ("drawing.dwg", ErrorCode::ImportFailed, "DWG"),
        ("words.dxf", ErrorCode::ImportFailed, "no lines, arcs, circles"),
        ("map.dxf", ErrorCode::ImportFailed, "4001 curves"),
        ("comb.dxf", ErrorCode::ImportFailed, "4500 points and curves; a sketch can have at most 4000"),
        ("missing.dxf", ErrorCode::NotFound, "does not exist"),
    ] {
        let looked_at = bench.rig.session.read_dxf(Path::new(path), None).unwrap_err();
        let refused = bench.insert(file(path)).unwrap_err();
        assert_eq!((refused.code, &refused.message), (expected, &looked_at.message), "{path}");
        assert!(refused.message.contains(words), "{path}: {}", refused.message);
    }
    let words = bench.insert(file("words.dxf")).unwrap_err();
    assert_eq!(words.details, json!({ "left_out": [{ "kind": "text", "count": 1 }] }));

    let far = bench.insert(file("far.dxf")).unwrap_err();
    assert_eq!(far.code, ErrorCode::ImportFailed);
    assert!(far.message.contains("farther than 1000000 mm"), "{}", far.message);
    assert!(bench.rig.session.read_dxf(Path::new("far.dxf"), None).is_ok(), "it can be put closer");

    let nowhere = |part, sketch| {
        let insertion = file("plate.dxf");
        let request = InsertDxfRequest { actor: Actor::User, base_revision: None, part, sketch, insertion };
        code(bench.rig.session.insert_dxf(request))
    };
    assert_eq!(nowhere(PartId::new(), bench.sketch), ErrorCode::NotFound);
    assert_eq!(nowhere(bench.part, FeatureId::new()), ErrorCode::NotFound);
    assert_eq!(bench.rig.fingerprint(), before);

    let closer = DxfInsertion { center: Some([0.0; 2]), ..file("far.dxf") };
    assert_eq!(bench.insert(closer).unwrap().drawing.corners, [[-5.0, -2.5], [5.0, 2.5]]);
}

#[test]
fn t_session_121_a_sketch_takes_only_as_much_as_it_can_hold() {
    let bench = Bench::with(&[("comb.dxf", lines(700))]);
    bench.insert(file("comb.dxf")).unwrap();
    let before = bench.rig.fingerprint();
    let again = bench.insert(file("comb.dxf")).unwrap_err();
    let expected = "the drawing has 2100 points and curves, and the sketch has 2100 already; a sketch can have at most \
                    4000 of them";
    assert_eq!((again.code, again.message.as_str()), (ErrorCode::ImportFailed, expected));
    assert_eq!(bench.rig.fingerprint(), before);
}

#[test]
fn t_session_121_an_agent_stays_in_the_project_and_names_what_it_has_read() {
    let bench = Bench::with(&[("in/plate.dxf", dxf("", PLATE)), ("../plate.dxf", dxf("", PLATE))]);
    let before = bench.rig.fingerprint();
    let base = bench.rig.base();
    let as_agent = |base, path: &str| bench.insert_as(Actor::Agent, base, file(path));
    assert_eq!(code(as_agent(base, "../plate.dxf")), ErrorCode::PathOutsideProject);
    assert_eq!(code(as_agent(None, "in/plate.dxf")), ErrorCode::InvalidArgs);
    assert_eq!(code(as_agent(base.map(|read| read - 1), "in/plate.dxf")), ErrorCode::StaleRevision);
    assert_eq!(bench.rig.fingerprint(), before);
    as_agent(base, "in/plate.dxf").unwrap();
}

#[test]
fn t_session_121_a_script_inserts_several_files_in_one_step() {
    let bench = Bench::with(&[("plate.dxf", dxf("", PLATE)), ("../plate.dxf", dxf("", PLATE))]);
    let (session, base) = (&bench.rig.session, bench.rig.base());
    let mut places = BTreeSet::new();
    let ((), outcome) = session
        .transaction(Actor::Agent, base, "Two plates", |script| {
            for x in [0.0, 100.0] {
                let wanted = DxfInsertion { center: Some([x, 0.0]), ..file("plate.dxf") };
                let inserted = script.insert_dxf(bench.part, bench.sketch, &wanted)?;
                assert_eq!(Some(inserted.outcome.revision), base, "nothing is committed yet");
                places.insert(inserted.drawing.corners[0][0] as i64);
            }
            let outside = script.insert_dxf(bench.part, bench.sketch, &file("../plate.dxf"));
            assert_eq!(code(outside), ErrorCode::PathOutsideProject);
            Ok(())
        })
        .unwrap();
    assert_eq!((Some(outcome.revision), places), (base.map(|read| read + 1), BTreeSet::from([-30, 70])));
    assert_eq!(kinds(&bench.drawn()), [14, 8, 2, 2]);
}

#[test]
fn t_session_121_looking_at_a_file_changes_nothing_and_shows_what_would_come() {
    let bench = Bench::with(&[("plate.dxf", dxf("", PLATE))]);
    let before = bench.rig.fingerprint();
    let looked_at = bench.rig.session.read_dxf(Path::new("plate.dxf"), None).unwrap();
    assert_eq!(bench.rig.fingerprint(), before);
    let inserted = bench.insert(file("plate.dxf")).unwrap().drawing;
    let figures = |drawing: &allsmith_session::DxfDrawing| {
        (kinds(&drawing.entities), drawing.corners, drawing.unit, drawing.left_out.clone())
    };
    assert_eq!(figures(&looked_at), figures(&inserted));
    bench.rig.session.close(true).unwrap();
    assert_eq!(code(bench.rig.session.read_dxf(Path::new("plate.dxf"), None)), ErrorCode::Cancelled);
}
