//! The level faces of a plate: what goes around them, and how paint gets onto them.

use std::{
    collections::BTreeSet,
    iter::{repeat, repeat_n},
    ops::Range,
};

use allsmith_electronics_model::{Point, Side};
use allsmith_mesh_data::{ColorRun, IndexRange, Mesh, SceneShape};

use crate::{colors, regions::Paint};

const NM_PER_MM: f64 = 1e6;
/// How far the green lies below the face, in millimetres. All paint lies above it.
const GREEN_DEPTH: f32 = 0.02;

/// The face of a plate on one side of the board. It has its corners for itself.
pub struct Face {
    index: usize,
    side: Side,
    /// In millimetres.
    height: f32,
}

impl Face {
    /// None when the plate has no face that looks there.
    pub fn of(mesh: &Mesh, side: Side) -> Option<Self> {
        (0..mesh.faces.len()).find_map(|index| {
            let corner = *mesh.indices.get(of_face(mesh, index).start)? as usize;
            let looks_there = mesh.normals.get(3 * corner + 2)? * up(side) > 0.9;
            looks_there.then_some(Self { index, side, height: *mesh.positions.get(3 * corner + 2)? })
        })
    }

    /// Around the face counterclockwise, and around its holes clockwise, seen from the front.
    pub fn outlines(&self, mesh: &Mesh) -> Vec<Vec<Point>> {
        // A line between two triangles comes up once in each direction. Corners go by their numbers, because on a large
        // board two that lie close together can have the same place in the mesh.
        let mut border = BTreeSet::new();
        for corners in mesh.indices[of_face(mesh, self.index)].as_chunks().0 {
            let [a, b, c] = turned(self.side, *corners);
            for (from, to) in [(a, b), (b, c), (c, a)] {
                if !border.remove(&(to, from)) {
                    border.insert((from, to));
                }
            }
        }
        let mut outlines = Vec::new();
        while let Some((start, mut at)) = border.pop_first() {
            let mut outline = vec![start];
            while at != start {
                outline.push(at);
                let Some(next) = border.range((at, 0)..).next().copied().filter(|(from, _)| *from == at) else { break };
                border.remove(&next);
                at = next.1;
            }
            outlines.push(outline.into_iter().map(|corner| place(mesh, corner)).collect());
        }
        outlines
    }
}

fn up(side: Side) -> f32 {
    match side {
        Side::Front => 1.0,
        Side::Back => -1.0,
    }
}

/// What is counterclockwise for who looks at the side, for who looks at the front, and the other way round.
fn turned(side: Side, [a, b, c]: [u32; 3]) -> [u32; 3] {
    match side {
        Side::Front => [a, b, c],
        Side::Back => [a, c, b],
    }
}

fn of_face(mesh: &Mesh, index: usize) -> Range<usize> {
    let IndexRange { start, count } = mesh.faces[index];
    start as usize..(start + count) as usize
}

fn place(mesh: &Mesh, corner: u32) -> Point {
    let [x, y] = [0, 1].map(|axis| f64::from(mesh.positions[3 * corner as usize + axis]));
    Point::nm((x * NM_PER_MM).round() as i64, (y * NM_PER_MM).round() as i64)
}

/// The plate with paint on some of its faces. All faces and edges keep their numbers.
pub fn cover(plate: &SceneShape, paint: &[(&Face, &[Paint])]) -> SceneShape {
    let Mesh { positions, normals, indices, faces, edge_positions, edges } = plate.mesh().clone();
    let mut mesh = Mesh { positions, normals, indices: Vec::new(), faces: Vec::new(), edge_positions, edges };
    let own = colors_of_triangles(plate);
    let mut colors = Vec::with_capacity(own.len());
    for (index, range) in (0..faces.len()).map(|index| (index, of_face(plate.mesh(), index))) {
        let start = mesh.indices.len();
        mesh.indices.extend(&indices[range.clone()]);
        let on_face = paint.iter().find(|(face, _)| face.index == index);
        if let Some((face, layers)) = on_face {
            for corner in &indices[range.clone()] {
                mesh.positions[3 * *corner as usize + 2] = face.height - up(face.side) * GREEN_DEPTH;
            }
            colors.extend(repeat_n(colors::GREEN, range.len() / 3));
            for layer in *layers {
                add(&mut mesh, face, layer);
                colors.extend(repeat_n(layer.color, layer.triangles.len()));
            }
        } else {
            colors.extend(&own[range.start / 3..range.end / 3]);
        }
        mesh.faces.push(IndexRange { start: start as u32, count: (mesh.indices.len() - start) as u32 });
    }
    let runs = colors.chunk_by(|one, other| one == other);
    let runs = runs.map(|run| ColorRun { color: run[0], triangles: run.len() as u32 }).collect();
    SceneShape::new(mesh, runs)
}

/// What has no colour is taken for bare board.
fn colors_of_triangles(plate: &SceneShape) -> Vec<[u8; 3]> {
    let known = plate.colors().iter().flat_map(|run| repeat_n(run.color, run.triangles as usize));
    known.chain(repeat(colors::BOARD)).take(plate.mesh().indices.len() / 3).collect()
}

fn add(mesh: &mut Mesh, face: &Face, paint: &Paint) {
    let first = (mesh.positions.len() / 3) as u32;
    let height = face.height - up(face.side) * paint.depth;
    for corner in &paint.corners {
        let [x, y] = corner.mm();
        mesh.positions.extend([x as f32, y as f32, height]);
        mesh.normals.extend([0.0, 0.0, up(face.side)]);
    }
    let triangles = paint.triangles.iter().flat_map(|corners| turned(face.side, *corners));
    mesh.indices.extend(triangles.map(|corner| first + corner));
}
