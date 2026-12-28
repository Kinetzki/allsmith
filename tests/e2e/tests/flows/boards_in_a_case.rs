//! Boards with real 3D shapes between real walls.

use std::{
    collections::BTreeSet,
    fs,
    path::Path,
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};

use allsmith_doc_model::{
    AssemblyId, BodyOperation, Command, DrawingId, DrawingView, FeatureKind, Instance, InstanceId, Member, ModelRef,
    PartId, PlaneRef, ShapeKind, ShapeRef, Sheet, Transform, ViewDirection, ViewId, ViewKind,
};
use allsmith_electronics_model::{
    Angle, Board, ComponentModel, Footprint, FootprintId, Length, Ratio, Side,
    testing::{Sample, large},
};
use allsmith_kernel_client::KernelClient;
use allsmith_kernel_proto::{Kernel, KernelError, KernelRequest, KernelResponse};
use allsmith_kicad_format::testing::kicad;
use allsmith_part_library::KicadShapes;
use allsmith_session::{
    Actor, ExportFormat, ExportRequest, ExportTarget, HostMode, Session, SessionEvent,
    testing::samples::{BoxPart, box_part, electronics, extrude, sketch},
};
use allsmith_sheet_model::ViewOutcome;
use serde_json::{Value, json};

use crate::support::{agent::Agent, *};

/// What someone who uses the program may have to wait for at most (Q8, A179).
const LONGEST_WAIT: Duration = Duration::from_secs(5);

/// From small to large, with straight and round pins, as they are on many boards.
const KICADS: [&str; 12] = [
    "Resistor_SMD.3dshapes/R_0603_1608Metric",
    "Capacitor_SMD.3dshapes/C_0805_2012Metric",
    "Package_TO_SOT_SMD.3dshapes/SOT-23",
    "Package_TO_SOT_THT.3dshapes/TO-92",
    "Diode_THT.3dshapes/D_DO-35_SOD27_P7.62mm_Horizontal",
    "Resistor_THT.3dshapes/R_Axial_DIN0207_L6.3mm_D2.5mm_P7.62mm_Horizontal",
    "Capacitor_THT.3dshapes/C_Disc_D4.7mm_W2.5mm_P5.00mm",
    "Capacitor_THT.3dshapes/CP_Radial_D10.0mm_P5.00mm",
    "LED_THT.3dshapes/LED_D5.0mm",
    "Package_DIP.3dshapes/DIP-8_W7.62mm",
    "Connector_PinHeader_2.54mm.3dshapes/PinHeader_1x02_P2.54mm_Vertical",
    "TerminalBlock_Altech.3dshapes/Altech_AK300_1x02_P5.00mm_45-Degree",
];

/// Gives the components these shapes in turn.
fn with_shapes(sample: &mut Sample, files: &[String]) {
    let chip = Footprint::clone(sample.footprint("R_0603"));
    let footprint = |file: &String| {
        let (offset, rotation, scale) = ([Length::ZERO; 3], [Angle::ZERO; 3], [Ratio::ONE; 3]);
        let model = ComponentModel { file: file.clone(), copy: None, offset, rotation, scale };
        let name = Path::new(file).file_stem().unwrap().to_str().unwrap().to_owned();
        Footprint { id: FootprintId::new(), name, source: None, models: vec![model], height: None, ..chip.clone() }
    };
    let footprints: Vec<_> = files.iter().map(|file| Arc::new(footprint(file))).collect();
    for (component, footprint) in sample.circuit.components.iter_mut().zip(footprints.iter().cycle()) {
        Arc::make_mut(component).footprint = Some(footprint.id);
    }
    sample.footprints.extend(footprints);
}

struct ShapeFiles {
    folder: tempfile::TempDir,
    names: Vec<String>,
}

/// As the real kernel writes them.
fn shape_files(parts: impl IntoIterator<Item = (String, BoxPart)>) -> ShapeFiles {
    let [workshop, folder] = [(); 2].map(|()| tempfile::tempdir().unwrap());
    let session = open(workshop.path(), HostMode::App);
    let names = parts.into_iter().map(|(name, part)| {
        let name = format!("{name}.step");
        user(&session, part.commands).unwrap();
        let request = ExportRequest {
            actor: Actor::User,
            target: ExportTarget::Model(ModelRef::Part(part.part)),
            format: ExportFormat::Step,
            path: folder.path().join(&name),
            overwrite: false,
            despite_problems: false,
        };
        session.export(request).unwrap();
        name
    });
    let names = names.collect();
    ShapeFiles { folder, names }
}

