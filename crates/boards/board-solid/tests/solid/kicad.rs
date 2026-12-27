//! T-SOLID-02: components stand where KiCad's own STEP export puts them.

use std::{convert::Infallible, fs, process::Command, sync::Arc};

use allsmith_board_solid::BoardSolid;
use allsmith_doc_model::{Feature, FeatureId, FeatureKind, Point3, Transform};
use allsmith_electronics_model::{ComponentModel, LooseFootprint};
use allsmith_electronics_state::{FootprintOwner, PlacedFootprint};
use allsmith_kernel_proto::{BodyTopology, Kernel, KernelRequest, PlacedState, StateId, SurfaceKind};
use allsmith_kicad_format::{
    KicadProject, read_project,
    testing::{kicad, no_models},
};
use allsmith_sketch_outline::Region;

use crate::{
    support::{Bench, placed, rectangle, step, topology},
    worker::RealWorker,
};

/// 60 by 40 mm. The lower left corner is the origin and lies at 100, 140 on KiCad's sheet, where y points down.
const HEAD: &str = r#"(kicad_pcb (version 20260206) (generator "pcbnew") (generator_version "10.0")
    (general (thickness 1.6)) (paper "A4")
    (layers (0 "F.Cu" signal) (2 "B.Cu" signal) (1 "F.Mask" user) (3 "B.Mask" user) (25 "Edge.Cuts" user))
    (setup (pad_to_mask_clearance 0) (aux_axis_origin 100 140))
    (net 0 "")
    (gr_rect (start 100 100) (end 160 140) (stroke (width 0.1) (type solid)) (fill no) (layer "Edge.Cuts"))
    (via (at 130 135) (size 0.6) (drill 0.3) (layers "F.Cu" "B.Cu") (net 0))
"#;

const RESISTOR: &str = "Resistor_SMD.3dshapes/R_0603_1608Metric.step";
const TRANSISTOR: &str = "Package_TO_SOT_THT.3dshapes/TO-92_Inline.step";
const REGULATOR: &str = "Package_TO_SOT_SMD.3dshapes/SOT-23.step";
const PINS: &str = "Connector_PinHeader_2.54mm.3dshapes/PinHeader_1x02_P2.54mm_Vertical.step";

