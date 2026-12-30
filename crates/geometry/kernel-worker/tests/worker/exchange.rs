use std::f64::consts::PI;

use allsmith_doc_model::{BodyOperation, Color, Feature, FeatureId, FeatureKind};
use allsmith_kernel_proto::{
    ColoredState, ExchangeFormat, KernelError, KernelRequest, KernelResponse, PlacedState, StateId,
};
use uuid::Uuid;

use crate::{
    checks::{assert_close, assert_part},
    components::{AS_IT_IS, colored_faces, faces, load, step},
    part::{GROUND, Kernel, Part, near},
    shapes::{CUT, add_block, block, extrude},
};

pub fn export(part: &Part, items: Vec<PlacedState>, format: ExchangeFormat) -> Vec<u8> {
    export_colored(part, items.into_iter().map(ColoredState::from).collect(), format)
}

fn export_colored(part: &Part, items: Vec<ColoredState>, format: ExchangeFormat) -> Vec<u8> {
    match part.kernel.call(KernelRequest::Export { items, format }).unwrap() {
        KernelResponse::File(bytes) => bytes,
        other => panic!("{other:?}"),
    }
}

pub fn import(bytes: &[u8]) -> Result<Part, KernelError> {
    let mut part = Part::new();
    let kind = FeatureKind::Imported { file: "imports/a.step".into(), source_name: "a.step".into() };
    part.try_import(kind, Some(bytes.to_vec()))?;
    Ok(part)
}

/// A plain congruential sequence: random enough, and the same in every run.
pub fn noise() -> Vec<u8> {
    (0..100_000_u64).map(|i| (i.wrapping_mul(6_364_136_223_846_793_005) >> 56) as u8).collect()
}

/// Two bodies: a block with a round hole, and a small block beside it.
fn two_bodies() -> (Part, f64) {
    let (mut part, _) = block();
    let sketch = part.sketch(GROUND, |draw| {
        draw.circle([5.0, 10.0], 3.0);
    });
    part.add(extrude(sketch, 30.0, CUT));
    add_block(&mut part, [20.0, 0.0], [22.0, 2.0], 2.0, BodyOperation::NewBody);
    (part, 6000.0 - PI * 9.0 * 30.0 + 8.0)
}

#[test]
fn t_worker_06_step_keeps_volume_and_body_count() {
    let (part, volume) = two_bodies();
    assert_part(&part, 2, volume);
    let bytes = export(&part, vec![part.placed("Bracket", [0.0; 3])], ExchangeFormat::Step);
    assert!(String::from_utf8_lossy(&bytes).contains("'Bracket'"));
    let back = import(&bytes).unwrap();
    assert_part(&back, 2, volume);
}

#[test]
fn t_worker_06_an_assembly_places_each_item_and_names_its_parts() {
    let (part, _) = block();
    let items = vec![part.placed("Left leg", [0.0; 3]), part.placed("Right leg", [100.0, 0.0, 0.0])];
    let bytes = export(&part, items, ExchangeFormat::Step);
    let text = String::from_utf8_lossy(&bytes);
    assert!(["Assembly", "Left leg", "Right leg"].iter().all(|name| text.contains(&format!("'{name}'"))));
    let back = import(&bytes).unwrap();
    assert_part(&back, 2, 12_000.0);
    let mut bodies = back.topology().bodies;
    bodies.sort_by(|a, b| a.bounds_min[0].total_cmp(&b.bounds_min[0]));
    assert!(near(bodies[0].bounds_min, [0.0; 3]) && near(bodies[1].bounds_min, [100.0, 0.0, 0.0]), "{bodies:?}");
}

/// The lowest corner of every body in thousandths of a millimetre, in a fixed order.
pub fn corners(part: &Part) -> Vec<[i64; 3]> {
    let bodies = part.topology().bodies;
    let mut corners: Vec<[i64; 3]> =
        bodies.iter().map(|body| body.bounds_min.map(|at| (at * 1e3).round() as i64)).collect();
    corners.sort_unstable();
    corners
}

