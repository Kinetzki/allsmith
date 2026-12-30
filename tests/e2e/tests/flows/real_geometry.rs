//! What people do with parts, assemblies, drawings and files, on real geometry.

use std::f64::consts::{FRAC_1_SQRT_2, PI};

use allsmith_doc_model::{
    AssemblyId, BodyOperation, Command, Dimension, DimensionKind, DimensionTarget, DimensionTolerance, DisplayUnits,
    DrawingId, DrawingView, FeatureKind, FrameRef, HoleDepth, HoleStyle, Instance, InstanceId, Joint, JointFrame,
    JointId, JointMotion, Member, ModelRef, PartId, PlaneRef, Point3, ShapeKind, ShapeRef, Sheet, Sketch, SketchEntity,
    SketchGeometry, Transform, ViewDirection, ViewId, ViewKind, ViewLines,
};
use allsmith_kernel_proto::{EdgeInfo, SketchPlane};
use allsmith_session::{
    Actor, ErrorCode, ExportFormat, ExportRequest, ExportTarget, HostMode, MeasuredThing, Session,
    testing::samples::{box_part, rectangle},
};
use allsmith_sheet_model::{DimensionOutcome, RenderedDimension, TextPiece, ViewOutcome};

use crate::support::*;

/// What a fillet takes off one straight edge.
fn rounded_off(radius: f64, length: f64) -> f64 {
    (1.0 - PI / 4.0) * radius * radius * length
}

fn cap(feature: allsmith_doc_model::FeatureId, end: &str) -> ShapeRef {
    ShapeRef { kind: ShapeKind::Face, name: format!("{feature}/cap/{end}"), neighbors: vec![] }
}

fn export(session: &Session, target: ExportTarget, format: ExportFormat, path: &str) -> Vec<u8> {
    let (path, overwrite, despite_problems) = (path.into(), false, false);
    let request = ExportRequest { actor: Actor::Agent, target, format, path, overwrite, despite_problems };
    std::fs::read(session.export(request).unwrap().path).unwrap()
}

#[test]
fn t_seam_09_a_part_is_built_meshed_saved_and_reopened() {
    let folder = tempfile::tempdir().unwrap();
    let part = box_part("Base", [30.0, 20.0, 10.0]);
    let before = {
        let session = open(folder.path(), HostMode::Headless);
        user(&session, part.commands.clone()).unwrap();
        let body = body(&session, part.part);
        assert_near(body.volume, 6000.0);
        assert_eq!((body.faces.len(), body.edges.len()), (6, 12));
        assert!(!session.view().bodies(part.part).unwrap()[0].shape.mesh().indices.is_empty());
        body
    };
    let session = open(folder.path(), HostMode::Headless);
    assert_eq!(body(&session, part.part), before, "a new worker names every shape as before");
}

#[test]
fn t_seam_12_a_picked_edge_is_found_again_after_the_part_changes() {
    let folder = tempfile::tempdir().unwrap();
    let session = open(folder.path(), HostMode::App);
    let part = box_part("Base", [30.0, 20.0, 10.0]);
    user(&session, part.commands.clone()).unwrap();
    let edges = vec![edge(&session, part.part, |edge| is_front_top(edge, 10.0))];
    let (fillet, round) = add(part.part, FeatureKind::Fillet { edges, radius: 2.0 });
    user(&session, vec![round]).unwrap();
    assert_near(body(&session, part.part).volume, 6000.0 - rounded_off(2.0, 30.0));

    user(&session, vec![resize(&part, 14.0)]).unwrap();
    assert_near(body(&session, part.part).volume, 8400.0 - rounded_off(2.0, 30.0));

    let broken = user(&session, vec![resize(&part, 1.0)]).unwrap();
    assert_eq!(broken.failures.iter().map(|failure| failure.feature).collect::<Vec<_>>(), [fillet]);
    assert_near(body(&session, part.part).volume, 600.0);
    assert!(user(&session, vec![resize(&part, 14.0)]).unwrap().failures.is_empty());

    session.undo(Actor::User, None).unwrap();
    session.undo(Actor::User, None).unwrap();
    assert_near(body(&session, part.part).volume, 8400.0 - rounded_off(2.0, 30.0));
}

