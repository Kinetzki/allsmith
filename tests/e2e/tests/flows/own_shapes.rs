//! 3D shapes that somebody brings along, from their files to the board.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use allsmith_doc_model::{
    BoardId, BodyOperation, Command, EntityId, ExtrudeDirection, Feature, FeatureId, FeatureKind, ModelRef, PartId,
    PlaneRef, Point2, Sketch, SketchEntity, SketchGeometry,
};
use allsmith_electronics_model::{
    Angle, Footprint, Frame, Layer, LayerDrawing, LayerSet, Length, Pad, PadKind, PadRules, PadShape, Point, Shape,
    Side, Size,
    testing::{Sample, header},
};
use allsmith_part_library::KicadShapes;
use allsmith_session::{
    Actor, ExportFormat, ExportRequest, ExportTarget, HostMode, Session, ShapeRequest,
    testing::samples::{electronics, rectangle},
};
use serde_json::json;

use crate::support::{agent::Agent, divider::placed_divider, *};

/// From the middle of the switch, in micrometres. The third pin tells its sides apart.
const PINS: [[i64; 2]; 3] = [[-5_000, -5_000], [5_000, -5_000], [-3_000, 5_000]];
const PIN_RADIUS: f64 = 0.5;
const PIN_LENGTH: f64 = 3.0;
const SIDE: f64 = 14.0;
const HEIGHT: f64 = 11.6;
/// The upper side of a board of 1.6 mm, which parts stand 0.05 mm away from.
const TOP: f64 = 1.65;

/// Lies on its side with a corner of its block at the origin, as other programs may hold it.
fn switch(folder: &Path) -> PathBuf {
    let workshop = folder.join("workshop");
    fs::create_dir(&workshop).unwrap();
    let session = open(&workshop, HostMode::App);
    let (part, plane) = (PartId::new(), PlaneRef::Xz { offset: 0.0 });
    let entity = |geometry| SketchEntity { id: EntityId::new(), construction: false, geometry };
    let pins = PINS.iter().flat_map(|pin| {
        let at: Point2 = pin.map(|place| place as f64 / 1e3 + SIDE / 2.0);
        let center = entity(SketchGeometry::Point { at });
        let circle = entity(SketchGeometry::Circle { center: center.id, radius: PIN_RADIUS });
        [center, circle]
    });
    let pins = Sketch { plane: plane.clone(), entities: pins.collect(), constraints: Vec::new() };
    let mut commands = vec![Command::AddPart { id: part, name: "Switch".into() }];
    for (sketch, distance, direction, operation) in [
        (rectangle(plane, SIDE, SIDE), HEIGHT, ExtrudeDirection::Normal, BodyOperation::NewBody),
        (pins, PIN_LENGTH, ExtrudeDirection::Reverse, BodyOperation::Join { target: None }),
    ] {
        let id = FeatureId::new();
        let extrude = FeatureKind::Extrude { sketch: id, distance, direction, operation };
        for (id, kind) in [(id, FeatureKind::Sketch { sketch }), (FeatureId::new(), extrude)] {
            let feature = Feature { id, name: String::new(), kind };
            commands.push(Command::AddFeature { part, feature, after: None });
        }
    }
    user(&session, commands).unwrap();
    let request = ExportRequest {
        actor: Actor::User,
        target: ExportTarget::Model(ModelRef::Part(part)),
        format: ExportFormat::Step,
        path: folder.join("switch.step"),
        overwrite: false,
        despite_problems: false,
    };
    session.export(request).unwrap().path
}

fn footprint() -> Footprint {
    let pad = |(number, [x, y]): (&str, [i64; 2])| Pad {
        number: number.into(),
        kind: PadKind::Through,
        at: Point::um(x, y),
        angle: Angle::ZERO,
        shape: PadShape::Circle { diameter: Length::from_um(2_500) },
        offset: Point::ORIGIN,
        hole: Some(Size::square(Length::from_um(1_500))),
        layers: LayerSet::from_names(["*.Cu", "*.Mask"]).unwrap(),
        rules: PadRules::default(),
    };
    let shape = Shape::Rectangle { from: Point::um(-7_000, -7_000), to: Point::um(7_000, 7_000) };
    let body = LayerDrawing { layer: Layer::Body(Side::Front), shape, width: Length::from_um(100), filled: false };
    let pads = ["1", "2", "3"].into_iter().zip(PINS).map(pad).collect();
    Footprint { pads, drawings: vec![body], ..header("Switch") }
}

/// Of the only component on a board, in millimetres on it.
fn corners_on(session: &Session, board: BoardId) -> Vec<[f64; 3]> {
    let scene = session.view().board_scene(board).unwrap().unwrap();
    let [_plate, component] = &scene[..] else { panic!("{} bodies", scene.len()) };
    let place = |corner: &[f32; 3]| {
        let [x, y, z] = corner.map(f64::from);
        [0, 1, 2].map(|row| {
            let [along_x, along_y, along_z, start] =
                [0, 4, 8, 12].map(|column| f64::from(component.transform[column + row]));
            along_x * x + along_y * y + along_z * z + start
        })
    };
    component.shape.mesh().positions.as_chunks::<3>().0.iter().map(place).collect()
}