/// An imported assembly gives bodies that carry their place apart from their faces.
#[test]
fn t_worker_06_imported_bodies_stay_in_place_when_they_are_exported_again() {
    let (part, _) = block();
    let (left, right) = (part.placed("Left", [0.0; 3]), part.placed("Right", [100.0, 0.0, 0.0]));
    for (items, expected) in
        [(vec![right.clone()], vec![[100_000, 0, 0]]), (vec![left, right], vec![[0, 0, 0], [100_000, 0, 0]])]
    {
        let first = import(&export(&part, items, ExchangeFormat::Step)).unwrap();
        assert_eq!(corners(&first), expected);
        let again = vec![first.placed("Table", [0.0; 3])];
        assert_eq!(corners(&import(&export(&first, again, ExchangeFormat::Step)).unwrap()), expected);

        let twice = vec![first.placed("Table", [0.0; 3]), first.placed("Table", [0.0, 50.0, 0.0])];
        let mut everywhere: Vec<[i64; 3]> =
            expected.iter().flat_map(|[x, y, z]| [[*x, *y, *z], [*x, y + 50_000, *z]]).collect();
        everywhere.sort_unstable();
        assert_eq!(corners(&import(&export(&first, twice, ExchangeFormat::Step)).unwrap()), everywhere);
    }
}

#[test]
fn t_worker_06_a_part_of_several_bodies_is_written_once_however_often_it_is_placed() {
    let (part, volume) = two_bodies();
    let items = [0.0, 100.0, 200.0].map(|y| part.placed("Bracket", [0.0, y, 0.0]));
    let bytes = export(&part, items.to_vec(), ExchangeFormat::Step);
    let text = String::from_utf8_lossy(&bytes);
    assert_eq!(text.matches("= PRODUCT(").count(), 2, "the assembly and the bracket");
    assert_part(&import(&bytes).unwrap(), 6, 3.0 * volume);
}

#[test]
fn t_worker_31_a_step_file_has_the_colour_of_each_part() {
    const UNPAINTED: [u8; 3] = [153; 3];
    let (painted, _) = block();
    let mut plain = Part::on(&painted.kernel);
    add_block(&mut plain, [20.0, 0.0], [25.0, 5.0], 5.0, BodyOperation::NewBody);
    let written = |color: Option<[u8; 3]>| {
        let colored = ColoredState { item: painted.placed("Painted", [0.0; 3]), color: color.map(Color) };
        let items = vec![colored, plain.placed("Plain", [0.0; 3]).into()];
        export_colored(&painted, items, ExchangeFormat::Step)
    };
    for color in [[200, 30, 41], [255, 0, 0], [0, 0, 0]] {
        let file = written(Some(color));
        let mut expected = [
            faces([[0.0, 0.0, 0.0], [10.0, 20.0, 30.0]], [color; 3]),
            faces([[20.0, 0.0, 0.0], [25.0, 5.0, 5.0]], [UNPAINTED; 3]),
        ]
        .concat();
        expected.sort_unstable();
        assert_eq!(colored_faces(&load(&Kernel::default(), step(&file, AS_IT_IS)).unwrap()), expected);
        assert_part(&import(&file).unwrap(), 2, 6000.0 + 125.0);
    }
    let words = ["COLOUR", "STYLED_ITEM"];
    let has_colors = |file: Vec<u8>| words.map(|word| String::from_utf8_lossy(&file).contains(word));
    assert_eq!(has_colors(written(Some([200, 30, 41]))), [true; 2]);
    assert_eq!(has_colors(written(None)), [false; 2]);
}

#[test]
fn t_worker_31_a_part_that_stands_in_two_places_keeps_its_colour() {
    let (part, _) = block();
    let at = |x: f64| ColoredState { item: part.placed("Leg", [x, 0.0, 0.0]), color: Some(Color([20, 180, 90])) };
    let file = export_colored(&part, vec![at(0.0), at(50.0)], ExchangeFormat::Step);
    let shape = load(&Kernel::default(), step(&file, AS_IT_IS)).unwrap();
    assert_eq!(shape.colors, [[20, 180, 90]; 12]);
    let stl = |color| export_colored(&part, vec![ColoredState { color, ..at(0.0) }], ExchangeFormat::Stl);
    assert!(stl(None) == stl(Some(Color([20, 180, 90]))), "an STL file knows no colours");
}