#[test]
fn t_seam_13_a_step_that_cannot_be_built_is_refused_and_changes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let session = open(folder.path(), HostMode::App);
    let part = box_part("Base", [30.0, 20.0, 10.0]);
    user(&session, part.commands.clone()).unwrap();
    let edges = vec![edge(&session, part.part, |edge| is_front_top(edge, 10.0))];
    let before = session.snapshot();
    let (_, round) = add(part.part, FeatureKind::Fillet { edges, radius: 50.0 });
    assert_eq!(user(&session, vec![round]).unwrap_err().code, ErrorCode::BuildFailed);
    let after = session.snapshot();
    assert_eq!((after.revision, &after.project), (before.revision, &before.project));
    user(&session, vec![resize(&part, 12.0)]).unwrap();
    assert_near(body(&session, part.part).volume, 7200.0);
}

#[test]
fn a_hole_is_placed_from_the_middle_of_its_face() {
    let folder = tempfile::tempdir().unwrap();
    let session = open(folder.path(), HostMode::App);
    let part = box_part("Base", [30.0, 20.0, 10.0]);
    user(&session, part.commands.clone()).unwrap();
    let at = SketchEntity::new(SketchGeometry::Point { at: [-6.0, -1.0] });
    let plane = PlaneRef::on(cap(part.extrude, "end"));
    let sketch = Sketch { plane, entities: vec![at], constraints: vec![] };
    let (sketch, draw) = add(part.part, FeatureKind::Sketch { sketch });
    let hole = FeatureKind::Hole {
        sketch,
        diameter: 6.0,
        depth: HoleDepth::Through,
        style: Default::default(),
        thread: None,
        target: None,
    };
    user(&session, vec![draw, add(part.part, hole).1]).unwrap();
    let body = body(&session, part.part);
    assert_near(body.volume, 6000.0 - PI * 9.0 * 10.0);
    let wall = body.faces.iter().find(|face| face.radius == Some(3.0)).unwrap();
    assert_near(wall.origin[0], 15.0 - 6.0);
    assert_near(wall.origin[1], 10.0 - 1.0);
}

/// Rounding an edge shrinks the face, and a block over all of it makes the face disappear.
#[test]
fn a_sketch_stays_where_it_was_drawn_when_later_steps_change_its_face() {
    let folder = tempfile::tempdir().unwrap();
    let session = open(folder.path(), HostMode::App);
    let part = box_part("Base", [30.0, 20.0, 10.0]);
    user(&session, part.commands.clone()).unwrap();
    let mut outline = rectangle(PlaneRef::on(cap(part.extrude, "end")), 30.0, 20.0);
    for entity in &mut outline.entities {
        if let SketchGeometry::Point { at } = &mut entity.geometry {
            *at = [at[0] - 15.0, at[1] - 10.0];
        }
    }
    let (sketch, draw) = add(part.part, FeatureKind::Sketch { sketch: outline });
    user(&session, vec![draw]).unwrap();
    let plane = || session.snapshot().parts[&part.part].sketch_planes[&sketch];
    let drawn = plane();
    let expected = SketchPlane { origin: [15.0, 10.0, 10.0], x_direction: [1.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0] };
    for (actual, expected) in
        [(drawn.origin, expected.origin), (drawn.x_direction, expected.x_direction), (drawn.normal, expected.normal)]
    {
        (0..3).for_each(|axis| assert_near(actual[axis], expected[axis]));
    }

    let edges = vec![edge(&session, part.part, |edge| is_front_top(edge, 10.0))];
    user(&session, vec![add(part.part, FeatureKind::Fillet { edges, radius: 2.0 }).1]).unwrap();
    let face = body(&session, part.part).faces.into_iter().find(|face| face.reference.name.ends_with("cap/end"));
    assert_near(face.unwrap().origin[1], 11.0);
    assert_eq!(plane(), drawn);

    session.undo(Actor::User, None).unwrap();
    let operation = BodyOperation::Join { target: None };
    let block = FeatureKind::Extrude {
        sketch,
        distance: 5.0,
        direction: Default::default(),
        until: None,
        other_side: None,
        operation,
    };
    user(&session, vec![add(part.part, block).1]).unwrap();
    assert_near(body(&session, part.part).volume, 9000.0);
    assert_eq!(plane(), drawn);
}

