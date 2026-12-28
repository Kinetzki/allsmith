use allsmith_doc_model::{
    Command, Dimension, DimensionId, DimensionKind, DimensionTarget, DisplayUnits, DrawingId, DrawingView, EntityId,
    FeatureKind, ModelRef, PartId, Sheet, SketchEdit, SketchGeometry, ViewDirection, ViewId, ViewKind,
};
use allsmith_mesh_data::SceneBody;
use allsmith_session::{Actor, ErrorCode, ExportFormat, ExportRequest, ExportTarget, testing::samples::BoxPart};
use allsmith_sheet_model::{DimensionOutcome, RenderedSheet, ViewOutcome};

use crate::common::{Rig, code, resize};

#[test]
fn t_session_15_a_preview_shows_the_solved_sketch_and_changes_nothing() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let other = rig.add_box("Other", [1.0, 1.0, 1.0]);
    let corner = first_point(&rig, &part);
    let moved = |part: &BoxPart, point, to| {
        let edits = vec![SketchEdit::MovePoint { point, to }];
        Command::EditSketch { part: part.part, sketch: part.sketch, edits }
    };
    let events = rig.events();
    let before = rig.fingerprint();
    rig.kernel.reset_counts();
    let preview = rig.session.view().preview_sketches(part.part, &[moved(&part, corner, [-5.0, -4.0])]).unwrap();
    assert_eq!(preview.sketch_points[&part.sketch][&corner], [-5.0, -4.0]);
    assert_eq!(preview.bodies.len(), 1);
    rig.session.view().preview_sketches(part.part, &[]).unwrap();

    let refused = [
        ("another part", part.part, moved(&other, first_point(&rig, &other), [0.0, 0.0]), ErrorCode::InvalidArgs),
        ("another step", part.part, resize(&part, 25.0), ErrorCode::InvalidArgs),
        ("too far", part.part, moved(&part, corner, [2e6, 0.0]), ErrorCode::InvalidArgs),
        ("unknown point", part.part, moved(&part, EntityId::new(), [0.0, 0.0]), ErrorCode::NotFound),
        ("unknown part", PartId::new(), moved(&part, corner, [0.0, 0.0]), ErrorCode::NotFound),
    ];
    for (name, id, command, expected) in refused {
        assert_eq!(code(rig.session.view().preview_sketches(id, &[command])), expected, "{name}");
    }
    assert_eq!(rig.kernel.calls(), 0, "nothing is built, however much depends on the sketch");
    assert_eq!(rig.fingerprint(), before);
    assert!(events.lock().unwrap().is_empty());
}

fn first_point(rig: &Rig, part: &BoxPart) -> EntityId {
    let snapshot = rig.session.snapshot();
    let feature = &snapshot.project.part(part.part).unwrap().features[0];
    let FeatureKind::Sketch { sketch } = &feature.kind else { panic!("{feature:?}") };
    sketch.entities.iter().find(|entity| matches!(entity.geometry, SketchGeometry::Point { .. })).unwrap().id
}

#[test]
fn a_part_scene_matches_the_topology() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    rig.stack(&part);
    let scene = rig.session.view().part_scene(part.part).unwrap();
    let topology = rig.session.view().topology(part.part).unwrap();
    assert_eq!(scene.len(), 2);
    assert_eq!(scene[0].id, format!("{}:0", part.extrude));
    assert_eq!(scene[0].transform, SceneBody::IDENTITY);
    for (drawn, body) in scene.iter().zip(&topology.bodies) {
        let mesh = drawn.shape.mesh();
        assert_eq!((mesh.faces.len(), mesh.edges.len()), (body.faces.len(), body.edges.len()));
        for (face, info) in mesh.faces.iter().zip(&body.faces) {
            let first = mesh.indices[face.start as usize] as usize * 3;
            assert_eq!(mesh.normals[first..first + 3], info.direction.map(|value| value as f32));
        }
        for (edge, info) in mesh.edges.iter().zip(&body.edges) {
            let start = edge.start as usize * 3;
            assert_eq!(mesh.edge_positions[start..start + 3], info.start.map(|value| value as f32));
        }
    }
    let empty = PartId::new();
    rig.user(vec![Command::AddPart { id: empty, name: "Empty".into() }]).unwrap();
    assert!(rig.session.view().part_scene(empty).unwrap().is_empty());
    assert_eq!(code(rig.session.view().part_scene(PartId::new())), ErrorCode::NotFound);
}

/// A drawing with one front view and a dimension on the box's `width`.
fn front_view(rig: &Rig, part: &BoxPart, width: f64) -> DrawingId {
    let topology = rig.session.view().topology(part.part).unwrap();
    let edge = topology.bodies[0].edges.iter().find(|edge| edge.length == width).unwrap();
    let (id, view) = (DrawingId::new(), ViewId::new());
    let kind = ViewKind::Base { model: ModelRef::Part(part.part), direction: ViewDirection::Front, exploded: 0.0 };
    let a = DimensionTarget { instance: None, shape: edge.reference.clone() };
    let kind_of_dimension = DimensionKind::Linear { a, b: None };
    let dimension = Dimension { id: DimensionId::new(), view, kind: kind_of_dimension, text_at: [0.0, 30.0] };
    let commands = vec![
        Command::AddDrawing { id, name: "Sheet".into(), sheet: Sheet::default() },
        Command::AddView {
            drawing: id,
            view: DrawingView { id: view, name: String::new(), position: [100.0, 100.0], kind },
        },
        Command::AddDimension { drawing: id, dimension },
    ];
    rig.user(commands).unwrap();
    id
}