/// Turns the last solid of a STEP file into a mere surface.
fn last_solid_as_surface(step: &str) -> String {
    let (before, solid) = step.rsplit_once("MANIFOLD_SOLID_BREP('',").unwrap();
    let (shell, after) = solid.split_once(')').unwrap();
    format!("{before}SHELL_BASED_SURFACE_MODEL('',({shell})){after}")
}

/// Takes a face away from the last solid of a STEP file.
fn last_solid_with_a_gap(step: &str) -> String {
    let (before, faces) = step.rsplit_once("CLOSED_SHELL('',(").unwrap();
    let (_, others) = faces.split_once(',').unwrap();
    format!("{before}CLOSED_SHELL('',({others}")
}

/// The import with what the worker says about it, first when it is built and then from memory.
fn import_twice(step: &str) -> (Part, [Option<String>; 2]) {
    let kind = FeatureKind::Imported { file: "imports/a.step".into(), source_name: "a.step".into() };
    let feature = Box::new(Feature { id: FeatureId(Uuid::from_u128(1)), ..Feature::new(kind) });
    let (mut part, output) = (Part::new(), StateId([1; 32]));
    let remarks = [Some(step.as_bytes().to_vec()), None].map(|import| {
        match part.kernel.call(KernelRequest::Build { input: None, output, feature: feature.clone(), import }) {
            Ok(KernelResponse::Built { remark, .. }) => remark,
            other => panic!("{other:?}"),
        }
    });
    part.state = Some(output);
    (part, remarks)
}

#[test]
fn t_worker_06_what_is_no_usable_solid_is_left_out_with_a_remark() {
    let (mut part, volume) = two_bodies();
    add_block(&mut part, [30.0, 0.0], [32.0, 2.0], 2.0, BodyOperation::NewBody);
    let bytes = export(&part, vec![part.placed("Bracket", [0.0; 3])], ExchangeFormat::Step);
    let whole = String::from_utf8(bytes).unwrap();
    let surface = last_solid_as_surface(&whole);
    let one = "1 shape of the file was left out because it is not a solid body or could not be read";
    let two = "2 shapes of the file were left out because they are not solid bodies or could not be read";
    for (step, bodies, volume, expected) in [
        (&whole, 3, volume + 8.0, None),
        (&surface, 2, volume, Some(one)),
        (&last_solid_with_a_gap(&whole), 2, volume, Some(one)),
        (&last_solid_as_surface(&surface), 1, volume - 8.0, Some(two)),
    ] {
        let (part, remarks) = import_twice(step);
        assert_part(&part, bodies, volume);
        assert_eq!(remarks.each_ref().map(Option::as_deref), [expected; 2]);
    }
    let nothing = import(last_solid_as_surface(&last_solid_as_surface(&surface)).as_bytes());
    assert!(matches!(nothing, Err(KernelError::ImportFailed { .. })));
}

#[test]
fn part_names_are_escaped() {
    let (part, _) = block();
    let bytes = export(&part, vec![part.placed("Öse 'A';", [0.0; 3])], ExchangeFormat::Step);
    let text = String::from_utf8(bytes.clone()).unwrap();
    let product = text.lines().find(|line| line.contains("= PRODUCT(")).unwrap();
    assert!(product.contains(r"PRODUCT('\X2\00D6\X0\se ''A'';'"), "{product}");
    assert!(!text.contains("Assembly"), "a single part needs no assembly");
    assert_close(import(&bytes).unwrap().volume(), 6000.0);
}

#[test]
fn an_imported_part_can_be_worked_on() {
    let (part, _) = block();
    let mut back = import(&export(&part, vec![part.placed("Block", [0.0; 3])], ExchangeFormat::Step)).unwrap();
    let edges = vec![back.edge_at([10.0, 0.0, 15.0])];
    back.add(FeatureKind::Chamfer { edges, distance: 2.0, second: None });
    assert_part(&back, 1, 6000.0 - 60.0);
}