/// Whichever sides of two blocks are joined, the second block has to end up beside the first
/// one, the same way up and the same way round.
#[test]
fn t_joint_01_opposite_faces_meet_without_turning_the_part() {
    let folder = tempfile::tempdir().unwrap();
    let session = open(folder.path(), HostMode::App);
    let size = [30.0, 20.0, 10.0];
    let part = box_part("Block", size);
    user(&session, part.commands.clone()).unwrap();
    let faces = body(&session, part.part).faces;
    let face = |axis: usize, side: f64| {
        let found: Vec<_> = faces.iter().filter(|face| (face.direction[axis] - side).abs() < 1e-9).collect();
        assert_eq!(found.len(), 1);
        FrameRef::Shape { shape: found[0].reference.clone() }
    };
    let assembly = AssemblyId::new();
    let instance = |grounded| Instance {
        id: InstanceId::new(),
        name: String::new(),
        member: Member::Part(part.part),
        grounded,
        placement: Transform::IDENTITY,
    };
    let (first, second) = (instance(true), instance(false));
    let (first_id, second_id) = (first.id, second.id);
    let joint = JointId::new();
    let side_by_side = |axis, side: f64| Joint {
        id: joint,
        name: String::new(),
        parent: JointFrame { instance: first_id, at: face(axis, side) },
        child: JointFrame { instance: second_id, at: face(axis, -side) },
        flip: true,
        motion: JointMotion::Rigid,
    };
    user(
        &session,
        vec![
            Command::AddAssembly { id: assembly, name: "Row".into() },
            Command::AddInstance { assembly, instance: first },
            Command::AddInstance { assembly, instance: second },
            Command::AddJoint { assembly, joint: side_by_side(0, 1.0) },
        ],
    )
    .unwrap();
    for (axis, side) in [(0, 1.0), (0, -1.0), (1, 1.0), (1, -1.0), (2, 1.0), (2, -1.0)] {
        user(&session, vec![Command::EditJoint { assembly, joint: side_by_side(axis, side) }]).unwrap();
        let snapshot = session.snapshot();
        let state = &snapshot.assemblies[&assembly];
        assert!(state.broken_joints.is_empty(), "{:?}", state.broken_joints);
        let Transform { translation, rotation } = state.placements[&second_id];
        for other in 0..3 {
            assert_near(translation[other], if other == axis { side * size[axis] } else { 0.0 });
            assert_near(rotation[other], 0.0);
        }
        assert_near(rotation[3].abs(), 1.0);
    }
}

#[test]
fn t_seam_113_two_parts_are_measured_where_they_stand() {
    let folder = tempfile::tempdir().unwrap();
    let session = open(folder.path(), HostMode::App);
    let part = box_part("Base", [30.0, 20.0, 10.0]);
    user(&session, part.commands.clone()).unwrap();
    let (assembly, still, moving) = (AssemblyId::new(), InstanceId::new(), InstanceId::new());
    let above = Transform { translation: [0.0, 0.0, 10.25], ..Transform::IDENTITY };
    let instance = |id, placement| {
        let (name, member) = (String::new(), Member::Part(part.part));
        Command::AddInstance { assembly, instance: Instance { id, name, member, placement, grounded: true } }
    };
    let stack = Command::AddAssembly { id: assembly, name: "Stack".into() };
    user(&session, vec![stack, instance(still, Transform::IDENTITY), instance(moving, above)]).unwrap();

    let between = |end: &str, other: &str| {
        let [a, b] = [(still, end), (moving, other)].map(|(instance, end)| {
            let shape = Some(cap(part.extrude, end));
            MeasuredThing { instance: Some(instance), component: None, shape }
        });
        let measured = session.view().measure(ModelRef::Assembly(assembly), &a, &b).unwrap().measurement;
        assert_near(measured.angle.unwrap(), 0.0);
        let [planes] = measured.between.as_slice() else { panic!("{measured:?}") };
        [measured.distance, planes.distance]
    };
    let assert_distances = |found: [f64; 2], expected: [f64; 2]| {
        found.into_iter().zip(expected).for_each(|(found, expected)| assert_near(found, expected));
    };
    let assert_gap = |gap: f64| {
        let within = |limit| session.view().interference(assembly, limit).unwrap().too_close;
        assert_eq!(within(gap - 0.1), []);
        let found = within(gap + 0.1);
        assert_eq!((found.len(), found[0].a, found[0].b), (1, still, moving));
        assert_near(found[0].distance, gap);
    };
    assert_distances(between("end", "start"), [0.25, 0.25]);
    assert_distances(between("start", "end"), [20.25, 20.25]);
    assert_gap(0.25);

    // Turned by a quarter about Z, it reaches 20 mm back from its corner.
    let turned = [0.0, 0.0, FRAC_1_SQRT_2, FRAC_1_SQRT_2];
    let beside = Transform { translation: [52.5, 0.0, 0.0], rotation: turned };
    user(&session, vec![Command::PlaceInstance { assembly, instance: moving, placement: beside, grounded: true }])
        .unwrap();
    assert_distances(between("end", "end"), [2.5, 0.0]);
    assert_gap(2.5);
}

