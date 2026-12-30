//! 3D shapes of electronic components, with their colours.

use std::{env, fs, path::PathBuf, time::Instant};

use allsmith_doc_model::Transform;
use allsmith_kernel_proto::{
    ExchangeFormat, KernelError, KernelRequest, KernelResponse, PlacedState, ShapeFile, StateId, ViewRequest,
};
use allsmith_mesh_data::{IndexRange, Mesh};

use crate::{
    checks::{assert_close, assert_part},
    exchange::{corners, export, import},
    interference::overlaps,
    part::{Kernel, Part},
    shapes::block,
};

/// Made for these tests. A plate without a colour carries a chip of two solids, which is there
/// twice, once upside down, and an assembly of three lamps, which get their colours where they
/// are used. The housing of the chip and the place of the first one have colours that must not be
/// seen, because smaller things have their own. Another assembly has its only part in a file named
/// elsewhere.step.
pub const MODULE: &[u8] = include_bytes!("files/module.step");
const MODULE_VOLUME: f64 = 14.0 * 32.0 + 2.0 * (12.0 + 0.25) + 3.0 * 2.0;

pub const AS_IT_IS: [f64; 3] = [1.0; 3];
const OUTPUT: StateId = StateId([0xa5; 32]);

#[derive(PartialEq, Debug)]
pub struct Loaded {
    pub mesh: Mesh,
    pub colors: Vec<[u8; 3]>,
    pub prepared: Option<Vec<u8>>,
    pub left_out: u32,
}

pub fn load(kernel: &Kernel, shape: ShapeFile) -> Result<Loaded, KernelError> {
    match kernel.call(KernelRequest::LoadShape { output: OUTPUT, shape })? {
        KernelResponse::Shape { mesh, colors, prepared, left_out } => Ok(Loaded { mesh, colors, prepared, left_out }),
        other => panic!("{other:?}"),
    }
}

pub fn step(file: &[u8], scale: [f64; 3]) -> ShapeFile {
    ShapeFile::Step { file: file.to_vec(), scale }
}

/// What the kernel keeps as `OUTPUT`.
pub fn loaded_part(kernel: &Kernel) -> Part {
    let mut part = Part::on(kernel);
    part.state = Some(OUTPUT);
    part
}

fn module() -> Part {
    let kernel = Kernel::default();
    load(&kernel, step(MODULE, AS_IT_IS)).unwrap();
    loaded_part(&kernel)
}

fn kicad_shape(name: &str) -> Vec<u8> {
    let places = [("LOCALAPPDATA", "Programs/KiCad/10.0"), ("ProgramFiles", "KiCad/10.0")];
    let folders = places.into_iter().filter_map(|(base, path)| Some(PathBuf::from(env::var_os(base)?).join(path)));
    let mut files = folders.map(|folder| folder.join("share/kicad/3dmodels").join(name));
    let file = files.find(|file| file.is_file()).expect("this test reads shapes of KiCad 10, which is not installed");
    fs::read(file).unwrap()
}

/// The lowest and highest corner of a box in thousandths of a millimetre.
pub type Extent = [[i64; 3]; 2];

/// Where each face of the mesh lies, with its colour, in a fixed order.
pub fn colored_faces(shape: &Loaded) -> Vec<(Extent, [u8; 3])> {
    let Mesh { positions, indices, faces, .. } = &shape.mesh;
    assert_eq!(faces.len(), shape.colors.len());
    let extent = |face: &IndexRange| {
        let corners = indices[face.start as usize..][..face.count as usize].iter().map(|index| {
            let at = &positions[*index as usize * 3..][..3];
            [0, 1, 2].map(|axis| (f64::from(at[axis]) * 1e3).round() as i64)
        });
        corners.fold([[i64::MAX; 3], [i64::MIN; 3]], |[low, high], at| {
            [[0, 1, 2].map(|axis| low[axis].min(at[axis])), [0, 1, 2].map(|axis| high[axis].max(at[axis]))]
        })
    };
    let mut colored: Vec<_> = faces.iter().zip(&shape.colors).map(|(face, color)| (extent(face), *color)).collect();
    colored.sort_unstable();
    colored
}

/// The faces of a block between two corners in millimetres: the one below, the one on top, and
/// the four around it.
pub fn faces([low, high]: [[f64; 3]; 2], colors: [[u8; 3]; 3]) -> [(Extent, [u8; 3]); 6] {
    std::array::from_fn(|face| {
        let mut ends = [low, high].map(|corner| corner.map(|at| (at * 1e3).round() as i64));
        let axis = face / 2;
        ends[1 - face % 2][axis] = ends[face % 2][axis];
        (ends, colors[if axis == 2 { face % 2 } else { 2 }])
    })
}

