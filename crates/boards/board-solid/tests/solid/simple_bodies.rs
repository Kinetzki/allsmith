//! T-SOLID-11: what a component without a 3D shape looks like, and what the kernel knows of it.

use std::sync::Arc;

use allsmith_board_solid::{Height, HeightOrigin, Reason, StandIn};
use allsmith_electronics_model::{
    Angle, Footprint, Layer, LayerDrawing, Length, LibraryRef, Pad, Point, Shape, Side,
    testing::{chip, header},
};
use allsmith_electronics_state::PlacedFootprint;
use allsmith_mesh_data::{Mesh, SceneShape};

use crate::{
    look::{is_closed, triangles, vertex},
    support::{Bench, extent, model, placed},
    worker::Made,
};

const METAL: [u8; 3] = [209, 209, 201];

/// 4 by 5 mm with three feet to its left and one to its right. Pad 1 lies in the upper left corner.
fn controller() -> Footprint {
    let pads = &chip("Chip").pads;
    let pad = |number: &str, x, y| Pad { number: number.into(), at: Point::um(x, y), ..pads[0].clone() };
    let outline = Shape::Rectangle { from: Point::um(-2_000, -2_500), to: Point::um(2_000, 2_500) };
    let body =
        LayerDrawing { layer: Layer::Body(Side::Front), shape: outline, width: Length::from_um(100), filled: false };
    Footprint {
        source: Some(LibraryRef::new("Package_SO", "SOIC")),
        height: None,
        pads: vec![
            pad("1", -2_600, 1_900),
            pad("2", -2_600, 0),
            pad("3", -2_600, -1_900),
            pad("4", 2_600, 0),
            pad("5", 0, 0),
        ],
        drawings: vec![body],
        ..chip("SOIC")
    }
}

/// The colours of the picture, and the lowest and highest corner of what has each of them, in micrometres.
fn parts(shape: &SceneShape) -> Vec<([u8; 3], [[i64; 3]; 2])> {
    let mut parts: Vec<([u8; 3], [[i64; 3]; 2])> = Vec::new();
    let mesh = shape.mesh();
    let mut corners = mesh.indices.iter().map(|index| vertex(&mesh.positions, *index).to_array());
    for run in shape.colors() {
        let [mut low, mut high] = [[i64::MAX; 3], [i64::MIN; 3]];
        for corner in corners.by_ref().take(run.triangles as usize * 3) {
            for axis in [0, 1, 2] {
                let um = (corner[axis] * 1e3).round() as i64;
                (low[axis], high[axis]) = (low[axis].min(um), high[axis].max(um));
            }
        }
        match parts.last_mut() {
            Some((color, [lowest, highest])) if *color == run.color && run.color != METAL => {
                *lowest = [0, 1, 2].map(|axis| lowest[axis].min(low[axis]));
                *highest = [0, 1, 2].map(|axis| highest[axis].max(high[axis]));
            }
            _ => parts.push((run.color, [low, high])),
        }
    }
    parts
}

#[test]
fn t_solid_11_pins_and_feet_are_only_in_the_picture() {
    let bench = Bench::with([placed(controller(), 10.0, 10.0), placed(header("Pins"), 30.0, 10.0)]);
    let board = bench.solid();
    let [chip, pins] = [0, 1].map(|index| &board.components[index]);
    let usual = Height { length: Length::from_um(1_200), origin: HeightOrigin::Usual };
    assert_eq!(chip.stand_in, Some(StandIn { reason: Reason::NoShape, height: usual }));

    let shown = parts(&chip.bodies()[0].solid.shape);
    let colors: Vec<_> = shown.iter().map(|(color, _)| *color).collect();
    assert_eq!((shown.len(), &colors[2..]), (6, &[METAL; 4][..]), "a block, its dot and four feet: {shown:?}");
    let places: Vec<_> = shown.iter().map(|(_, place)| *place).collect();
    assert_eq!(places[0], [[-2_000, -2_500, 0], [2_000, 2_500, 1_200]]);
    // It is round, and drawn with straight pieces.
    assert_eq!(places[1], [[-1_380, 1_525, 1_200], [-1_020, 1_875, 1_200]], "the dot lies in the corner of pad 1");
    assert_eq!(places[2], [[-2_936, 1_501, 0], [-2_264, 2_299, 200]]);
    assert_eq!(extent(pins.bodies()).map(|[_, _, z]| z), [1_600 - 3_000, 1_600 + 1_000], "pins go through the board");

    for component in [chip, pins] {
        let ([body], [block]) = (component.bodies(), component.boxes()) else { panic!("each is one body") };
        assert_eq!((body.solid.state, body.transform), (block.solid.state, block.transform));
        assert!(block.solid.shape.mesh().faces.len() < body.solid.shape.mesh().faces.len());
    }
    bench.worker.made();
    let states: Vec<_> =
        board.components.iter().flat_map(|component| component.bodies()).map(|body| body.solid.state).collect();
    board.restore(&states, &bench.shapes).unwrap();
    assert_eq!(bench.worker.made(), [Made::Solid; 2 * 2], "one block for each, from its sketch");
}

