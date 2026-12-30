//! Files for laser cutters and 3D printers.

use std::path::Path;

use allsmith_doc_model::{
    Command, Feature, FeatureId, FeatureKind, PartId, PlaneRef, Point2, Sketch, SketchEntity, SketchGeometry,
};
use allsmith_flat_files::{Curve, FlatFile, Unit, read};
use allsmith_kernel_proto::KernelError;
use allsmith_session::{
    Actor, CuttingFile, CuttingRequest, ErrorCode, FlatShape, PrintedPart, PrintingFile, PrintingRequest, SessionError,
    SwitchedOff,
};
use serde_json::json;

use crate::common::{Rig, add, cap, code};

type Write<'a> = &'a dyn Fn(Actor, &str) -> Result<(), SessionError>;

struct Bench {
    rig: Rig,
    part: PartId,
    /// The upper face of a box of 40 x 30 x 10 mm.
    top: FlatShape,
    sketch: FeatureId,
}

impl Bench {
    /// With a second sketch that has these curves.
    fn new(draw: impl FnOnce(&mut Drawing)) -> Self {
        let rig = Rig::app();
        let plate = rig.add_box("Plate", [40.0, 30.0, 10.0]);
        let mut drawing = Drawing(Vec::new());
        draw(&mut drawing);
        let sketch = Sketch { plane: PlaneRef::Xy { offset: 0.0 }, entities: drawing.0, constraints: vec![] };
        let step = Feature::new(FeatureKind::Sketch { sketch });
        let sketch = step.id;
        rig.user(vec![add(plate.part, step)]).unwrap();
        let top = FlatShape::Face { part: plate.part, face: cap(plate.extrude, "end") };
        Self { rig, part: plate.part, top, sketch }
    }

    fn drawn(&self) -> FlatShape {
        FlatShape::Sketch { part: self.part, sketch: self.sketch }
    }

    /// Checked first, as the window does before it asks for a file.
    fn cut(&self, actor: Actor, shape: &FlatShape, path: &str) -> Result<CuttingFile, SessionError> {
        let checked = self.rig.session.view().check_cutting(shape);
        let request = CuttingRequest { actor, shape: shape.clone(), path: path.into(), overwrite: false };
        let written = self.rig.session.write_cutting(&request);
        if let Err(error) = checked {
            assert_eq!(written.as_ref().unwrap_err(), &error);
        }
        written
    }

    /// What another program reads in the file.
    fn read(&self, path: &str) -> FlatFile {
        read(&self.rig.repository.export(path).unwrap(), None).unwrap()
    }

    fn print(&self, actor: Actor, parts: &[PartId], path: &str) -> Result<PrintingFile, SessionError> {
        let request = PrintingRequest { actor, parts: parts.to_vec(), path: path.into(), overwrite: false };
        self.rig.session.write_printing(&request)
    }
}

struct Drawing(Vec<SketchEntity>);

impl Drawing {
    fn add(&mut self, geometry: SketchGeometry) -> allsmith_doc_model::EntityId {
        let entity = SketchEntity::new(geometry);
        let id = entity.id;
        self.0.push(entity);
        id
    }

    fn point(&mut self, at: Point2) -> allsmith_doc_model::EntityId {
        self.add(SketchGeometry::Point { at })
    }

    fn line(&mut self, start: Point2, end: Point2) {
        let (start, end) = (self.point(start), self.point(end));
        self.add(SketchGeometry::Line { start, end });
    }

    fn arc(&mut self, center: Point2, start: Point2, end: Point2) {
        let (center, start, end) = (self.point(center), self.point(start), self.point(end));
        self.add(SketchGeometry::Arc { center, start, end });
    }

    fn circle(&mut self, center: Point2, radius: f64) {
        let center = self.point(center);
        self.add(SketchGeometry::Circle { center, radius });
    }

    fn rectangle(&mut self, [x0, y0]: Point2, [x1, y1]: Point2) {
        let corners = [[x0, y0], [x1, y0], [x1, y1], [x0, y1]];
        (0..4).for_each(|corner| self.line(corners[corner], corners[(corner + 1) % 4]));
    }

    /// A slot whose first line runs to the right or to the left, and with it the way around.
    fn slot(&mut self, middle: f64, to_the_right: bool) {
        let ends = [[-5.0, middle - 2.0], [5.0, middle - 2.0]];
        let [from, to] = if to_the_right { ends } else { [ends[1], ends[0]] };
        self.line(from, to);
        for (center, start, end) in slot_ends(middle) {
            self.arc(center, start, end);
        }
        self.line([5.0, middle + 2.0], [-5.0, middle + 2.0]);
    }
}

