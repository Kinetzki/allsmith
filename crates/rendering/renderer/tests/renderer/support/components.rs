//! A board with components on both sides. They share shapes whose faces have colours of their own.

use std::{f32::consts::TAU, ops::Range, sync::Arc};

use allsmith_mesh_data::{ColorRun, Mesh, SceneBody, SceneShape};

use super::shapes::{Builder, GREY, body};

pub const COMPONENTS: usize = 300;
pub const SHAPES: usize = 40;

/// Millimetres.
const PLATE: [f32; 3] = [160.0, 110.0, 1.6];
const DISTANCE: f32 = 10.0;
/// Between a component and the plate.
const GAP: f32 = 0.05;

/// How many corners a round component has.
const AROUND: u32 = 24;

const SILVER: [u8; 3] = [205, 207, 212];
const GOLD: [u8; 3] = [222, 178, 74];
const WHITE: [u8; 3] = [240, 240, 236];
const BLACK: [u8; 3] = [38, 38, 42];
const CASES: [[u8; 3]; 5] = [BLACK, [28, 84, 66], [150, 40, 36], [34, 62, 140], [214, 196, 160]];

/// Where a component stands and which of the shapes it has.
pub struct Mounting {
    pub id: String,
    pub shape: usize,
    pub at: [f32; 2],
    pub degrees: f32,
    pub is_below: bool,
}

/// 15 by 10 places on each side, with every shape used seven or eight times.
pub fn mountings() -> Vec<Mounting> {
    let mounting = |index: usize| {
        let place = index / 2;
        Mounting {
            id: format!("component-{index}"),
            shape: (index * 7 + index / SHAPES) % SHAPES,
            at: [(place % 15 + 1) as f32 * DISTANCE, (place / 15 + 1) as f32 * DISTANCE],
            degrees: (index * 30 % 360) as f32,
            is_below: index % 2 == 1,
        }
    };
    (0..COMPONENTS).map(mounting).collect()
}

impl Mounting {
    pub fn body(&self, shapes: &[Arc<SceneShape>]) -> SceneBody {
        let (sin, cos) = self.degrees.to_radians().sin_cos();
        // Below the plate a component is turned over around X first, and then around Z like the others.
        let (side, height) = if self.is_below { (-1.0, -GAP) } else { (1.0, PLATE[2] + GAP) };
        let [x, y] = self.at;
        SceneBody {
            id: self.id.clone(),
            transform: [cos, sin, 0.0, 0.0, -sin * side, cos * side, 0.0, 0.0, 0.0, 0.0, side, 0.0, x, y, height, 1.0],
            color: GREY,
            shape: Arc::clone(&shapes[self.shape]),
        }
    }
}

/// The plate and all components, with 48 triangles in each of the `rings` that round ones are made of.
pub fn board_with_components(rings: u32) -> Vec<SceneBody> {
    let shapes = component_shapes(rings);
    let mut bodies = vec![plate()];
    bodies.extend(mountings().iter().map(|mounting| mounting.body(&shapes)));
    bodies
}

/// Chips and round capacitors by turns, all at most 8 mm across.
fn component_shapes(rings: u32) -> Vec<Arc<SceneShape>> {
    let shape = |kind: usize| {
        let mut component = Component::default();
        let (step, case) = ((kind / 2) as f32, CASES[kind / 2 % CASES.len()]);
        if kind.is_multiple_of(2) {
            component.chip([3.0 + step * 0.13, 2.4 + step * 0.08, 0.8 + step * 0.05], 3 + kind / 4, case);
        } else {
            component.can(1.6 + step * 0.1, 2.0 + step * 0.2, rings, case);
        }
        Arc::new(SceneShape::with_face_colors(component.builder.mesh, &component.colors))
    };
    (0..SHAPES).map(shape).collect()
}

/// Faces with a colour each, and no edges.
#[derive(Default)]
struct Component {
    builder: Builder,
    colors: Vec<[u8; 3]>,
}

impl Component {
    /// Pins along both long sides, and a mark at the first one.
    fn chip(&mut self, [width, depth, height]: [f32; 3], pins: usize, case: [u8; 3]) {
        self.block([-width / 2.0, -depth / 2.0, 0.1], [width, depth, height], case, case);
        self.block([-width / 2.0 + 0.2, -depth / 2.0 + 0.2, 0.1 + height], [0.5, 0.5, 0.02], WHITE, WHITE);
        let pitch = width / pins as f32;
        for pin in 0..pins {
            let x = -width / 2.0 + pitch * (pin as f32 + 0.25);
            for y in [-depth / 2.0 - 0.5, depth / 2.0] {
                self.block([x, y, 0.0], [pitch / 2.0, 0.5, 0.3], SILVER, GOLD);
            }
        }
    }

