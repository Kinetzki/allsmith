//! Bodies with known geometry.

use std::{f32::consts::TAU, sync::Arc};

use allsmith_mesh_data::{ColorRun, IndexRange, Mesh, SceneBody, SceneShape};

pub const GREY: [f32; 4] = [0.45, 0.48, 0.52, 1.0];

pub fn body(id: &str, mesh: Mesh) -> SceneBody {
    let shape = Arc::new(SceneShape::new(mesh, Vec::new()));
    SceneBody { id: id.to_owned(), transform: SceneBody::IDENTITY, color: GREY, shape }
}

/// The body with another mesh.
pub fn reshaped(mut body: SceneBody, change: impl FnOnce(&mut Mesh)) -> SceneBody {
    let mut mesh = body.shape.mesh().clone();
    change(&mut mesh);
    body.shape = Arc::new(SceneShape::new(mesh, body.shape.colors().to_vec()));
    body
}

pub fn moved(mut body: SceneBody, [x, y, z]: [f32; 3]) -> SceneBody {
    body.transform[12] += x;
    body.transform[13] += y;
    body.transform[14] += z;
    body
}

/// Collects faces and edges, giving every face its own vertices.
#[derive(Default)]
pub struct Builder {
    pub mesh: Mesh,
}

impl Builder {
    pub fn face(&mut self, vertices: &[([f32; 3], [f32; 3])], triangles: &[[u32; 3]]) {
        let base = (self.mesh.positions.len() / 3) as u32;
        let start = self.mesh.indices.len() as u32;
        for (position, normal) in vertices {
            self.mesh.positions.extend(position);
            self.mesh.normals.extend(normal);
        }
        self.mesh.indices.extend(triangles.iter().flatten().map(|corner| base + corner));
        self.mesh.faces.push(IndexRange { start, count: triangles.len() as u32 * 3 });
    }

    pub fn quad(&mut self, corners: [[f32; 3]; 4], normal: [f32; 3]) {
        self.face(&corners.map(|corner| (corner, normal)), &[[0, 1, 2], [0, 2, 3]]);
    }

    pub fn edge(&mut self, points: &[[f32; 3]]) {
        let start = (self.mesh.edge_positions.len() / 3) as u32;
        self.mesh.edge_positions.extend(points.iter().flatten());
        self.mesh.edges.push(IndexRange { start, count: points.len() as u32 });
    }

    /// Four walls: 0 front (-Y), 1 right (+X), 2 back (+Y), 3 left (-X).
    pub fn walls(&mut self, [x, y, z]: [f32; 3]) {
        let ring = [[0.0, 0.0], [x, 0.0], [x, y], [0.0, y]];
        let normals = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        for side in 0..4 {
            let ([ax, ay], [bx, by]) = (ring[side], ring[(side + 1) % 4]);
            self.quad([[ax, ay, 0.0], [bx, by, 0.0], [bx, by, z], [ax, ay, z]], normals[side]);
        }
    }

    /// Edges 0-3 around the bottom, 4-7 around the top, 8-11 upright, each starting at the front left.
    pub fn box_edges(&mut self, [x, y, z]: [f32; 3]) {
        let ring = [[0.0, 0.0], [x, 0.0], [x, y], [0.0, y]];
        for height in [0.0, z] {
            for side in 0..4 {
                let ([ax, ay], [bx, by]) = (ring[side], ring[(side + 1) % 4]);
                self.edge(&[[ax, ay, height], [bx, by, height]]);
            }
        }
        for [ax, ay] in ring {
            self.edge(&[[ax, ay, 0.0], [ax, ay, z]]);
        }
    }
}

/// A box from the origin to `size`. Faces: walls as in `walls`, then 4 bottom and 5 top.
pub fn cuboid(size: [f32; 3]) -> Mesh {
    let [x, y, z] = size;
    let mut builder = Builder::default();
    builder.walls(size);
    builder.quad([[0.0, 0.0, 0.0], [0.0, y, 0.0], [x, y, 0.0], [x, 0.0, 0.0]], [0.0, 0.0, -1.0]);
    builder.quad([[0.0, 0.0, z], [x, 0.0, z], [x, y, z], [0.0, y, z]], [0.0, 0.0, 1.0]);
    builder.box_edges(size);
    builder.mesh
}

/// The same box with a round hole along Z through its middle.
/// Adds face 6, the wall of the hole, and edges 12 and 13, its bottom and top rim.
pub fn cuboid_with_hole(size: [f32; 3], radius: f32, segments: u32) -> Mesh {
    assert!(segments.is_multiple_of(4), "the corners of the box must fall on segments");
    let [x, y, z] = size;
    let around = |index: u32| (index as f32 + segments as f32 / 8.0) / segments as f32 * TAU;
    let rim = |index: u32, height: f32| {
        let (sin, cos) = around(index).sin_cos();
        [x / 2.0 + radius * cos, y / 2.0 + radius * sin, height]
    };
    let border = |index: u32, height: f32| {
        let (sin, cos) = around(index).sin_cos();
        let scale = 0.5 / cos.abs().max(sin.abs());
        [x / 2.0 + x * scale * cos, y / 2.0 + y * scale * sin, height]
    };
    let mut builder = Builder::default();
    builder.walls(size);
    for (height, normal) in [(0.0, -1.0), (z, 1.0)] {
        let vertices: Vec<_> = (0..segments)
            .flat_map(|index| [rim(index, height), border(index, height)])
            .map(|position| (position, [0.0, 0.0, normal]))
            .collect();
        let triangles: Vec<[u32; 3]> = (0..segments)
            .flat_map(|index| {
                let (a, b) = (index * 2, (index + 1) % segments * 2);
                let quad = [[a, a + 1, b + 1], [a, b + 1, b]];
                if normal > 0.0 { quad } else { quad.map(|[a, b, c]| [a, c, b]) }
            })
            .collect();
        builder.face(&vertices, &triangles);
    }
    let wall: Vec<_> = (0..segments)
        .flat_map(|index| {
            let (sin, cos) = around(index).sin_cos();
            [0.0, z].map(|height| (rim(index, height), [-cos, -sin, 0.0]))
        })
        .collect();
    let triangles: Vec<[u32; 3]> = (0..segments)
        .flat_map(|index| {
            let (a, b) = (index * 2, (index + 1) % segments * 2);
            [[a, a + 1, b + 1], [a, b + 1, b]]
        })
        .collect();
    builder.face(&wall, &triangles);
    builder.box_edges(size);
    for height in [0.0, z] {
        builder.edge(&(0..=segments).map(|index| rim(index % segments, height)).collect::<Vec<_>>());
    }
    builder.mesh
}