#[test]
fn t_e2e_05_two_parts_become_an_assembly_and_a_drawing() {
    let folder = tempfile::tempdir().unwrap();
    let session = open(folder.path(), HostMode::App);
    let part = box_part("Base", [30.0, 20.0, 10.0]);
    user(&session, part.commands.clone()).unwrap();

    let assembly = AssemblyId::new();
    let instance = |grounded| Instance {
        id: InstanceId::new(),
        name: String::new(),
        member: Member::Part(part.part),
        grounded,
        placement: Transform::IDENTITY,
    };
    let (lower, upper) = (instance(true), instance(false));
    let (lower_id, upper_id) = (lower.id, upper.id);
    let frame = |instance, end| JointFrame { instance, at: FrameRef::Shape { shape: cap(part.extrude, end) } };
    let joint = |distance| Joint {
        id: JointId::new(),
        name: String::new(),
        parent: frame(lower_id, "end"),
        child: frame(upper_id, "start"),
        flip: true,
        motion: JointMotion::Slider { distance },
    };
    let on_top = joint(0.0);
    let pressed_in = Joint { motion: JointMotion::Slider { distance: -4.0 }, ..on_top.clone() };
    user(
        &session,
        vec![
            Command::AddAssembly { id: assembly, name: "Stack".into() },
            Command::AddInstance { assembly, instance: lower },
            Command::AddInstance { assembly, instance: upper },
            Command::AddJoint { assembly, joint: on_top },
        ],
    )
    .unwrap();
    let state = &session.snapshot().assemblies[&assembly];
    assert!(state.broken_joints.is_empty(), "{:?}", state.broken_joints);
    assert_near(state.placements[&upper_id].translation[2], 10.0);
    let overlaps = || session.view().interference(assembly, 0.0).unwrap().overlaps;
    assert_eq!(overlaps(), [], "touching is not overlapping");
    let bill = session.view().bill_of_materials(assembly).unwrap();
    assert_eq!((bill.len(), bill[0].quantity), (1, 2));
    user(&session, vec![Command::EditJoint { assembly, joint: pressed_in }]).unwrap();
    let pressed = overlaps();
    assert_eq!(pressed.len(), 1);
    assert_near(pressed[0].volume, 30.0 * 20.0 * 4.0);
    session.undo(Actor::User, None).unwrap();

    let (drawing, view) = (DrawingId::new(), ViewId::new());
    let front_edge = |instance, height| DimensionTarget {
        instance: Some(instance),
        shape: edge(&session, part.part, |edge| is_front_top(edge, height)),
    };
    let dimension = |a, b, text_at| Command::AddDimension {
        drawing,
        dimension: Dimension::new(view, DimensionKind::Linear { a, b }, text_at),
    };
    let kind = ViewKind::Base { model: ModelRef::Assembly(assembly), direction: ViewDirection::Front, exploded: 0.0 };
    user(
        &session,
        vec![
            Command::AddDrawing { id: drawing, name: "Stack".into(), sheet: Sheet::default() },
            Command::AddView { drawing, view: DrawingView { id: view, ..DrawingView::new(kind, [150.0, 150.0]) } },
            dimension(front_edge(lower_id, 0.0), None, [0.0, -20.0]),
            dimension(front_edge(lower_id, 0.0), Some(front_edge(upper_id, 10.0)), [30.0, 0.0]),
        ],
    )
    .unwrap();
    let shown = || {
        let sheet = session.view().render_drawing(drawing).unwrap();
        let ViewOutcome::Drawn { visible, dimensions, .. } = &sheet.views[0].outcome else { panic!("{sheet:?}") };
        for (axis, size) in [(0, 30.0), (1, 20.0)] {
            let along = visible.iter().flatten().map(|point| point[axis]);
            assert_near(along.clone().fold(f64::MIN, f64::max) - along.fold(f64::MAX, f64::min), size);
        }
        let text = |dimension: &RenderedDimension| match &dimension.outcome {
            DimensionOutcome::Value { text, .. } => text.clone(),
            DimensionOutcome::Dangling { reason } => panic!("{reason}"),
        };
        dimensions.iter().map(text).collect::<Vec<_>>()
    };
    assert_eq!(shown(), ["30", "20"]);
    user(&session, vec![Command::SetUnits { units: DisplayUnits::Inches }]).unwrap();
    assert_eq!(shown(), ["1.181", "0.787"]);

    let target = ExportTarget::Drawing(drawing);
    assert!(export(&session, target, ExportFormat::Pdf, "stack.pdf").starts_with(b"%PDF-"));
    let dxf = String::from_utf8(export(&session, target, ExportFormat::Dxf, "stack.dxf")).unwrap();
    assert!(dxf.contains("1.181") && dxf.contains("0.787"));
}