    /// Upright, with a mark along a quarter of its wall.
    fn can(&mut self, radius: f32, height: f32, rings: u32, sleeve: [u8; 3]) {
        self.wall(radius, height, 0..AROUND / 4, rings, WHITE);
        self.wall(radius, height, AROUND / 4..AROUND, rings, sleeve);
        for (z, normal, color) in [(0.0, -1.0, BLACK), (height, 1.0, SILVER)] {
            let rim = |index: u32| {
                let (sin, cos) = (index as f32 / AROUND as f32 * TAU).sin_cos();
                ([radius * cos, radius * sin, z], [0.0, 0.0, normal])
            };
            let vertices: Vec<_> = (0..AROUND).map(rim).collect();
            let fan =
                (2..AROUND).map(|corner| if normal > 0.0 { [0, corner - 1, corner] } else { [0, corner, corner - 1] });
            self.builder.face(&vertices, &fan.collect::<Vec<_>>());
            self.colors.push(color);
        }
    }

    /// A part of a round wall, from one of the `AROUND` steps to another.
    fn wall(&mut self, radius: f32, height: f32, Range { start, end }: Range<u32>, rings: u32, color: [u8; 3]) {
        let columns = end - start + 1;
        let vertices: Vec<_> = (0..=rings)
            .flat_map(|ring| (start..=end).map(move |step| (ring, step)))
            .map(|(ring, step)| {
                let (sin, cos) = (step as f32 / AROUND as f32 * TAU).sin_cos();
                ([radius * cos, radius * sin, height * ring as f32 / rings as f32], [cos, sin, 0.0])
            })
            .collect();
        let triangles: Vec<[u32; 3]> = (0..rings)
            .flat_map(|ring| (0..columns - 1).map(move |column| ring * columns + column))
            .flat_map(|a| [[a, a + 1, a + 1 + columns], [a, a + 1 + columns, a + columns]])
            .collect();
        self.builder.face(&vertices, &triangles);
        self.colors.push(color);
    }

    fn block(&mut self, [x, y, z]: [f32; 3], size: [f32; 3], sides: [u8; 3], top: [u8; 3]) {
        let (right, back, upper) = (x + size[0], y + size[1], z + size[2]);
        let faces = [
            ([[x, y, z], [right, y, z], [right, y, upper], [x, y, upper]], [0.0, -1.0, 0.0], sides),
            ([[right, y, z], [right, back, z], [right, back, upper], [right, y, upper]], [1.0, 0.0, 0.0], sides),
            ([[right, back, z], [x, back, z], [x, back, upper], [right, back, upper]], [0.0, 1.0, 0.0], sides),
            ([[x, back, z], [x, y, z], [x, y, upper], [x, back, upper]], [-1.0, 0.0, 0.0], sides),
            ([[x, y, z], [x, back, z], [right, back, z], [right, y, z]], [0.0, 0.0, -1.0], sides),
            ([[x, y, upper], [right, y, upper], [right, back, upper], [x, back, upper]], [0.0, 0.0, 1.0], top),
        ];
        for (corners, normal, color) in faces {
            self.builder.quad(corners, normal);
            self.colors.push(color);
        }
    }
}

