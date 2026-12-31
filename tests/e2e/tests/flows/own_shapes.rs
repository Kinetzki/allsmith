//! 3D shapes that somebody brings along, from their files to the board.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use allsmith_doc_model::{
    BoardId, BodyOperation, Command, ExtrudeDirection, Feature, FeatureId, FeatureKind, ModelRef, PartId, PlaneRef,
    Point2, Sketch, SketchEntity, SketchGeometry,
};
use allsmith_electronics_model::{
    Angle, BoardOutline, ComponentModel, Footprint, FootprintId, Frame, Layer, LayerDrawing, LayerSet, Length,
    LibraryRef, Pad, PadKind, PadRules, PadShape, Point, Shape, Side, Size,
    testing::{Sample, header},
};
use allsmith_kicad_format::testing::kicad;
use allsmith_part_library::KicadShapes;
use allsmith_session::{
    Actor, ExportFormat, ExportRequest, ExportTarget, HostMode, PartSource, Session, ShapeRequest, SimilarRequest,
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

/// Chips that KiCad has no shape for, and whether that of a similar one stands in by itself. The last two are on the
/// boards of a racing drone.
const SIMILAR: [(&str, bool); 5] = [
    ("Package_SO:TSSOP-16-1EP_4.4x5mm_P0.65mm_EP3x3mm", true),
    ("Package_DFN_QFN:VQFN-48-1EP_7x7mm_P0.5mm_EP2.6x2.6mm_ThermalVias", true),
    ("Package_SON:WSON-8-1EP_3x3mm_P0.5mm_EP1.2x2mm", true),
    ("Package_DFN_QFN:HVQFN-24-1EP_4x4mm_P0.5mm_EP2.5x2.5mm_ThermalVias", false),
    ("Package_SON:VSON-8-1EP_3x3mm_P0.65mm_EP1.65x2.4mm", false),
];

/// Lies on its side with a corner of its block at the origin, as other programs may hold it.
fn switch(folder: &Path) -> PathBuf {
    let workshop = folder.join("workshop");
    fs::create_dir(&workshop).unwrap();
    let session = open(&workshop, HostMode::App);
    let (part, plane) = (PartId::new(), PlaneRef::Xz { offset: 0.0 });
    let entity = SketchEntity::new;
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
        let extrude =
            FeatureKind::Extrude { sketch: id, distance, direction, until: None, other_side: None, operation };
        for (id, kind) in [(id, FeatureKind::Sketch { sketch }), (FeatureId::new(), extrude)] {
            let feature = Feature { id, ..Feature::new(kind) };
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

fn request(footprint: FootprintId, path: PathBuf) -> ShapeRequest {
    ShapeRequest {
        actor: Actor::User,
        base_revision: None,
        footprint,
        path,
        source: "made for this test".into(),
        license: String::new(),
    }
}

/// Of the only component on a board, in millimetres on it.
fn corners_on(session: &Session, board: BoardId) -> Vec<[f64; 3]> {
    let scene = session.view().board_scene(board).unwrap().unwrap();
    let [_plate, component] = &scene[..] else { panic!("{} bodies", scene.len()) };
    corners(&component.transform, &component.shape.mesh().positions)
}

fn corners(transform: &[f32; 16], positions: &[f32]) -> Vec<[f64; 3]> {
    let place = |corner: &[f32; 3]| {
        let [x, y, z] = corner.map(f64::from);
        [0, 1, 2].map(|row| {
            let [along_x, along_y, along_z, start] = [0, 4, 8, 12].map(|column| f64::from(transform[column + row]));
            along_x * x + along_y * y + along_z * z + start
        })
    };
    positions.as_chunks::<3>().0.iter().map(place).collect()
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

    let added = session.add_shape(request(id, file.clone())).unwrap();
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

/// The lowest and the highest corner of a box around something.
type Bounds = [[f64; 3]; 2];

fn around(parts: impl IntoIterator<Item = Bounds>) -> Bounds {
    let nothing = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    parts.into_iter().fold(nothing, |[low, high], [from, to]| {
        let pick = |pick: fn(f64, f64) -> f64, a: [f64; 3], b: [f64; 3]| [0, 1, 2].map(|axis| pick(a[axis], b[axis]));
        [pick(f64::min, low, from), pick(f64::max, high, to)]
    })
}

/// Seen from the lowest corner of the plate, because KiCad counts from a corner of the sheet.
fn seen_from(plate: Bounds, bounds: Bounds) -> Bounds {
    bounds.map(|corner| [0, 1, 2].map(|axis| corner[axis] - plate[0][axis]))
}

/// The solids that KiCad's command line makes of a board.
fn solids_of_kicad(board: &Path, workshop: &Path) -> Vec<Bounds> {
    let step = board.with_extension("step");
    let mut export = std::process::Command::new(kicad().join("bin/kicad-cli.exe"));
    let done = export.args(["pcb", "export", "step", "--output"]).args([&step, board]).output().unwrap();
    let said = [done.stdout, done.stderr].map(|said| String::from_utf8_lossy(&said).into_owned()).concat();
    assert!(done.status.success() && !said.contains("Could not") && !said.contains("not found"), "{said}");
    let session = open(workshop, HostMode::App);
    session.import_step(Actor::User, None, &step, None).unwrap();
    let part = session.snapshot().project.parts[0].id;
    session.view().topology(part).unwrap().bodies.iter().map(|body| [body.bounds_min, body.bounds_max]).collect()
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_seam_99_chips_without_a_shape_get_that_of_a_similar_one_the_right_way_round() {
    let folder = tempfile::tempdir().unwrap();
    let shapes = KicadShapes::from_folder(kicad().join("share/kicad/3dmodels"));
    let session = open_with(folder.path(), HostMode::App, Arc::new(real_kernel()), shapes);
    let read = |name: &LibraryRef| session.view().electronic_parts().footprint(name).unwrap();
    for (name, is_by_itself) in SIMILAR {
        let footprint = read(&name.parse().unwrap());
        let id = footprint.id;
        assert!(!footprint.models.is_empty(), "{name} names one that KiCad does not have");
        user(&session, vec![Command::AddFootprint { footprint: Arc::new(footprint) }]).unwrap();
        let best = session.view().similar_shapes(&[id]).unwrap().remove(&id).unwrap().remove(0);
        assert_eq!(best.has_same_body, is_by_itself, "{name}");
        if !is_by_itself {
            let (actor, like) = (Actor::User, Some(best.name.clone()));
            let request = SimilarRequest { actor, base_revision: None, footprints: vec![id], like };
            session.use_similar(request).unwrap();
        }
        let project = session.snapshot().project.clone();
        let own = project.catalog().footprint(id).unwrap();
        let [shape] = &own.models[..] else { panic!("{name} has {} shapes", own.models.len()) };
        assert_eq!((&shape.file, shape.place(), shape.copy.is_some()), (&best.shape.file, best.shape.place(), true));
        let height = session.view().similar_height(id, &best.name).unwrap();
        assert!((0.3..4.0).contains(&height.mm()), "{name} is {} mm high", height.mm());

        let (sin, cos) = (-shape.rotation[2].degrees()).to_radians().sin_cos();
        let [right, up, _] = shape.offset.map(|along| along.mm());
        let theirs = read(&best.name);
        for number in ["1", "2"] {
            let of = |footprint: &Footprint| footprint.pads.iter().find(|pad| pad.number == number).unwrap().at.mm();
            let ([x, y], [to_x, to_y]) = (of(&theirs), of(own));
            let off = [cos * x - sin * y + right - to_x, sin * x + cos * y + up - to_y];
            assert!(off.iter().all(|off| off.abs() < 0.6), "pad {number} of {name} is {off:?} mm off");
        }
    }
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_seam_100_kicad_finds_every_shape_and_puts_it_where_it_stands_here() {
    let folder = tempfile::tempdir().unwrap();
    let file = switch(folder.path());
    let [project, again] = ["project", "again"].map(|name| folder.path().join(name));
    for folder in [&project, &again] {
        fs::create_dir(folder).unwrap();
    }
    let mut sample = Sample::new().with("R", &["S1", "S2", "R1"]);
    let footprint = footprint();
    let id = footprint.id;
    let resistor = sample.circuit.components[2].footprint;
    let resistor = sample.footprints.iter_mut().find(|known| Some(known.id) == resistor).unwrap();
    Arc::make_mut(resistor).models = vec![ComponentModel::new("Resistor_SMD.3dshapes/R_0603_1608Metric.step")];
    sample.footprints.push(Arc::new(footprint));
    for component in &mut sample.circuit.components[..2] {
        Arc::make_mut(component).footprint = Some(id);
    }
    let mut board = sample.board();
    let outline = Shape::Rectangle { from: Point::ORIGIN, to: Point::um(70_000, 30_000) };
    board.outline = BoardOutline::Own { shapes: vec![outline] };
    let places = [(14_000, 30, Side::Front), (40_000, 120, Side::Back), (60_000, 45, Side::Front)];
    for (placement, (x, degrees, side)) in board.placements.iter_mut().zip(places) {
        let placement = Arc::make_mut(placement);
        (placement.at, placement.angle, placement.side) = (Point::um(x, 15_000), Angle::from_degrees(degrees), side);
    }
    let board_id = board.id;
    let kicads = KicadShapes::from_folder(kicad().join("share/kicad/3dmodels"));
    let session = open_with(&project, HostMode::App, Arc::new(real_kernel()), kicads);
    user(&session, electronics(&sample, board)).unwrap();
    session.add_shape(request(id, file)).unwrap();
    let is_shown = || session.view().boxes_on_board(board_id).unwrap().is_empty();
    wait_until("loading the shapes", Duration::from_secs(20), is_shown);
    let scene = session.view().board_scene(board_id).unwrap().unwrap();
    let corners = scene.iter().map(|body| corners(&body.transform, &body.shape.mesh().positions));
    let ours: Vec<Bounds> = corners.map(|corners| around(corners.into_iter().map(|corner| [corner; 2]))).collect();
    let [our_plate, components @ ..] = &ours[..] else { panic!("nothing is shown") };
    assert_eq!(components.len(), 3);

    let saved = session.export(ExportRequest {
        actor: Actor::User,
        target: ExportTarget::Board(board_id),
        format: ExportFormat::Kicad,
        path: folder.path().join("Switches"),
        overwrite: false,
        despite_problems: false,
    });
    let saved = saved.unwrap();
    assert!(!saved.left_out.iter().any(|lost| lost.what.contains("3D")), "{:?}", saved.left_out);
    let mut solids = solids_of_kicad(&saved.path.join("Switches.kicad_pcb"), &again);
    let width = |[low, high]: &Bounds| high[0] - low[0];
    solids.sort_by(|a, b| width(b).total_cmp(&width(a)));
    let mut their_plate = solids.remove(0);
    // It is only the core, without copper of 0.035 mm and mask of 0.01 mm on each side.
    their_plate[0][2] -= 0.045;
    for component in components {
        let ours = seen_from(*our_plate, *component);
        let is_inside = |[low, high]: &Bounds| {
            [0, 1].iter().all(|axis| (ours[0][*axis]..ours[1][*axis]).contains(&low[*axis].midpoint(high[*axis])))
        };
        let theirs = around(solids.iter().map(|solid| seen_from(their_plate, *solid)).filter(is_inside));
        let pairs = ours.as_flattened().iter().zip(theirs.as_flattened());
        assert!(pairs.clone().all(|(ours, theirs)| (ours - theirs).abs() < 0.02), "{ours:?} in KiCad: {theirs:?}");
    }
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