/// A 3D shape with its offset, its rotation and its scale.
type Shape = (&'static str, [f64; 3], [f64; 3], [f64; 3]);

const NOWHERE: [f64; 3] = [0.0; 3];
const FULL: [f64; 3] = [1.0; 3];

/// The side, the place and the angle of each footprint, its shapes and its pads.
const FOOTPRINTS: [(&str, [f64; 3], &[Shape], &str); 8] = [
    ("F", [110.0, 110.0, 0.0], &[(REGULATOR, NOWHERE, NOWHERE, FULL)], ""),
    ("F", [120.0, 110.0, 30.0], &[(REGULATOR, [0.5, -0.3, 0.2], [0.0, 0.0, 90.0], FULL)], ""),
    ("B", [130.0, 110.0, 0.0], &[(TRANSISTOR, NOWHERE, NOWHERE, FULL)], ""),
    ("B", [140.0, 110.0, 120.0], &[(TRANSISTOR, [1.0, 2.0, 3.0], [10.0, 20.0, 30.0], FULL)], ""),
    ("F", [150.0, 110.0, 270.0], &[(TRANSISTOR, [1.0, 2.0, 3.0], [-10.0, 200.0, 30.0], [1.0, 2.0, 0.5])], ""),
    (
        "B",
        [112.0, 125.0, 200.0],
        &[(RESISTOR, [-2.0, 0.0, 0.0], NOWHERE, FULL), (REGULATOR, [2.0, 0.0, 0.0], [0.0, 0.0, 45.0], FULL)],
        "",
    ),
    (
        "F",
        [130.0, 122.0, 90.0],
        &[(PINS, NOWHERE, NOWHERE, FULL)],
        r#"(pad "1" thru_hole rect (at 0 0) (size 1.7 1.7) (drill 1) (layers "*.Cu" "*.Mask"))
           (pad "2" thru_hole circle (at 0 2.54) (size 1.7 1.7) (drill 1) (layers "*.Cu" "*.Mask"))"#,
    ),
    (
        "B",
        [150.0, 130.0, 0.0],
        &[],
        r#"(attr exclude_from_pos_files exclude_from_bom)
           (pad "" np_thru_hole circle (at 0 0) (size 3.2 3.2) (drill 3.2) (layers "*.Cu" "*.Mask"))
           (pad "1" thru_hole oval (at -6 1 30) (size 3 2) (drill oval 2 1) (layers "*.Cu" "*.Mask"))"#,
    ),
];

fn board_file() -> String {
    let xyz = |[x, y, z]: [f64; 3]| format!("(xyz {x} {y} {z})");
    let shape = |(file, offset, rotation, scale): &Shape| {
        let (offset, rotation, scale) = (xyz(*offset), xyz(*rotation), xyz(*scale));
        format!(r#"(model "${{KICAD10_3DMODEL_DIR}}/{file}" (offset {offset}) (scale {scale}) (rotate {rotation}))"#)
    };
    let footprint = |(side, [x, y, angle], shapes, pads): &(&str, [f64; 3], &[Shape], &str)| {
        let shapes: String = shapes.iter().map(shape).collect();
        format!("(footprint \"F\" (layer \"{side}.Cu\") (at {x} {y} {angle}) {pads} {shapes})\n")
    };
    format!("{HEAD}{})\n", FOOTPRINTS.iter().map(footprint).collect::<String>())
}

/// What a STEP file holds, one body for each solid.
fn solids(worker: &RealWorker, file: Vec<u8>) -> Vec<BodyTopology> {
    let feature = Feature {
        id: FeatureId::new(),
        name: String::new(),
        kind: FeatureKind::Imported { file: String::new(), source_name: String::new() },
    };
    let output = StateId([7; 32]);
    let request = KernelRequest::Build { input: None, output, feature: Box::new(feature), import: Some(file) };
    worker.call(request).unwrap();
    topology(worker, output).bodies
}

/// KiCad writes beside the board, so it gets a folder of its own.
fn exported_by_kicad(board: &str) -> Vec<u8> {
    let folder = tempfile::tempdir().unwrap();
    let [board_file, step_file] = ["board.kicad_pcb", "board.step"].map(|name| folder.path().join(name));
    fs::write(&board_file, board).unwrap();
    let output = Command::new(kicad().join("bin/kicad-cli.exe"))
        .args(["pcb", "export", "step", "--drill-origin", "--output"])
        .args([&step_file, &board_file])
        .output()
        .unwrap();
    assert!(output.status.success(), "KiCad exports nothing: {}", String::from_utf8_lossy(&output.stderr));
    fs::read(step_file).unwrap()
}

fn read(board: &str) -> KicadProject {
    let file = |path: &str| Ok::<_, Infallible>((path == "board.kicad_pcb").then(|| board.as_bytes().to_vec()));
    let read = read_project("board", &file, &no_models).unwrap();
    assert_eq!(read.left_out, []);
    read.item
}

fn bench(board: &str) -> Bench {
    let KicadProject { board, footprints, .. } = read(board);
    let on_board = |loose: &Arc<LooseFootprint>| {
        let LooseFootprint { at, angle, side, presence, .. } = **loose;
        let footprint = footprints.iter().find(|footprint| footprint.id == loose.footprint).unwrap();
        PlacedFootprint {
            owner: FootprintOwner::Loose(loose.id),
            at,
            angle,
            side,
            presence,
            ..placed(footprint.clone(), 0.0, 0.0)
        }
    };
    let outline = Region::new(&rectangle([0.0, 0.0], [60.0, 40.0]), &[]);
    let bench = Bench::new(outline, board.unwrap().loose.iter().map(on_board));
    let folder = kicad().join("share/kicad/3dmodels");
    for ComponentModel { file, .. } in bench.footprints.iter().flat_map(|placed| &placed.footprint.models) {
        bench.files.add(file, fs::read(folder.join(file)).unwrap());
    }
    bench
}

/// The same way as an assembly is exported.
fn exported(bench: &Bench, board: &BoardSolid) -> Vec<u8> {
    let bodies = board.components.iter().flat_map(|component| {
        assert_eq!(component.stand_in, None);
        component.bodies().iter().map(|body| (body.solid.state, body.transform))
    });
    let plate = (board.plate.solid.state, Transform::IDENTITY);
    let placed = |(state, transform)| PlacedState { name: "Body".into(), state, transform };
    let items: Vec<PlacedState> = std::iter::once(plate).chain(bodies).map(placed).collect();
    let states: Vec<StateId> = items.iter().map(|item| item.state).collect();
    board.restore(&states, &bench.shapes).unwrap();
    step(&*bench.worker, items)
}

fn middle(body: &BodyTopology) -> Point3 {
    [0, 1, 2].map(|axis| body.bounds_min[axis].midpoint(body.bounds_max[axis]))
}

/// The lowest and highest corner as seen from there. Both, because a turned component can keep its middle.
fn corners(body: &BodyTopology, from: Point3) -> [Point3; 2] {
    [body.bounds_min, body.bounds_max].map(|corner| [0, 1, 2].map(|axis| corner[axis] - from[axis]))
}

/// The plate and all others.
fn sorted(mut solids: Vec<BodyTopology>) -> (BodyTopology, Vec<BodyTopology>) {
    let width = |body: &BodyTopology| body.bounds_max[0] - body.bounds_min[0];
    let plate = (0..solids.len()).max_by(|a, b| width(&solids[*a]).total_cmp(&width(&solids[*b]))).unwrap();
    (solids.swap_remove(plate), solids)
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_solid_02_components_stand_where_kicad_puts_them() {
    let file = board_file();
    let bench = bench(&file);
    assert_eq!(bench.load_all(), 5);
    let board = bench.solid();
    let (our_plate, ours) = sorted(solids(&bench.worker, exported(&bench, &board)));
    let (their_plate, mut theirs) = sorted(solids(&bench.worker, exported_by_kicad(&file)));
    assert_eq!(ours.len(), theirs.len());

    // KiCad's plate is what lies between the copper layers, so heights are measured from the middle of the plates.
    let (our_middle, their_middle) = (middle(&our_plate), middle(&their_plate));
    let mut lost = Vec::new();
    for solid in &ours {
        let at = corners(solid, our_middle);
        let is_same = |other: &BodyTopology| {
            let there = corners(other, their_middle);
            let is_near = |corner: usize| {
                let away = [0, 1, 2].map(|axis| (at[corner][axis] - there[corner][axis]).abs());
                away[0] < 0.002 && away[1] < 0.002 && away[2] < 0.03
            };
            is_near(0) && is_near(1) && (solid.volume / other.volume - 1.0).abs() < 1e-4
        };
        match theirs.iter().position(is_same) {
            Some(index) => drop(theirs.swap_remove(index)),
            None => lost.push((solid.volume, at)),
        }
    }
    let left: Vec<_> = theirs.iter().map(|solid| (solid.volume, corners(solid, their_middle))).collect();
    assert!(lost.is_empty(), "only ours: {lost:#?}, only KiCad's: {left:#?}");
}

/// Two pins, a screw and the two ends of a slot. The via has none (A139).
#[test]
#[ignore = "needs KiCad 10"]
fn t_solid_01_the_plate_has_the_holes_that_kicads_has() {
    let file = board_file();
    let bench = bench(&file);
    let holes = |plate: &BodyTopology| {
        let round = plate.faces.iter().filter(|face| face.surface == SurfaceKind::Cylinder);
        let mut holes: Vec<_> = round.map(|face| [0, 1].map(|axis| (face.origin[axis] * 1e3).round() as i64)).collect();
        holes.sort_unstable();
        holes.dedup();
        holes
    };
    let ours = holes(&bench.solid().plate.topology.bodies[0]);
    let (theirs, _) = sorted(solids(&bench.worker, exported_by_kicad(&file)));
    assert_eq!((ours.len(), &ours), (5, &holes(&theirs)));
    for plate in [&theirs, &bench.built(&bench.solid())] {
        assert!((plate.bounds_max[0] - plate.bounds_min[0] - 60.0).abs() < 1e-6);
    }
}