/// A green plate of 100,000 triangles with 704 holes.
pub fn plate() -> SceneBody {
    const SEGMENTS: u32 = 24;
    const CELL: f32 = 5.0;
    const RADIUS: f32 = 0.4;
    let [columns, rows] = [PLATE[0], PLATE[1]].map(|size| (size / CELL) as u32);
    let around = |segment: u32| (segment as f32 / SEGMENTS as f32 * TAU).sin_cos();
    let mut builder = Builder::default();
    builder.walls(PLATE);
    builder.box_edges(PLATE);
    let mut sides = [(0.0, -1.0), (PLATE[2], 1.0)].map(|side| (side, Vec::new(), Vec::new()));
    for cell in 0..columns * rows {
        let [x, y] = [cell % columns, cell / columns].map(|step| (step as f32 + 0.5) * CELL);
        let rim = |segment: u32, z: f32| {
            let (sin, cos) = around(segment);
            [x + RADIUS * cos, y + RADIUS * sin, z]
        };
        for ((z, normal), vertices, triangles) in &mut sides {
            let first = vertices.len() as u32;
            for segment in 0..SEGMENTS {
                let (sin, cos) = around(segment);
                let reach = CELL / 2.0 / cos.abs().max(sin.abs());
                let places = [rim(segment, *z), [x + reach * cos, y + reach * sin, *z]];
                vertices.extend(places.map(|place| (place, [0.0, 0.0, *normal])));
            }
            let from_above = band(SEGMENTS).map(|corners| corners.map(|corner| first + corner));
            triangles.extend(from_above.map(|[a, b, c]| if *normal > 0.0 { [a, b, c] } else { [a, c, b] }));
            builder.edge(&(0..=SEGMENTS).map(|segment| rim(segment % SEGMENTS, *z)).collect::<Vec<_>>());
        }
        let wall = (0..SEGMENTS).flat_map(|segment| {
            let (sin, cos) = around(segment);
            [0.0, PLATE[2]].map(|z| (rim(segment, z), [-cos, -sin, 0.0]))
        });
        builder.face(&wall.collect::<Vec<_>>(), &band(SEGMENTS).collect::<Vec<_>>());
    }
    for (_, vertices, triangles) in sides {
        builder.face(&vertices, &triangles);
    }
    let mut plate = body("plate", builder.mesh);
    plate.color = linear([24, 92, 52], 1.0);
    plate
}

/// The triangles between two rings whose vertices take turns.
fn band(segments: u32) -> impl Iterator<Item = [u32; 3]> {
    (0..segments).flat_map(move |segment| {
        let (a, b) = (segment * 2, (segment + 1) % segments * 2);
        [[a, a + 1, b + 1], [a, b + 1, b]]
    })
}

/// The same picture without colours of faces and without a transform: a plain body for each colour, with every vertex
/// already at its place.
pub fn taken_apart(component: &SceneBody) -> Vec<SceneBody> {
    let mesh = component.shape.mesh();
    let axis = |number: usize| &component.transform[number * 4..][..3];
    let turned = |values: &[f32], vertex: u32| {
        let [a, b, c] = [0, 1, 2].map(|offset| values[vertex as usize * 3 + offset]);
        [0, 1, 2].map(|row| axis(0)[row] * a + axis(1)[row] * b + axis(2)[row] * c)
    };
    let is_mirrored = {
        let [[a, b, c], [d, e, f], [g, h, i]] = [0, 1, 2].map(|number| [0, 1, 2].map(|row| axis(number)[row]));
        a * (e * i - f * h) - b * (d * i - f * g) + c * (d * h - e * g) < 0.0
    };
    let mut parts: Vec<([u8; 3], Mesh)> = Vec::new();
    for (face, ColorRun { color, .. }) in mesh.faces.iter().zip(component.shape.colors()) {
        let known = parts.iter().position(|(known, _)| known == color);
        let number = known.unwrap_or_else(|| {
            parts.push((*color, Mesh::default()));
            parts.len() - 1
        });
        let part = &mut parts[number].1;
        for [a, b, c] in mesh.indices[face.start as usize..][..face.count as usize].as_chunks().0 {
            for vertex in if is_mirrored { [*a, *c, *b] } else { [*a, *b, *c] } {
                let place = turned(&mesh.positions, vertex);
                part.indices.push((part.positions.len() / 3) as u32);
                part.positions.extend([0, 1, 2].map(|row| place[row] + axis(3)[row]));
                part.normals.extend(turned(&mesh.normals, vertex));
            }
        }
    }
    let plain = |(number, (color, mesh)): (usize, ([u8; 3], Mesh))| {
        let mut part = body(&format!("{} {number}", component.id), mesh);
        part.color = linear(color, component.color[3]);
        part
    };
    parts.into_iter().enumerate().map(plain).collect()
}

/// An sRGB colour as `SceneBody::color` has it.
pub fn linear(color: [u8; 3], alpha: f32) -> [f32; 4] {
    let [red, green, blue] = color.map(|channel| {
        let share = f32::from(channel) / 255.0;
        if share <= 0.040_45 { share / 12.92 } else { ((share + 0.055) / 1.055).powf(2.4) }
    });
    [red, green, blue, alpha]
}