/// Blocks of 2 by 1 mm, each this many millimetres high.
fn blocks(heights: &[f64]) -> ShapeFiles {
    shape_files(heights.iter().map(|height| (format!("Block{height}"), box_part("Block", [2.0, 1.0, *height]))))
}

/// A step of 2 by 1 mm that is 1 mm high, with a post of half a millimetre at its left end that reaches 3 mm.
fn step_with_post() -> ShapeFiles {
    let mut step = box_part("Step", [2.0, 1.0, 1.0]);
    let outline = sketch(PlaneRef::Xy { offset: 0.0 }, 0.5, 1.0);
    let post = extrude(outline.id, 3.0, BodyOperation::Join { target: None });
    step.commands.extend([outline, post].map(|feature| Command::AddFeature { part: step.part, feature, after: None }));
    shape_files([("Step".to_owned(), step)])
}

fn kicad_files() -> Vec<String> {
    KICADS.map(|name| format!("{name}.step")).into()
}

struct Lamp {
    assembly: AssemblyId,
    cover: InstanceId,
    board: InstanceId,
}

/// Puts a board into an assembly, and a part this high above its lower side.
fn lamp(sample: &Sample, board: Board, cover: PartId, z: f64) -> (Lamp, Vec<Command>) {
    let lamp = Lamp { assembly: AssemblyId::new(), cover: InstanceId::new(), board: InstanceId::new() };
    let add = |id, member, translation| {
        let placement = Transform { translation, ..Transform::IDENTITY };
        let instance = Instance { id, name: String::new(), member, grounded: true, placement };
        Command::AddInstance { assembly: lamp.assembly, instance }
    };
    let on_board = add(lamp.board, Member::Board(board.id), [0.0; 3]);
    let mut commands = electronics(sample, board);
    commands.push(Command::AddAssembly { id: lamp.assembly, name: "Lamp".into() });
    commands.extend([on_board, add(lamp.cover, Member::Part(cover), [0.0, 0.0, z])]);
    (lamp, commands)
}