/// The lowest and the highest one.
fn heights<'c>(corners: impl IntoIterator<Item = &'c [f64; 3]>) -> [f64; 2] {
    let around = |[low, high]: [f64; 2], corner: &[f64; 3]| [low.min(corner[2]), high.max(corner[2])];
    corners.into_iter().fold([f64::INFINITY, f64::NEG_INFINITY], around)
}

#[test]
fn t_seam_97_a_switch_from_a_file_stands_on_the_board_with_its_pins_in_the_holes() {
    let folder = tempfile::tempdir().unwrap();
    let (file, project) = (switch(folder.path()), folder.path().join("project"));
    fs::create_dir(&project).unwrap();
    let open = || {
        let nowhere = KicadShapes::from_folder(folder.path().join("nowhere"));
        open_with(&project, HostMode::App, Arc::new(real_kernel()), nowhere)
    };
    let mut sample = Sample::new().with("R", &["S1"]);
    let footprint = footprint();
    let id = footprint.id;
    sample.footprints.push(Arc::new(footprint));
    Arc::make_mut(&mut sample.circuit.components[0]).footprint = Some(id);
    let mut board = sample.board();
    Arc::make_mut(&mut board.placements[0]).angle = Angle::from_degrees(30);
    let (place, board_id) = (Arc::clone(&board.placements[0]), board.id);
    let session = open();
    user(&session, electronics(&sample, board)).unwrap();
    let [_, simple] = heights(&corners_on(&session, board_id));
    assert!(simple < 5.0, "nobody knows how high it is");

    let request = ShapeRequest {
        actor: Actor::User,
        base_revision: None,
        footprint: id,
        path: file.clone(),
        source: "made for this test".into(),
        license: String::new(),
    };
    let added = session.add_shape(request).unwrap();
    assert_eq!((added.index, added.places.len()), (0, 6));
    let shown = corners_on(&session, board_id);
    let frame = Frame::new(place.at, place.angle);
    let holes = PINS.map(|[x, y]| frame.point(Point::um(x, y)).mm());
    let is_in = |hole: &[f64; 2], [x, y, _]: &[f64; 3]| (x - hole[0]).hypot(y - hole[1]) < PIN_RADIUS + 0.01;
    let is_near = |value: f64, expected: f64| (value - expected).abs() < 1e-3;
    for hole in &holes {
        let [end, _] = heights(shown.iter().filter(|corner| is_in(hole, corner)));
        assert!(is_near(end, TOP - PIN_LENGTH), "the pin at {hole:?} ends at {end}");
    }
    let [low, high] = heights(shown.iter().filter(|corner| !holes.iter().any(|hole| is_in(hole, corner))));
    assert!(is_near(low, TOP) && is_near(high, TOP + HEIGHT), "the block goes from {low} to {high}");

    session.save().unwrap();
    drop(session);
    fs::remove_file(file).unwrap();
    let session = open();
    wait_until("loading the project's copy", Duration::from_secs(20), || corners_on(&session, board_id) == shown);
}

#[test]
#[ignore = "slow"]
fn t_e2e_56_an_agent_adds_a_shape_from_a_file_turns_it_and_sees_it() {
    let folder = tempfile::tempdir().unwrap();
    let mut agent = Agent::start(folder.path());
    let part = agent.change("add_part", json!({ "name": "Block" }))["part"].clone();
    let outline = json!([{ "type": "rectangle", "label": "base", "min": [0, 0], "max": [1.6, 0.8] }]);
    let sketch = json!({ "part": part, "plane": { "type": "xy" }, "shapes": outline });
    let sketch = agent.change("add_sketch", sketch)["sketch"].clone();
    let kind = json!({ "type": "extrude", "sketch": sketch, "distance": 6 });
    agent.change("add_feature", json!({ "part": part, "kind": kind }));
    let item = json!({ "type": "part", "id": part });
    agent.read("export_file", json!({ "item": item, "format": "step", "path": "vendor/block.step" }));
    let (_, board) = placed_divider(&mut agent);
    let look = |agent: &mut Agent| agent.view(json!({ "model": { "type": "board", "id": board } }));

    let before = look(&mut agent);
    let footprint = "Resistor_SMD:R_0603_1608Metric";
    let added = agent.change("add_shape", json!({ "footprint": footprint, "path": "vendor/block.step" }));
    let standing = look(&mut agent);
    let turned = agent.change("turn_shape", json!({ "footprint": footprint, "shape": added["shape"], "about": "x" }));
    let lying = look(&mut agent);
    assert!(before != standing && standing != lying && lying != before, "it cannot be seen");
    agent.client.finish();

    fs::remove_file(folder.path().join("vendor/block.step")).unwrap();
    let mut agent = Agent::start(folder.path());
    assert!(look(&mut agent) == lying, "the project was not saved with a copy of the file");
    agent.client.finish();
    let session = open(folder.path(), HostMode::App);
    let shape = session.snapshot().project.footprints[0].models.last().unwrap().place();
    assert_eq!(json!(shape), turned["place"]);
}