#[test]
fn t_seam_117_a_drawing_says_how_four_counterbored_holes_are_drilled() {
    let folder = tempfile::tempdir().unwrap();
    let session = open(folder.path(), HostMode::Headless);
    let part = box_part("Plate", [40.0, 30.0, 12.0]);
    user(&session, part.commands.clone()).unwrap();
    let spots = [[8.0, 8.0], [32.0, 8.0], [8.0, 22.0], [32.0, 22.0]];
    let entities = spots.map(|at| SketchEntity::new(SketchGeometry::Point { at })).to_vec();
    let spots = Sketch { plane: PlaneRef::Xy { offset: 12.0 }, entities, constraints: vec![] };
    let (sketch, draw) = add(part.part, FeatureKind::Sketch { sketch: spots });
    let step = |depth, thread| {
        let (depth, style) = (HoleDepth::Blind { depth }, HoleStyle::Counterbore { diameter: 11.0, depth: 6.4 });
        FeatureKind::Hole { sketch, diameter: 6.6, depth, style, thread, target: None }
    };
    let (hole, drill) = add(part.part, step(10.0, None));
    user(&session, vec![draw, drill]).unwrap();

    let is_near = |at: Point3, place: Point3| at.iter().zip(place).all(|(a, b)| (a - b).abs() < 1e-6);
    let is_rim = |edge: &EdgeInfo| edge.radius == Some(5.5) && is_near(edge.origin, [32.0, 22.0, 12.0]);
    let rim = edge(&session, part.part, is_rim);
    let (drawing, top) = (DrawingId::new(), ViewId::new());
    let view = |id, direction, at, hidden| {
        let kind = ViewKind::Base { model: ModelRef::Part(part.part), direction, exploded: 0.0 };
        let lines = ViewLines { hidden, smooth: false };
        Command::AddView { drawing, view: DrawingView { id, lines, ..DrawingView::new(kind, at) } }
    };
    let kind = DimensionKind::Hole { edge: DimensionTarget { instance: None, shape: rim } };
    let tolerance = Some(DimensionTolerance::Limits { upper: 0.1, lower: 0.0 });
    let commands = vec![
        Command::AddDrawing { id: drawing, name: "Plate".into(), sheet: Sheet::default() },
        view(top, ViewDirection::Top, [100.0, 200.0], true),
        view(ViewId::new(), ViewDirection::Front, [100.0, 100.0], true),
        view(ViewId::new(), ViewDirection::Front, [250.0, 100.0], false),
        Command::AddDimension {
            drawing,
            dimension: Dimension { tolerance, ..Dimension::new(top, kind, [40.0, 30.0]) },
        },
    ];
    user(&session, commands).unwrap();
    let shown = || {
        let sheet = session.view().render_drawing(drawing).unwrap();
        let hidden = sheet.views.iter().map(|view| match &view.outcome {
            ViewOutcome::Drawn { hidden, .. } => hidden.len(),
            ViewOutcome::Failed { reason } => panic!("{reason}"),
        });
        let hidden = hidden.collect::<Vec<_>>();
        let ViewOutcome::Drawn { dimensions, .. } = &sheet.views[0].outcome else { unreachable!() };
        (hidden, dimensions[0].outcome.clone())
    };

    let (hidden, callout) = shown();
    assert!(hidden[1] > 0 && hidden[2] == 0, "only the first view from the front shows what is behind: {hidden:?}");
    let DimensionOutcome::Value { value, text, rows, arrows, .. } = callout else { panic!("{callout:?}") };
    assert_eq!((value, text.as_str()), (6.6, "4× ⌀6.6 +0.1/0 ↧10 ⌴ ⌀11 ↧6.4"));
    let plain = |text: &str| TextPiece::Plain { text: text.into() };
    let limits = TextPiece::Stacked { upper: "+0.1".into(), lower: "0".into() };
    assert_eq!(rows, [vec![plain("4× ⌀6.6"), limits, plain("↧10")], vec![plain("⌴ ⌀11 ↧6.4")]]);
    // The hole is 12 to the right of the middle of the plate and 7 above it.
    let [[[x, y], [along, up]]] = arrows[..] else { panic!("{arrows:?}") };
    assert_near(x + along * 5.5, 112.0);
    assert_near(y + up * 5.5, 207.0);

    let edit = |kind| Command::EditFeature { part: part.part, feature: hole, kind, formulas: None };
    user(&session, vec![edit(step(9.0, None))]).unwrap();
    let DimensionOutcome::Value { text, .. } = shown().1 else { panic!("it follows the step") };
    assert_eq!(text, "4× ⌀6.6 +0.1/0 ↧9 ⌴ ⌀11 ↧6.4");
    user(&session, vec![edit(step(9.0, Some("M8x1.25".into())))]).unwrap();
    let DimensionOutcome::Dangling { reason } = shown().1 else { panic!("a thread takes no tolerance") };
    assert!(reason.starts_with("a threaded hole takes no tolerance here"), "{reason}");
}