fn wait_until(what: &str, longest: Duration, is_done: impl Fn() -> bool) {
    let end = Instant::now() + longest;
    while !is_done() {
        assert!(Instant::now() < end, "{what} takes longer than {longest:?}");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn t_seam_37_plate_and_shapes_are_shown_and_measured() {
    let (folder, files) = (tempfile::tempdir().unwrap(), blocks(&[3.0]));
    let library = KicadShapes::from_folder(files.folder.path().to_owned());
    let session = open_with(folder.path(), HostMode::App, Arc::new(real_kernel()), library);
    let mut sample = Sample::new().with("R", &["R1", "R2"]);
    with_shapes(&mut sample, &files.names);
    let cover = box_part("Cover", [50.0, 30.0, 2.0]);
    user(&session, cover.commands.clone()).unwrap();
    let board = sample.board();
    let (id, at) = (board.id, [0, 1].map(|index| board.placements[index].at));
    // The blocks end 3 mm above the plate, which their shapes stand 0.05 mm away from.
    let (lamp, commands) = lamp(&sample, board, cover.part, 1.65 + 2.5);
    user(&session, commands).unwrap();

    let found = session.view().interference(lamp.assembly).unwrap();
    assert!(found.boxes.is_empty() && found.unknown_heights.is_empty(), "{found:?}");
    let hits: Vec<_> = found.overlaps.iter().map(|hit| hit.a_component.as_ref().unwrap().reference.as_str()).collect();
    assert_eq!(hits, ["R1", "R2"]);
    for hit in &found.overlaps {
        assert_eq!((hit.a, hit.b), (lamp.board, lamp.cover));
        assert_near(hit.volume, 2.0 * 1.0 * 0.5);
    }
    let plate = &session.view().topology(id).unwrap().bodies[0];
    assert_near(plate.volume, 50.0 * 30.0 * 1.6);
    let scene = session.view().assembly_scene(lamp.assembly).unwrap();
    assert_eq!(scene.len(), 4, "the plate, two components and the cover");
    let shown = &scene[1..3];
    assert!(Arc::ptr_eq(&shown[0].shape, &shown[1].shape), "the shape is held once");
    for (body, at) in shown.iter().zip(at) {
        assert!((body.transform[12] - at.mm()[0] as f32).abs() < 1e-3 && (body.transform[14] - 1.65).abs() < 1e-3);
        assert_eq!(body.shape.mesh().faces.len(), 6);
    }
}

#[test]
fn t_seam_71_an_exploded_view_shows_each_part_as_far_from_its_place_as_its_way_says() {
    let (folder, files) = (tempfile::tempdir().unwrap(), step_with_post());
    let library = KicadShapes::from_folder(files.folder.path().to_owned());
    let session = open_with(folder.path(), HostMode::App, Arc::new(real_kernel()), library);
    let mut sample = Sample::new().with("R", &["R1"]);
    with_shapes(&mut sample, &files.names);
    let board = sample.board();
    let [x, y] = board.placements[0].at.mm();
    // The cover hangs over the low end of the step, beside the post. A box around the step would reach into it.
    let (floor, cover) = (box_part("Floor", [60.0, 40.0, 2.0]), box_part("Cover", [1.0, 0.8, 0.5]));
    let [on_floor, on_board, on_cover] = [(); 3].map(|()| InstanceId::new());
    let (assembly, drawing) = (AssemblyId::new(), DrawingId::new());
    let put = |id, member, translation| {
        let placement = Transform { translation, ..Transform::IDENTITY };
        let instance = Instance { id, name: String::new(), member, grounded: id == on_floor, placement };
        Command::AddInstance { assembly, instance }
    };
    let (model, direction) = (ModelRef::Assembly(assembly), ViewDirection::Front);
    let kind = ViewKind::Base { model, direction, exploded: 0.5 };
    let view = DrawingView { id: ViewId::new(), name: String::new(), position: [200.0, 150.0], kind };
    let mut commands = [floor.commands.clone(), cover.commands.clone()].concat();
    let instances = [
        put(on_floor, floor.part.into(), [-5.0, -5.0, -2.0]),
        put(on_board, board.id.into(), [0.0; 3]),
        put(on_cover, cover.part.into(), [x + 0.8, y + 0.1, 2.85]),
    ];
    commands.extend(electronics(&sample, board));
    commands.push(Command::AddAssembly { id: assembly, name: "Lamp".into() });
    commands.extend(instances);
    commands.push(Command::AddDrawing { id: drawing, name: "Lamp".into(), sheet: Sheet::default() });
    commands.push(Command::AddView { drawing, view });
    user(&session, commands).unwrap();
    let is_loaded = || session.view().boxed_components(assembly).unwrap().is_empty();
    wait_until("loading the shape", Duration::from_secs(20), is_loaded);
    let step = &session.view().assembly_scene(assembly).unwrap()[2];
    assert!(step.shape.mesh().faces.len() > 6, "it is no box");

    let ways = session.view().ways_apart(assembly).unwrap();
    for (instance, expected) in [(on_floor, 0.0), (on_board, 3.0), (on_cover, 7.8)] {
        assert!((ways[&instance][2] - expected).abs() < 0.12, "clear of the box around the step: {ways:?}");
    }
    let sheet = session.view().render_drawing(drawing).unwrap();
    let ViewOutcome::Drawn { model_origin: [left, low], placements, visible, .. } = &sheet.views[0].outcome else {
        panic!("{sheet:?}")
    };
    let pdf = ExportRequest {
        actor: Actor::User,
        target: ExportTarget::Drawing(drawing),
        format: ExportFormat::Pdf,
        path: folder.path().join("lamp.pdf"),
        overwrite: false,
        despite_problems: false,
    };
    let page = pdf_reader::read(&fs::read(session.export(pdf).unwrap().path).unwrap());
    let printed: Vec<_> = page.strokes.into_iter().map(|stroke| stroke.points).collect();
    // The lower edge of each part and the upper one of the box, as they lie in the assembly.
    for (instance, from, to, height) in [
        (on_floor, -5.0, 55.0, -2.0),
        (on_board, 0.0, 50.0, 0.0),
        (on_board, x, x + 2.0, 4.65),
        (on_cover, x + 0.8, x + 1.8, 2.85),
    ] {
        let gone = ways[&instance][2] * 0.5;
        let at = |gone: f64| [from, to].map(|across| [left + across, low + height + gone]);
        assert!(has_line(visible, at(gone)) && has_line(&printed, at(gone)), "{height}, gone {gone}: {visible:?}");
        assert!(gone == 0.0 || !has_line(&printed, at(0.0)), "nothing is left at {height}");
        let place = placements[&instance].translation[2];
        let before = session.snapshot().assemblies[&assembly].placements[&instance].translation[2];
        assert_near(place, before + gone);
    }
}

#[test]
fn t_seam_91_shapes_appear_on_a_board_that_stands_in_no_assembly() {
    let (folder, files) = (tempfile::tempdir().unwrap(), blocks(&[3.0, 5.0]));
    let library = KicadShapes::from_folder(files.folder.path().to_owned());
    let session = open_with(folder.path(), HostMode::App, Arc::new(real_kernel()), library);
    let mut sample = Sample::new().with("R", &["R1", "R2"]);
    with_shapes(&mut sample, &files.names);
    let mut board = sample.board();
    Arc::make_mut(&mut board.placements[1]).side = Side::Back;
    let (id, at) = (board.id, [0, 1].map(|index| board.placements[index].at.mm()));
    user(&session, electronics(&sample, board)).unwrap();

    let components = || session.view().board_scene(id).unwrap().unwrap().split_off(1);
    let heights = || components().iter().map(|body| height(&body.shape.mesh().positions)).collect::<Vec<_>>();
    assert_eq!(heights(), [1.0, 1.0], "a box stands in for each component until its shape is there");
    wait_until("loading the shapes", Duration::from_secs(20), || heights() == [3.0, 5.0]);
    for ((body, [x, y]), z) in components().iter().zip(at).zip([1.65, -0.05]) {
        let place = [12, 13, 14].map(|index| body.transform[index]);
        let is_there = place.iter().zip([x, y, z]).all(|(is, should)| (is - should as f32).abs() < 1e-3);
        assert!(is_there, "{place:?} should be {:?}", [x, y, z]);
        assert!((body.transform[10] - z.signum() as f32).abs() < 1e-3, "what lies on the back points down");
    }
}

/// Of a shape before it is turned to its place on the board.
fn height(positions: &[f32]) -> f32 {
    let heights = || positions.as_chunks::<3>().0.iter().map(|at| at[2]);
    heights().fold(f32::MIN, f32::max) - heights().fold(f32::MAX, f32::min)
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_session_30_t_solid_05_a_large_board_can_be_used_before_its_shapes_are_there() {
    let folder = tempfile::tempdir().unwrap();
    // Any place without shapes will do for making the project.
    let nowhere = KicadShapes::from_folder(folder.path().join("nowhere"));
    let mut sample = large::circuit();
    let files = numbered_copies(60);
    with_shapes(&mut sample, &files.names);
    let cover = box_part("Cover", [140.0, 100.0, 2.0]);
    let board = large::board(&sample);
    let (lamp, commands) = lamp(&sample, board, cover.part, 40.0);
    {
        let session = open_with(folder.path(), HostMode::App, Arc::new(real_kernel()), nowhere);
        user(&session, cover.commands.clone()).unwrap();
        user(&session, commands).unwrap();
        session.save().unwrap();
    }

    let library = KicadShapes::from_folder(files.folder.path().to_owned());
    let start = Instant::now();
    let session = open_with(folder.path(), HostMode::App, Arc::new(real_kernel()), library);
    let scene = session.view().assembly_scene(lamp.assembly).unwrap();
    assert_eq!(scene.len(), 302, "the cover, the plate and a body for each component");
    let (loaded, loadings) = mpsc::channel();
    session.subscribe(Box::new(move |event| {
        if let SessionEvent::ShapesLoaded { .. } = event {
            let _ = loaded.send(Instant::now());
        }
    }));
    user(&session, vec![resize(&cover, 3.0)]).unwrap();
    let usable = start.elapsed();
    println!("opened, shown and edited after {usable:?}");
    assert!(usable < LONGEST_WAIT, "it takes {usable:?}");

    let boxes = || session.view().boxed_components(lamp.assembly).unwrap().len();
    let first = loadings.recv_timeout(Duration::from_secs(20)).expect("the shapes follow");
    let left = boxes();
    assert!((1..300).contains(&left), "{left} boxes are left after the first shape");
    for height in [4.0, 5.0, 6.0] {
        let start = Instant::now();
        user(&session, vec![resize(&cover, height)]).unwrap();
        assert!(start.elapsed() < LONGEST_WAIT, "an edit waits for one shape at most, not for {:?}", start.elapsed());
    }
    loadings.recv_timeout(Duration::from_secs(20)).expect("loading goes on after an edit");
    println!("{} boxes are left {:?} after the first shape", boxes(), first.elapsed());
}

const FIRST_LINE: &str = "ISO-10303-21;";

/// So many different files with KiCad's shapes.
fn numbered_copies(count: usize) -> ShapeFiles {
    let installed = kicad().join("share/kicad/3dmodels");
    let folder = tempfile::tempdir().unwrap();
    let originals =
        kicad_files().into_iter().map(|file| fs::read_to_string(installed.join(file)).unwrap()).collect::<Vec<_>>();
    let names = (0..count).map(|number| {
        let name = format!("Shape{number}.step");
        // A comment of its own makes each of them another file.
        let text =
            originals[number % originals.len()].replacen(FIRST_LINE, &format!("{FIRST_LINE}\n/* {number} */"), 1);
        fs::write(folder.path().join(&name), text).unwrap();
        name
    });
    let names = names.collect();
    ShapeFiles { folder, names }
}

/// Remembers how long each comparison took.
struct Timed {
    kernel: KernelClient,
    comparisons: Mutex<Vec<Duration>>,
}

impl Kernel for Timed {
    fn call(&self, request: KernelRequest) -> Result<KernelResponse, KernelError> {
        let is_comparison = matches!(request, KernelRequest::Interference { .. });
        let start = Instant::now();
        let answer = self.kernel.call(request);
        if is_comparison {
            self.comparisons.lock().unwrap().push(start.elapsed());
        }
        answer
    }
}

/// A hood of 3 mm with room for what sticks out of a board of 130 by 90 mm.
fn hood(session: &Session, height: f64) -> BoxPart {
    let hood = box_part("Hood", [170.0, 130.0, height]);
    user(session, hood.commands.clone()).unwrap();
    let below = ShapeRef { kind: ShapeKind::Face, name: format!("{}/cap/start", hood.extrude), neighbors: vec![] };
    let hollow = FeatureKind::Shell { openings: vec![below], thickness: 3.0 };
    user(session, vec![add(hood.part, hollow).1]).unwrap();
    hood
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_session_34_a_case_around_300_components_is_compared_in_portions() {
    let folder = tempfile::tempdir().unwrap();
    let kernel = Arc::new(Timed { kernel: real_kernel(), comparisons: Mutex::default() });
    let library = KicadShapes::from_folder(kicad().join("share/kicad/3dmodels"));
    let session = open_with(folder.path(), HostMode::App, kernel.clone(), library);
    let hood = hood(&session, 14.0);
    let post = box_part("Post", [5.0, 5.0, 5.0]);
    user(&session, post.commands.clone()).unwrap();
    let mut sample = large::circuit();
    with_shapes(&mut sample, &kicad_files());
    let mut board = large::board(&sample);
    board.tracks.clear();
    // Its ceiling is 9.4 mm above the plate.
    let (lamp, commands) = lamp(&sample, board, hood.part, 0.0);
    user(&session, commands).unwrap();
    let shift = Transform { translation: [-20.0, -20.0, 0.0], ..Transform::IDENTITY };
    let (assembly, instance) = (lamp.assembly, lamp.cover);
    user(&session, vec![Command::PlaceInstance { assembly, instance, placement: shift, grounded: true }]).unwrap();
    wait_until("loading the shapes", Duration::from_secs(120), || {
        session.view().boxed_components(lamp.assembly).unwrap().is_empty()
    });

    let (report, edits) = thread::scope(|scope| {
        let comparison = scope.spawn(|| session.view().interference(lamp.assembly).unwrap());
        let mut edits = Vec::new();
        for height in (1..).map(|step| 5.0 + f64::from(step)) {
            thread::sleep(Duration::from_millis(500));
            if comparison.is_finished() {
                break;
            }
            let start = Instant::now();
            user(&session, vec![resize(&post, height)]).unwrap();
            edits.push(start.elapsed());
        }
        (comparison.join().unwrap(), edits)
    });
    let portions = kernel.comparisons.lock().unwrap().clone();
    println!("portions: {portions:?}\nedits meanwhile: {edits:?}");
    assert!(portions.len() > 1, "one portion only");
    assert!(portions.iter().chain(&edits).all(|time| *time < LONGEST_WAIT), "{portions:?} {edits:?}");
    assert!(!edits.is_empty(), "nothing was edited meanwhile");

    let snapshot = session.snapshot();
    let circuit = &snapshot.project.circuits[0];
    let hits: BTreeSet<&str> = report
        .overlaps
        .iter()
        .map(|hit| {
            assert_eq!((hit.a, hit.b), (lamp.board, lamp.cover));
            let reference = &hit.a_component.as_ref().unwrap().reference;
            let component = circuit.by_reference(reference).unwrap();
            let footprint = snapshot.project.footprints.iter().find(|own| Some(own.id) == component.footprint).unwrap();
            footprint.name.as_str()
        })
        .collect();
    println!("too high: {hits:?}");
    assert!(hits.contains("CP_Radial_D10.0mm_P5.00mm"), "{hits:?}");
    assert!(!hits.contains("R_0603_1608Metric") && !hits.contains("DIP-8_W7.62mm"), "{hits:?}");
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_e2e_09_a_kicad_board_hits_the_lid_of_its_case() {
    let folder = tempfile::tempdir().unwrap();
    let demo = kicad().join("share/kicad/demos/ecc83");
    let copy = folder.path().join("vendor");
    fs::create_dir(&copy).unwrap();
    for name in ["ecc83-pp.kicad_pro", "ecc83-pp.kicad_sch", "ecc83-pp.kicad_pcb"] {
        fs::copy(demo.join(name), copy.join(name)).unwrap();
    }
    let mut agent = Agent::start(folder.path());
    let opened = agent.change("import_kicad", json!({ "path": "vendor/ecc83-pp.kicad_pro" }));
    let board = &opened["board"];
    let assembly = agent.change("add_assembly", json!({ "name": "Amplifier" }))["assembly"].clone();
    let put_in = |agent: &mut Agent, instance: Value| {
        let edits = json!([{ "type": "add_instance", "instance": instance }]);
        agent.change("edit_assembly", json!({ "assembly": assembly, "edits": edits }))["ids"]["new"].clone()
    };
    let on_board = put_in(&mut agent, json!({ "id": "new", "board": board, "grounded": true }));
    let plate = agent.read("get_topology", json!({ "board": board, "limit": 1 }))["bodies"][0].clone();
    let corner = |name: &str, axis: usize| plate[name][axis].as_f64().unwrap();
    let size = [0, 1].map(|axis| corner("bounds_max", axis) - corner("bounds_min", axis));
    assert!((size[0] - 52.07).abs() < 0.2 && (size[1] - 46.355).abs() < 0.2, "{size:?}");

    let lid = agent.change("add_part", json!({ "name": "Lid" }))["part"].clone();
    let outline = json!([{ "type": "rectangle", "label": "base", "min": [0, 0], "max": size }]);
    let sketch = json!({ "part": lid, "plane": { "type": "xy" }, "shapes": outline });
    let sketch = agent.change("add_sketch", sketch)["sketch"].clone();
    let extrude = json!({ "type": "extrude", "sketch": sketch, "distance": 2 });
    agent.change("add_feature", json!({ "part": lid, "kind": extrude }));

    let above = json!({
        "translation": [corner("bounds_min", 0), corner("bounds_min", 1), 9],
        "rotation": [0, 0, 0, 1],
    });
    let lid = put_in(&mut agent, json!({ "id": "new", "part": lid, "grounded": true, "placement": above }));
    let hits = |checked: &Value| -> BTreeSet<String> {
        let overlaps = checked["overlaps"].as_array().unwrap().iter();
        let named = overlaps.map(|hit| {
            assert_eq!((&hit["a"], &hit["b"]), (&on_board, &lid), "{hit}");
            assert!(hit["volume"].as_f64().unwrap() > 0.0);
            hit["a_component"].as_str().unwrap().to_owned()
        });
        named.collect()
    };
    let checked = agent.read("check_interference", json!({ "assembly": assembly }));
    let found = hits(&checked);
    assert!(["C1", "P1", "P2", "P3", "P4"].iter().all(|high| found.contains(*high)), "{checked}");
    assert!(["R1", "R2", "R3", "R4"].iter().all(|low| !found.contains(*low)), "{checked}");
    // Only a VRML picture belongs to the valve, and that cannot be compared.
    let unknown = checked["unknown_heights"].as_array().unwrap().iter();
    let unknown: Vec<_> = unknown.flat_map(|group| group["components"].as_array().unwrap()).collect();
    assert_eq!(unknown, ["U1"], "{checked}");

    let edits = json!([{ "type": "set_height", "component": "U1", "height": 45 }]);
    agent.change("edit_board", json!({ "board": board, "edits": edits }));
    let checked = agent.read("check_interference", json!({ "assembly": assembly }));
    assert!(hits(&checked).contains("U1"), "{checked}");
    assert_eq!(checked["unknown_heights"], json!([]));
    agent.client.finish();
}
