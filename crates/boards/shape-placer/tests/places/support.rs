//! Shapes made of blocks, and what a place does with them. Lengths are in millimetres, those of footprints in
//! micrometres.

use allsmith_electronics_model::{
    Angle, Footprint, Layer, LayerDrawing, LayerSet, Length, Pad, PadKind, PadRules, PadShape, Point, Shape,
    ShapePlace, Side, Size, testing::header,
};
use allsmith_mesh_data::Mesh;

/// From its lowest corner to its highest one.
pub type Block = [[f32; 3]; 2];

pub fn blocks(blocks: &[Block]) -> Mesh {
    // The corner with the number 0b101 is high in x and z and low in y.
    const SIDES: [[u32; 4]; 6] = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let mut mesh = Mesh::default();
    for ends in blocks {
        let first = mesh.positions.len() as u32 / 3;
        let corner = |number: usize| [0, 1, 2].map(|axis| ends[(number >> axis) & 1][axis]);
        mesh.positions.extend((0..8).flat_map(corner));
        mesh.indices.extend(SIDES.iter().flat_map(|[a, b, c, d]| [a, b, c, a, c, d]).map(|corner| first + corner));
    }
    mesh
}

pub fn corners(shape: &Mesh) -> Vec<[f64; 3]> {
    shape.positions.as_chunks::<3>().0.iter().map(|corner| corner.map(f64::from)).collect()
}

/// The shape as another program holds it.
pub fn turned_and_moved(shape: &Mesh, place: &ShapePlace) -> Mesh {
    let positions = stood(shape, place).into_iter().flatten().map(|value| value as f32).collect();
    Mesh { positions, ..shape.clone() }
}

/// Where the corners of a shape are when it has this place on its footprint, by the rules of KiCad.
pub fn stood(shape: &Mesh, place: &ShapePlace) -> Vec<[f64; 3]> {
    let clockwise = place.rotation.map(|angle| (-angle.degrees()).to_radians().sin_cos());
    let turn = |[u, v]: [f64; 2], (sin, cos): (f64, f64)| [cos * u - sin * v, sin * u + cos * v];
    let stand = |[x, y, z]: [f64; 3]| {
        let [y, z] = turn([y, z], clockwise[0]);
        let [z, x] = turn([z, x], clockwise[1]);
        let [x, y] = turn([x, y], clockwise[2]);
        let [right, back, up] = place.offset.map(Length::mm);
        [x + right, y + back, z + up]
    };
    corners(shape).into_iter().map(stand).collect()
}

/// A round hole of 1.5 mm with copper of 2.5 mm around it.
pub fn plated(number: &str, [x, y]: [i64; 2]) -> Pad {
    Pad {
        number: number.into(),
        kind: PadKind::Through,
        at: Point::um(x, y),
        angle: Angle::ZERO,
        shape: PadShape::Circle { diameter: Length::from_um(2_500) },
        offset: Point::ORIGIN,
        hole: Some(Size::square(Length::from_um(1_500))),
        layers: LayerSet::from_names(["*.Cu", "*.Mask"]).unwrap(),
        rules: PadRules::default(),
    }
}

/// A round hole of 1.5 mm without copper, for a peg.
pub fn bare(at: [i64; 2]) -> Pad {
    Pad { kind: PadKind::Hole, shape: PadShape::Circle { diameter: Length::from_um(1_500) }, ..plated("", at) }
}

/// Copper of 2.5 mm without a hole.
pub fn flat(number: &str, at: [i64; 2]) -> Pad {
    let layers = LayerSet::from_names(["F.Cu", "F.Mask", "F.Paste"]).unwrap();
    Pad { kind: PadKind::Surface, hole: None, layers, ..plated(number, at) }
}

/// With these pads, and a square with this side drawn for its body.
pub fn part(pads: Vec<Pad>, side: i64) -> Footprint {
    let shape = Shape::Rectangle { from: Point::um(-side / 2, -side / 2), to: Point::um(side / 2, side / 2) };
    let body = LayerDrawing { layer: Layer::Body(Side::Front), shape, width: Length::from_um(100), filled: false };
    Footprint { pads, drawings: vec![body], ..header("Part") }
}