fn dimension_text(sheet: &RenderedSheet) -> &str {
    let ViewOutcome::Drawn { dimensions, .. } = &sheet.views[0].outcome else { panic!("{:?}", sheet.views[0]) };
    let DimensionOutcome::Value { text, .. } = &dimensions[0].outcome else { panic!("{:?}", dimensions[0]) };
    text
}

fn dxf_lines(rig: &Rig, drawing: DrawingId) -> Vec<String> {
    export(rig, drawing, ExportFormat::Dxf, "out.dxf");
    let bytes = rig.repository.export("out.dxf").unwrap();
    String::from_utf8(bytes).unwrap().lines().map(|line| line.trim().to_owned()).collect()
}

fn export(rig: &Rig, drawing: DrawingId, format: ExportFormat, path: &str) {
    let target = ExportTarget::Drawing(drawing);
    rig.session
        .export(ExportRequest {
            actor: Actor::User,
            target,
            format,
            path: path.into(),
            overwrite: true,
            despite_problems: false,
        })
        .unwrap();
}

#[test]
fn t_seam_04_a_drawing_is_rendered_from_the_current_model() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let drawing = front_view(&rig, &part, 30.0);
    let sheet = rig.session.view().render_drawing(drawing).unwrap();
    assert_eq!(dimension_text(&sheet), "30");
    rig.user(vec![resize(&part, 25.0)]).unwrap();
    assert_ne!(rig.session.view().render_drawing(drawing).unwrap(), sheet);
    assert_eq!(code(rig.session.view().render_drawing(DrawingId::new())), ErrorCode::NotFound);
}

#[test]
fn t_seam_04_a_project_in_inches_draws_and_exports_inches() {
    let rig = Rig::app();
    // 1.235 inches, a number that nothing else on the sheet has.
    let part = rig.add_box("Base", [31.369, 20.0, 10.0]);
    let drawing = front_view(&rig, &part, 31.369);
    assert_eq!(dimension_text(&rig.session.view().render_drawing(drawing).unwrap()), "31.37");
    assert!(dxf_lines(&rig, drawing).iter().any(|line| line == "31.37"));

    rig.user(vec![Command::SetUnits { units: DisplayUnits::Inches }]).unwrap();
    let sheet = rig.session.view().render_drawing(drawing).unwrap();
    assert_eq!((sheet.units, dimension_text(&sheet)), (DisplayUnits::Inches, "1.235"));
    let lines = dxf_lines(&rig, drawing);
    assert!(lines.iter().any(|line| line == "1.235"));
    assert!(!lines.iter().any(|line| line == "31.37"));
}

#[test]
fn t_seam_04_a_restarted_worker_gets_the_drawn_parts_again() {
    type Draw = fn(&Rig, DrawingId);
    let draw: [(&str, Draw); 3] = [
        ("screen", |rig, drawing| {
            assert_eq!(dimension_text(&rig.session.view().render_drawing(drawing).unwrap()), "30");
        }),
        ("pdf", |rig, drawing| export(rig, drawing, ExportFormat::Pdf, "out.pdf")),
        ("dxf", |rig, drawing| assert!(dxf_lines(rig, drawing).iter().any(|line| line == "30"))),
    ];
    for (name, draw) in draw {
        let rig = Rig::app();
        let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
        let drawing = front_view(&rig, &part, 30.0);
        rig.kernel.restart();
        rig.kernel.reset_counts();
        draw(&rig, drawing);
        assert_eq!(rig.kernel.built(), [part.sketch, part.extrude], "{name}");
    }
}

#[test]
fn t_seam_04_a_view_is_projected_again_only_when_its_model_changed() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let drawing = front_view(&rig, &part, 30.0);
    let sheet = rig.session.view().render_drawing(drawing).unwrap();
    let dimension = rig.session.snapshot().project.drawing(drawing).unwrap().dimensions[0].clone();

    rig.kernel.reset_counts();
    let moved = Dimension { text_at: [0.0, 40.0], ..dimension };
    rig.user(vec![Command::EditDimension { drawing, dimension: moved }]).unwrap();
    assert_ne!(rig.session.view().render_drawing(drawing).unwrap(), sheet);
    export(&rig, drawing, ExportFormat::Pdf, "out.pdf");
    assert_eq!(rig.kernel.calls(), 0);

    rig.user(vec![resize(&part, 25.0)]).unwrap();
    rig.kernel.reset_counts();
    rig.session.view().render_drawing(drawing).unwrap();
    assert_eq!(rig.kernel.calls(), 1);
}

#[test]
fn t_session_18_deleting_a_part_flags_the_views_that_show_it() {
    let rig = Rig::app();
    let part = rig.add_box("Base", [30.0, 20.0, 10.0]);
    let drawing = front_view(&rig, &part, 30.0);
    rig.user(vec![Command::DeletePart { part: part.part }]).unwrap();
    let sheet = rig.session.view().render_drawing(drawing).unwrap();
    let ViewOutcome::Failed { reason } = &sheet.views[0].outcome else { panic!("{:?}", sheet.views[0].outcome) };
    assert_eq!(reason, "the part was deleted");
}
