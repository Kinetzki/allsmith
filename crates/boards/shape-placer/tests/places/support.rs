//! Shapes made of simple bodies, and what a place does with them. Lengths are in millimetres, those of footprints in
//! micrometres.

use std::{f32::consts::TAU, time::Duration};

use allsmith_electronics_model::{
    Angle, Board, Footprint, Layer, LayerDrawing, LayerSet, Length, Pad, PadKind, PadRules, PadShape, Point, Shape,
    ShapePlace, Side, Size, testing::header,
};
use allsmith_mesh_data::Mesh;
use allsmith_shape_placer::places;

/// So long finding places may take, on a busy computer that runs the checks for developers as well.
pub const TIME: Duration = Duration::from_millis(if cfg!(debug_assertions) { 1_000 } else { 200 });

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

/// A round body that stands upright over this place, with 32 corners around it.
pub fn round([x, y]: [f32; 2], radius: f32, [low, high]: [f32; 2]) -> Mesh {
    const AROUND: u32 = 32;
    let mut mesh = Mesh::default();
    for corner in 0..AROUND {
        let (sin, cos) = (corner as f32 * TAU / AROUND as f32).sin_cos();
        mesh.positions.extend([low, high].into_iter().flat_map(|z| [x + radius * cos, y + radius * sin, z]));
        let [one, next] = [corner, (corner + 1) % AROUND].map(|corner| 2 * corner);
        mesh.indices.extend([one, next, next + 1, one, next + 1, one + 1]);
        if corner > 1 {
            mesh.indices.extend([0, one, one - 2, 1, one - 1, one + 1]);
        }
    }
    mesh
}

pub fn together(shapes: &[Mesh]) -> Mesh {
    let mut all = Mesh::default();
    for shape in shapes {
        let first = all.positions.len() as u32 / 3;
        all.positions.extend(&shape.positions);
        all.indices.extend(shape.indices.iter().map(|corner| first + corner));
    }
    all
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

/// Every quarter turn about each axis, which is every way to stand more than once.
pub fn rotations() -> impl Iterator<Item = [Angle; 3]> {
    (0..64).map(|number| [number / 16, number / 4 % 4, number % 4].map(|quarters| Angle::from_degrees(90 * quarters)))
}

/// Finds its way back in one go from wherever another program holds the shape. It may stand another way if it looks the
/// same in it.
pub fn assert_it_finds_back(shape: &Mesh, footprint: &Footprint) {
    let truth = corners(shape);
    for (number, rotation) in rotations().enumerate() {
        let offset = [37 * number as i64 - 900, 500 - 11 * number as i64, 13 * number as i64].map(Length::from_um);
        let foreign = turned_and_moved(shape, &ShapePlace { rotation, offset, ..ShapePlace::default() });
        let place = places(footprint, &foreign, Board::USUAL_THICKNESS)[0];
        let stands = stood(&foreign, &place);
        let far = stands.iter().find(|corner| truth.iter().all(|other| distance(corner, other) > 0.01));
        assert_eq!(far, None, "it has no corner there with {place:?} after {rotation:?}");
    }
}

pub fn distance(one: &[f64; 3], other: &[f64; 3]) -> f64 {
    one.iter().zip(other).map(|(one, other)| (one - other).powi(2)).sum::<f64>().sqrt()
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
    copper(number, at, [2_500; 2], Side::Front)
}

/// Copper of this size on this side of the board.
pub fn copper(number: &str, at: [i64; 2], [width, height]: [i64; 2], side: Side) -> Pad {
    let layers = [Layer::Copper(side.copper()), Layer::Mask(side), Layer::Paste(side)].into_iter().collect();
    let shape = PadShape::Rectangle { size: Size::new(Length::from_um(width), Length::from_um(height)) };
    Pad { kind: PadKind::Surface, shape, hole: None, layers, ..plated(number, at) }
}

/// With these pads, and a rectangle of this size drawn for its body.
pub fn part(pads: Vec<Pad>, [width, height]: [i64; 2]) -> Footprint {
    let [right, top] = [width / 2, height / 2];
    let body = Shape::Rectangle { from: Point::um(-right, -top), to: Point::um(right, top) };
    Footprint { pads, drawings: vec![drawn(body, Side::Front)], ..header("Part") }
}

/// The line around the body, on this side of the board.
pub fn drawn(shape: Shape, side: Side) -> LayerDrawing {
    LayerDrawing { layer: Layer::Body(side), shape, width: Length::from_um(100), filled: false }
}