/// STL has no reader in the app, so the file is read here: triangles, then closed volume and
/// the number of connected pieces.
#[test]
fn t_worker_06_stl_keeps_volume_and_body_count() {
    let (part, volume) = two_bodies();
    let bytes = export(&part, vec![part.placed("Bracket", [0.0, 0.0, 7.0])], ExchangeFormat::Stl);
    let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    assert_eq!(bytes.len(), 84 + 50 * count);
    let float = |at: usize| f32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let vector = |at: usize| glam::Vec3::new(float(at), float(at + 4), float(at + 8));
    let triangles: Vec<[glam::Vec3; 3]> =
        (0..count).map(|i| [1, 2, 3].map(|corner| vector(84 + 50 * i + 12 * corner))).collect();

    let signed = |[a, b, c]: &[glam::Vec3; 3]| a.as_dvec3().dot(b.as_dvec3().cross(c.as_dvec3())) / 6.0;
    let total: f64 = triangles.iter().map(signed).sum();
    assert!((total - volume).abs() < 0.005 * volume, "{total}, expected {volume}");
    let lowest = triangles.iter().flatten().map(|at| at.z).fold(f32::INFINITY, f32::min);
    assert!((lowest - 7.0).abs() < 1e-6);
    assert_eq!(pieces(&triangles), 2);
}

/// Counts groups of triangles that share corners.
fn pieces(triangles: &[[glam::Vec3; 3]]) -> usize {
    let mut groups: Vec<std::collections::HashSet<[u32; 3]>> = Vec::new();
    for triangle in triangles {
        let mut joined: std::collections::HashSet<[u32; 3]> =
            triangle.iter().map(|at| (*at + 0.0).to_array().map(f32::to_bits)).collect();
        let (touching, apart) = groups.into_iter().partition(|group| !group.is_disjoint(&joined));
        groups = apart;
        let touching: Vec<_> = touching;
        joined.extend(touching.into_iter().flatten());
        groups.push(joined);
    }
    groups.len()
}

#[test]
fn exporting_nothing_is_refused() {
    let mut part = Part::new();
    part.sketch(GROUND, |_| {});
    for format in [ExchangeFormat::Step, ExchangeFormat::Stl] {
        for items in [vec![], vec![part.placed("empty", [0.0; 3]).into()]] {
            let answer = part.kernel.call(KernelRequest::Export { items, format });
            assert!(matches!(answer, Err(KernelError::Rejected { .. })), "{answer:?}");
        }
    }
}

#[test]
fn t_worker_07_hostile_step_files_fail_to_import() {
    let (part, _) = block();
    let good = export(&part, vec![part.placed("Block", [0.0; 3])], ExchangeFormat::Step);
    let header_only = b"ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n".to_vec();
    let mut cases: Vec<(String, Vec<u8>)> = vec![
        ("empty".into(), vec![]),
        ("random".into(), noise()),
        ("random after a good start".into(), [b"ISO-10303-21;\nHEADER;\n".as_slice(), &noise()].concat()),
        ("no shapes".into(), header_only),
        ("over 200 MB".into(), vec![b' '; 200 * 1024 * 1024 + 1]),
    ];
    for tenth in 1..9 {
        cases.push((format!("cut off after {tenth}0 %"), good[..good.len() * tenth / 10].to_vec()));
    }
    for (name, bytes) in cases {
        match import(&bytes) {
            Err(KernelError::ImportFailed { reason }) => assert!(!reason.is_empty()),
            Err(other) => panic!("{name}: {other:?}"),
            Ok(_) => panic!("{name} was imported"),
        }
    }
    assert_close(import(&good).unwrap().volume(), 6000.0);
}

#[test]
fn a_missing_file_fails_to_import() {
    let kind = FeatureKind::Imported { file: "imports/a.step".into(), source_name: "a.step".into() };
    assert!(matches!(Part::new().try_add(kind), Err(KernelError::ImportFailed { .. })));
}