#[test]
fn t_solid_11_what_is_shown_is_closed_and_looks_outwards() {
    let footprints = [controller(), header("Pins"), chip("Chip")];
    let bench = Bench::with(footprints.map(|footprint| placed(footprint, 10.0, 10.0)));
    for component in &bench.solid().components {
        let shape = &component.bodies()[0].solid.shape;
        let mesh: &Mesh = shape.mesh();
        assert!(is_closed(mesh));
        let sum: u32 = shape.colors().iter().map(|run| run.triangles).sum();
        assert_eq!(sum as usize * 3, mesh.indices.len());
        for corners in mesh.faces.iter().flat_map(|face| triangles(mesh, *face)) {
            let [a, b, c] = corners.map(|corner| vertex(&mesh.positions, corner));
            let across = (b - a).cross(c - a);
            assert!(corners.iter().all(|corner| across.dot(vertex(&mesh.normals, *corner)) > 0.0));
        }
    }
}

#[test]
fn t_solid_11_on_the_back_everything_stays_with_its_pad() {
    let on_back = |degrees| PlacedFootprint {
        side: Side::Back,
        angle: Angle::from_degrees(degrees),
        ..placed(controller(), 20.0, 20.0)
    };
    let bench = Bench::with([on_back(0), on_back(180), placed(controller(), 20.0, 20.0)]);
    let board = bench.solid();
    let [plain, turned, front] = [0, 1, 2].map(|index| &board.components[index]);
    // Three feet are on the left of the footprint, which stays on the left when the board is turned about its x axis.
    assert_eq!(extent(plain.bodies()), [[17_064, 17_500, -1_200], [22_936, 22_500, 0]]);
    assert_eq!(extent(turned.bodies()), [[17_064, 17_500, -1_200], [22_936, 22_500, 0]]);
    assert_ne!(plain.bodies()[0].transform, turned.bodies()[0].transform);
    assert!(Arc::ptr_eq(&plain.bodies()[0].solid, &front.bodies()[0].solid));
}

#[test]
fn t_solid_11_it_stands_in_for_shapes_that_load_or_cannot_be_read() {
    let shaped = |file| placed(Footprint { models: vec![model(file)], ..controller() }, 10.0, 10.0);
    let beside = PlacedFootprint { is_placed: false, ..placed(controller(), 10.0, 10.0) };
    let bench = Bench::with([shaped("Block.step"), shaped("Missing.step"), beside]);
    bench.files.add("Block.step", bench.block([2.0, 1.0, 0.5]));
    let bodies = |index: usize| {
        let component = bench.solid().components[index].clone();
        (component.stand_in.clone().map(|stand_in| stand_in.reason), extent(component.bodies()))
    };
    assert_eq!(bench.solid().components.len(), 2, "what has no place has no body");
    let simple = [[7_064, 7_500, 1_600], [12_936, 12_500, 2_800]];
    bench.want();
    assert_eq!([0, 1].map(bodies), [(Some(Reason::Loading), simple), (Some(Reason::Loading), simple)]);
    bench.load_all();
    let missing = Reason::Unusable { file: "Missing.step".into(), reason: "its file is missing".into() };
    assert_eq!([0, 1].map(bodies), [(None, [[9_000, 9_500, 1_650], [11_000, 10_500, 2_150]]), (Some(missing), simple)]);
}