/// A closed box from the origin to `size`, made of six plates that are named after their side.
pub fn enclosure([x, y, z]: [f32; 3], wall: f32) -> Vec<SceneBody> {
    let (width, depth) = (x - 2.0 * wall, y - 2.0 * wall);
    let plates = [
        ("front", [x, wall, z], [0.0, 0.0, 0.0]),
        ("back", [x, wall, z], [0.0, y - wall, 0.0]),
        ("left", [wall, depth, z], [0.0, wall, 0.0]),
        ("right", [wall, depth, z], [x - wall, wall, 0.0]),
        ("bottom", [width, depth, wall], [wall, wall, 0.0]),
        ("top", [width, depth, wall], [wall, wall, z - wall]),
    ];
    plates.map(|(id, size, at)| moved(body(id, cuboid(size)), at)).into()
}

/// Ribs inside such a box, as thick as its walls and touching them.
pub fn ribs([x, y, z]: [f32; 3], wall: f32) -> Vec<SceneBody> {
    let [width, depth, height] = [x, y, z].map(|size| size - 2.0 * wall);
    let rib = |index: u32| {
        let share = index as f32 / 4.0;
        let upright =
            moved(body(&format!("upright rib {index}"), cuboid([wall, depth, height])), [x * share, wall, wall]);
        let level = moved(body(&format!("level rib {index}"), cuboid([width, depth, wall])), [wall, wall, z * share]);
        [upright, level]
    };
    (1..4).flat_map(rib).collect()
}

/// 200 different bodies of 10,000 triangles, in 5 layers of 8 by 5, spaced 50 mm apart.
pub fn large_assembly() -> Vec<SceneBody> {
    (0..200u32)
        .map(|index| {
            let (column, row, layer) = (index % 8, index / 8 % 5, index / 40);
            let hue = index as f32 * 0.7;
            let column_mesh = fluted_column(100, 49, 40.0 - index as f32 * 0.05);
            assert_eq!(column_mesh.indices.len(), 30_000);
            let mut body = body(&format!("body-{index}"), column_mesh);
            body.color = [0.45 + 0.2 * hue.sin(), 0.45 + 0.2 * (hue + 2.0).sin(), 0.45 + 0.2 * (hue + 4.0).sin(), 1.0];
            moved(body, [column as f32 * 50.0, row as f32 * 50.0, layer as f32 * 50.0])
        })
        .collect()
}

/// The same with paint on six of them, which changes its colour a thousand times on each.
pub fn large_painted_assembly() -> Vec<SceneBody> {
    let mut bodies = large_assembly();
    for body in &mut bodies[..6] {
        let mesh = body.shape.mesh().clone();
        let run = |index: usize| ColorRun { color: [[16, 92, 50], [222, 178, 88]][index % 2], triangles: 10 };
        let runs = (0..mesh.indices.len() / 30).map(run).collect();
        body.shape = Arc::new(SceneShape::new(mesh, runs));
    }
    bodies
}

/// A column with a wavy outline: a wall of `around` by `up` quads and two caps.
fn fluted_column(around: u32, up: u32, height: f32) -> Mesh {
    let point = |index: u32, height: f32| {
        let angle = index as f32 / around as f32 * TAU;
        let radius = 17.0 + 2.0 * (angle * 10.0).cos();
        [radius * angle.cos(), radius * angle.sin(), height]
    };
    let mut builder = Builder::default();
    let wall: Vec<_> = (0..=up)
        .flat_map(|ring| (0..around).map(move |index| (index, ring as f32 / up as f32 * height)))
        .map(|(index, height)| {
            let ([ax, ay, _], [bx, by, _]) = (point(index + around - 1, height), point(index + 1, height));
            let length = (bx - ax).hypot(by - ay);
            (point(index, height), [(by - ay) / length, (ax - bx) / length, 0.0])
        })
        .collect();
    let quads: Vec<[u32; 3]> = (0..up)
        .flat_map(|ring| (0..around).map(move |index| (ring * around + index, ring * around + (index + 1) % around)))
        .flat_map(|(a, b)| [[a, b, b + around], [a, b + around, a + around]])
        .collect();
    builder.face(&wall, &quads);
    for (height, normal) in [(0.0, -1.0), (height, 1.0)] {
        let mut vertices = vec![([0.0, 0.0, height], [0.0, 0.0, normal])];
        vertices.extend((0..around).map(|index| (point(index, height), [0.0, 0.0, normal])));
        let triangles: Vec<[u32; 3]> = (0..around)
            .map(|index| (index + 1, (index + 1) % around + 1))
            .map(|(a, b)| if normal > 0.0 { [0, a, b] } else { [0, b, a] })
            .collect();
        builder.face(&vertices, &triangles);
        builder.edge(&(0..=around).map(|index| point(index % around, height)).collect::<Vec<_>>());
    }
    builder.mesh
}