fn slot_ends(middle: f64) -> [(Point2, Point2, Point2); 2] {
    let (low, high) = (middle - 2.0, middle + 2.0);
    [([5.0, middle], [5.0, low], [5.0, high]), ([-5.0, middle], [-5.0, high], [-5.0, low])]
}

fn same(a: Point2, b: Point2) -> bool {
    (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6
}

#[test]
fn t_session_120_a_flat_face_is_written_at_its_true_size() {
    let bench = Bench::new(|_| {});
    let revision = bench.rig.revision();
    let written = bench.cut(Actor::Agent, &bench.top, "out/plate.dxf").unwrap();
    let path = Path::new("out/plate.dxf").to_owned();
    assert_eq!(written, CuttingFile { path, size: [40.0, 30.0], switched_off: vec![] });
    let file = bench.read("out/plate.dxf");
    assert_eq!((file.unit, file.names_unit, file.left_out), (Unit::Millimetre, true, vec![]));
    assert_eq!(file.corners, [[-20.0, -15.0], [20.0, 15.0]], "from the middle of the face");
    assert!(file.curves.len() == 4 && file.curves.iter().all(|curve| matches!(curve, Curve::Line { .. })));
    assert_eq!(bench.rig.revision(), revision, "nothing has changed");
}

#[test]
fn t_session_120_a_sketch_is_written_with_all_its_outlines() {
    let bench = Bench::new(|draw| {
        draw.rectangle([-50.0, -30.0], [50.0, 30.0]);
        draw.slot(10.0, true);
        draw.slot(-10.0, false);
        draw.circle([30.0, 0.0], 2.25);
    });
    let written = bench.cut(Actor::User, &bench.drawn(), "plate.dxf").unwrap();
    assert_eq!(written.size, [100.0, 60.0]);
    let curves = bench.read("plate.dxf").curves;
    assert_eq!(curves.len(), 4 + 4 + 4 + 1);
    assert!(curves.contains(&Curve::Circle { center: [30.0, 0.0], radius: 2.25 }), "{curves:?}");
    for (center, start, end) in [10.0, -10.0].into_iter().flat_map(slot_ends) {
        let is_it = |curve: &Curve| matches!(*curve, Curve::Arc { center: c, start: s, end: e } if same(c, center) && same(s, start) && same(e, end));
        assert_eq!(curves.iter().filter(|curve| is_it(curve)).count(), 1, "{center:?} in {curves:?}");
    }
}

#[test]
fn t_session_120_what_cannot_be_cut_out_is_refused_with_its_place() {
    type Draw = fn(&mut Drawing);
    let open: Draw = |draw| {
        draw.line([0.0, 0.0], [10.0, 0.0]);
        draw.line([10.0, 0.0], [10.0, 7.0]);
    };
    let crossing: Draw = |draw| {
        draw.rectangle([0.0, 0.0], [10.0, 10.0]);
        draw.circle([10.0, 5.0], 1.0);
    };
    let branch: Draw = |draw| {
        draw.rectangle([0.0, 0.0], [10.0, 10.0]);
        draw.line([0.0, 0.0], [10.0, 10.0]);
    };
    for (draw, words, has_place) in [
        (open, "is open at", true),
        (crossing, "crosses or touches itself at", true),
        (branch, "more than two curves meet at", true),
        (|_: &mut Drawing| {}, "has no closed profile", false),
    ] as [(Draw, &str, bool); 4]
    {
        let bench = Bench::new(draw);
        let error = bench.cut(Actor::User, &bench.drawn(), "a.dxf").unwrap_err();
        assert_eq!((error.code, error.details["at"].is_array()), (ErrorCode::InvalidArgs, has_place), "{error:?}");
        assert!(error.message.contains(words), "{}", error.message);
        assert_eq!(bench.rig.repository.export("a.dxf"), None);
    }

    let bench = Bench::new(|_| {});
    let no_sketch = FlatShape::Sketch { part: bench.part, sketch: FeatureId::new() };
    let gone = FlatShape::Face { part: bench.part, face: cap(FeatureId::new(), "end") };
    let elsewhere = FlatShape::Sketch { part: PartId::new(), sketch: bench.sketch };
    let cut = |shape| code(bench.cut(Actor::User, shape, "a.dxf"));
    assert_eq!(
        [&no_sketch, &gone, &elsewhere].map(cut),
        [ErrorCode::NotFound, ErrorCode::RefLost, ErrorCode::NotFound]
    );
    // The played kernel has flat faces only.
    bench.rig.kernel.fail_next(KernelError::Rejected { reason: "only a flat face can be cut out".into() });
    let round = bench.rig.session.view().check_cutting(&bench.top).unwrap_err();
    assert_eq!((round.code, &*round.message), (ErrorCode::BuildFailed, "only a flat face can be cut out"));
}

#[test]
fn t_session_120_parts_are_written_into_one_file_with_their_names() {
    let bench = Bench::new(|_| {});
    let lid = bench.rig.add_box("Lid & \"seal\"", [40.5, 30.0, 2.0]);
    bench.rig.stack(&lid);
    let written = bench.print(Actor::Agent, &[lid.part, bench.part, lid.part], "case.3mf").unwrap();
    let printed = |name: &str, size| PrintedPart { name: name.to_owned(), size };
    // Of both bodies of the lid, the second of which stands on the first.
    let parts = vec![printed("Lid & \"seal\"", [40.5, 30.0, 7.0]), printed("Plate", [40.0, 30.0, 10.0])];
    assert_eq!(
        written,
        PrintingFile { path: "case.3mf".into(), parts, switched_off: vec![] },
        "each once, in this order"
    );
    assert!(bench.rig.repository.export("case.3mf").unwrap().starts_with(b"PK"));

    let empty = PartId::new();
    bench.rig.user(vec![Command::AddPart { id: empty, name: "Empty".into() }]).unwrap();
    for (parts, expected, words) in [
        (vec![], ErrorCode::InvalidArgs, "at least one"),
        (vec![lid.part, empty], ErrorCode::InvalidArgs, "Empty has no geometry"),
        (vec![lid.part, PartId::new()], ErrorCode::NotFound, "part"),
    ] {
        let error = bench.print(Actor::User, &parts, "a.3mf").unwrap_err();
        assert!(error.code == expected && error.message.contains(words), "{error:?}");
        assert_eq!(bench.rig.session.view().check_printing(&parts), Err(error));
    }
    assert_eq!(bench.rig.session.view().check_printing(&[lid.part]), Ok(()));
    assert_eq!(bench.rig.repository.export("a.3mf"), None);
}

#[test]
fn t_session_120_files_for_machines_keep_the_rules_of_the_other_exports() {
    let bench = Bench::new(|draw| draw.circle([0.0, 0.0], 5.0));
    let cut = |actor, path: &str| bench.cut(actor, &bench.drawn(), path).map(drop);
    let print = |actor, path: &str| bench.print(actor, &[bench.part], path).map(drop);
    let kinds: [(Write<'_>, &str); 2] = [(&cut, "dxf"), (&print, "3mf")];
    for (write, ending) in kinds {
        let file = format!("out/a.{ending}");
        write(Actor::Agent, &file).unwrap();
        for (path, expected) in [
            (&*file, ErrorCode::FileExists),
            (&*format!("../a.{ending}"), ErrorCode::PathOutsideProject),
            ("a.bat", ErrorCode::InvalidArgs),
        ] {
            assert_eq!(code(write(Actor::Agent, path)), expected, "{path}");
        }
        write(Actor::User, &format!("../{ending}")).unwrap();
        bench.rig.repository.fail_saves(true);
        assert_eq!(code(write(Actor::User, &format!("b.{ending}"))), ErrorCode::SaveFailed);
        bench.rig.repository.fail_saves(false);
        bench.rig.session.admit_agents(false);
        assert_eq!(code(write(Actor::Agent, &format!("b.{ending}"))), ErrorCode::Cancelled);
        bench.rig.session.admit_agents(true);
    }
}

#[test]
fn t_session_120_what_is_switched_off_is_not_in_the_file() {
    let bench = Bench::new(|draw| draw.circle([0.0, 0.0], 5.0));
    let off = Command::SwitchFeature { part: bench.part, feature: bench.sketch, off: true };
    bench.rig.user(vec![off]).unwrap();
    let named = [SwitchedOff { part: "Plate".into(), feature: "Sketch 2".into() }];
    assert_eq!(bench.cut(Actor::User, &bench.top, "a.dxf").unwrap().switched_off, named);
    assert_eq!(bench.print(Actor::User, &[bench.part], "a.3mf").unwrap().switched_off, named);
    let error = bench.cut(Actor::User, &bench.drawn(), "b.dxf").unwrap_err();
    assert_eq!(
        (error.code, &*error.message),
        (ErrorCode::InvalidArgs, "Sketch 2 cannot be cut out: it is switched off")
    );
}

/// Agents and other programs name the format so.
#[test]
fn t_session_120_the_formats_have_short_names() {
    let named = |name: &str| serde_json::from_value::<allsmith_session::ExportFormat>(json!(name)).unwrap();
    assert_eq!([named("cutting"), named("3mf")].map(|format| json!(format)), [json!("cutting"), json!("3mf")]);
}