#[test]
fn t_e2e_06_a_step_file_is_imported_changed_and_exported() {
    let folder = tempfile::tempdir().unwrap();
    let session = open(folder.path(), HostMode::Headless);
    let part = box_part("Base", [30.0, 20.0, 10.0]);
    user(&session, part.commands.clone()).unwrap();
    let step = export(&session, ExportTarget::Model(ModelRef::Part(part.part)), ExportFormat::Step, "base.step");
    assert!(step.starts_with(b"ISO-10303-21"));

    session.import_step(Actor::User, None, "base.step".as_ref(), None).unwrap();
    let imported: PartId = session.snapshot().project.parts[1].id;
    assert_near(body(&session, imported).volume, 6000.0);
    let edges = vec![edge(&session, imported, |edge| is_front_top(edge, 10.0))];
    user(&session, vec![add(imported, FeatureKind::Fillet { edges, radius: 2.0 }).1]).unwrap();
    let expected = 6000.0 - rounded_off(2.0, 30.0);
    assert_near(body(&session, imported).volume, expected);

    let model = ExportTarget::Model(ModelRef::Part(imported));
    let stl = export(&session, model, ExportFormat::Stl, "rounded.stl");
    let triangles = u32::from_le_bytes(stl[80..84].try_into().unwrap()) as usize;
    assert!(triangles > 12 && stl.len() == 84 + 50 * triangles);
    export(&session, model, ExportFormat::Step, "rounded.step");
    session.import_step(Actor::User, None, "rounded.step".as_ref(), None).unwrap();
    let again = session.snapshot().project.parts[2].id;
    assert_near(body(&session, again).volume, expected);

    drop(session);
    let session = open(folder.path(), HostMode::Headless);
    assert_near(body(&session, imported).volume, expected);
}