#[test]
fn t_worker_09_every_face_has_its_own_colour_or_that_of_what_it_belongs_to() {
    const GREY: [u8; 3] = [153; 3];
    const GOLD: [u8; 3] = [200, 170, 60];
    const DARK: [u8; 3] = [30, 32, 36];
    const RED: [u8; 3] = [220, 40, 50];
    let (yellow, green, violet) = ([250, 200, 10], [20, 180, 90], [130, 60, 200]);
    let mut expected = [
        faces([[-2.0, -2.0, -1.0], [12.0, 30.0, 0.0]], [GREY; 3]),
        faces([[0.0, 0.0, 0.0], [4.0, 3.0, 1.0]], [DARK, RED, DARK]),
        faces([[4.0, 1.0, 0.0], [5.0, 2.0, 0.25]], [GOLD; 3]),
        // The second chip lies on its back.
        faces([[0.0, 10.0, 0.0], [4.0, 13.0, 1.0]], [RED, DARK, DARK]),
        faces([[4.0, 11.0, 0.75], [5.0, 12.0, 1.0]], [GOLD; 3]),
        faces([[0.0, 20.0, 0.0], [1.0, 21.0, 2.0]], [yellow; 3]),
        faces([[4.0, 20.0, 0.0], [5.0, 21.0, 2.0]], [green; 3]),
        faces([[8.0, 20.0, 0.0], [9.0, 21.0, 2.0]], [violet; 3]),
    ]
    .concat();
    expected.sort_unstable();

    let kernel = Kernel::default();
    let first = load(&kernel, step(MODULE, AS_IT_IS)).unwrap();
    assert_eq!(colored_faces(&first), expected);
    assert_eq!(first.left_out, 1);
    assert!(first.mesh.edges.is_empty() && first.mesh.edge_positions.is_empty());
    assert_eq!(load(&kernel, step(MODULE, AS_IT_IS)).unwrap(), first);
    let again = load(&kernel, ShapeFile::Prepared(first.prepared.clone().unwrap())).unwrap();
    assert_eq!(again, Loaded { prepared: None, ..first });
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_worker_09_a_prepared_shape_is_the_same_and_loads_ten_times_faster() {
    let file = kicad_shape("Package_SO.3dshapes/TSSOP-56_6.1x12.5mm_P0.4mm.step");
    let kernels = [Kernel::default(), Kernel::default()];
    let start = Instant::now();
    let from_step = load(&kernels[0], step(&file, AS_IT_IS)).unwrap();
    let reading = start.elapsed();

    let prepared = from_step.prepared.clone().unwrap();
    let from_step = Loaded { prepared: None, ..from_step };
    let from_prepared = || {
        let shape = ShapeFile::Prepared(prepared.clone());
        let start = Instant::now();
        let loaded = load(&kernels[1], shape).unwrap();
        let loading = start.elapsed();
        assert_eq!(loaded, from_step);
        loading
    };
    // The computer may be busy with something else for a moment.
    let loading = (0..3).map(|_| from_prepared()).min().unwrap();
    println!("{reading:?} from STEP, {loading:?} from the prepared form");
    assert!(reading > 10 * loading);

    let [first, second] = kernels.each_ref().map(|kernel| loaded_part(kernel).topology());
    assert_eq!(first, second);
    let faces: usize = first.bodies.iter().map(|body| body.faces.len()).sum();
    assert_eq!((faces, from_step.colors.len()), (867, 867));
}

/// As OCCT reads these files, some of their solids are not valid. Edges of the inductor end a little
/// apart from each other, because numbers in the file are rounded. Around the tips of six pins of
/// the transformer, the lines are not closed.
#[test]
#[ignore = "needs KiCad 10"]
fn solids_with_small_faults_are_repaired() {
    let pin = 2.28288;
    for (name, faces, volumes) in [
        ("Inductor_THT.3dshapes/L_Axial_L5.3mm_D2.2mm_P7.62mm_Horizontal_Vishay_IM-1.step", 35, vec![18.6989]),
        (
            "Transformer_THT.3dshapes/Transformer_Breve_TEZ-22x24.step",
            63,
            vec![pin, pin, pin, pin, 2.65551, pin, pin, 9262.69],
        ),
    ] {
        let kernel = Kernel::default();
        let loaded = load(&kernel, step(&kicad_shape(name), AS_IT_IS)).unwrap();
        assert_eq!((loaded.mesh.faces.len(), loaded.left_out), (faces, 0), "{name}");
        assert!(loaded.mesh.faces.iter().all(|face| face.count > 0), "{name} has a face without triangles");
        let found: Vec<f64> = loaded_part(&kernel).topology().bodies.iter().map(|body| body.volume).collect();
        let is_right = |(found, volume): (&f64, &f64)| (found / volume - 1.0).abs() < 1e-5;
        assert!(found.len() == volumes.len() && found.iter().zip(&volumes).all(is_right), "{name}: {found:?}");
    }
}

/// The other file exists and holds solids, and OCCT would open it.
#[test]
fn a_component_opens_no_other_files() {
    let other = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/worker/files/module.step").replace('\\', "/");
    let file = String::from_utf8_lossy(MODULE).replace("elsewhere.step", &other);
    assert!(file.contains(&other));
    let [known, unknown] =
        [file.as_bytes(), MODULE].map(|file| load(&Kernel::default(), step(file, AS_IT_IS)).unwrap());
    assert_eq!(known, unknown);
}

#[test]
fn a_scale_stretches_all_solids_about_the_origin_of_the_file() {
    let whole = |scale: [f64; 3]| colored_faces(&load(&Kernel::default(), step(MODULE, scale)).unwrap());
    let original = whole(AS_IT_IS);
    for scale in [[2.0; 3], [0.5, 2.0, 1.0], [1.0, 1.0, -1.0], [-2.0; 3]] {
        let stretched = |([low, high], color): &(Extent, [u8; 3])| {
            let ends = [0, 1, 2].map(|axis| {
                let ends = [low, high].map(|corner| (corner[axis] as f64 * scale[axis]).round() as i64);
                [ends[0].min(ends[1]), ends[0].max(ends[1])]
            });
            ([ends.map(|[low, _]| low), ends.map(|[_, high]| high)], *color)
        };
        let mut expected: Vec<_> = original.iter().map(stretched).collect();
        expected.sort_unstable();
        assert_eq!(whole(scale), expected, "{scale:?}");
    }
    let kernel = Kernel::default();
    load(&kernel, step(MODULE, [-2.0, 1.0, 1.0])).unwrap();
    assert_part(&loaded_part(&kernel), 8, 2.0 * MODULE_VOLUME);
}

#[test]
fn a_scale_that_makes_no_sense_is_refused() {
    let kernel = Kernel::default();
    for factor in [0.0, -0.0, 1e-300, 1e-9, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e9] {
        for axis in 0..3 {
            let mut scale = AS_IT_IS;
            scale[axis] = factor;
            let answer = load(&kernel, step(MODULE, scale));
            assert!(matches!(answer, Err(KernelError::Rejected { .. })), "{scale:?}: {answer:?}");
        }
    }
}

/// Turned over, as on the bottom of a board: y and z change their sign.
fn turned_over(part: &Part) -> PlacedState {
    let transform = Transform { translation: [0.0; 3], rotation: [1.0, 0.0, 0.0, 0.0] };
    PlacedState { transform, ..part.placed("Module", [0.0; 3]) }
}

#[test]
fn a_loaded_shape_is_a_part_like_any_other() {
    let part = module();
    assert_part(&part, 8, MODULE_VOLUME);
    assert_eq!(part.meshes(0.1, 15.0).len(), 8);
    let view = ViewRequest { toward_viewer: [0.0, 0.0, 1.0], up: [0.0, 1.0, 0.0], section: None };
    let request = KernelRequest::ProjectView { items: vec![part.placed("Module", [0.0; 3])], view };
    let Ok(KernelResponse::View(view)) = part.kernel.call(request) else { panic!("no view") };
    assert!(!view.visible.is_empty());

    let whole = import(&export(&part, vec![turned_over(&part)], ExchangeFormat::Step)).unwrap();
    assert_part(&whole, 8, MODULE_VOLUME);
    let expected = [
        [-2_000, -30_000, 0],
        [0, -21_000, -2_000],
        [0, -13_000, -1_000],
        [0, -3_000, -1_000],
        [4_000, -21_000, -2_000],
        [4_000, -12_000, -1_000],
        [4_000, -2_000, -250],
        [8_000, -21_000, -2_000],
    ];
    assert_eq!(corners(&whole), expected);
}

/// The block of 10 x 20 x 30 mm covers a corner of the second lamp and an edge of the third.
#[test]
fn t_worker_11_a_turned_shape_is_compared_where_it_lies() {
    let (block, _) = block();
    load(&block.kernel, step(MODULE, AS_IT_IS)).unwrap();
    let shape = loaded_part(&block.kernel);
    let found = overlaps(&block.kernel, vec![turned_over(&shape), block.placed("Block", [4.5, -40.5, -31.5])]);
    assert_eq!(found.len(), 1);
    assert_close(found[0].volume, 0.5 * 0.5 * 0.5 + 1.0 * 0.5 * 0.5);
}
