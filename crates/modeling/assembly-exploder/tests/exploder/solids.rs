//! Parts written down as meshes.

use std::{array, f64::consts::TAU};

use allsmith_doc_model::{Member, PartId, Point3, Transform};
use allsmith_mesh_data::Mesh;

/// Every outline has as many points, so that each one can be a hole in each other one.
const POINTS: usize = 48;

/// Counterclockwise, from the lower right on.
type Outline = [[f64; 2]; POINTS];
type Triangle = [Point3; 3];

/// From where to where.
pub type Span = [f64; 2];

/// Copies of a part are equal parts.
#[derive(Clone)]
pub struct Part {
    pub mesh: Mesh,
    pub place: Transform,
    pub member: Member,
    pub is_grounded: bool,
}

impl Part {
    pub fn new(triangles: &[Triangle]) -> Self {
        let positions: Vec<f32> = triangles.iter().flatten().flatten().map(|at| *at as f32).collect();
        let indices = (0..positions.len() as u32 / 3).collect();
        Self {
            mesh: Mesh { positions, indices, ..Mesh::default() },
            place: Transform::IDENTITY,
            member: PartId::new().into(),
            is_grounded: false,
        }
    }

    pub fn grounded(self) -> Self {
        Self { is_grounded: true, ..self }
    }

    /// An equal part somewhere else.
    pub fn at(&self, by: Point3) -> Self {
        self.map(|corner| array::from_fn(|axis| corner[axis] + by[axis]))
    }

    /// Another part that looks the same.
    pub fn like(&self) -> Self {
        Self { member: PartId::new().into(), ..self.clone() }
    }

    /// Both in one body.
    pub fn and(&self, other: &Self) -> Self {
        Self::new(&[self.triangles(), other.triangles()].concat())
    }

    /// What pointed up points along X.
    pub fn lying(&self) -> Self {
        self.map(|[x, y, z]| [z, -y, x])
    }

    pub fn upside_down(&self) -> Self {
        self.map(|[x, y, z]| [x, -y, -z])
    }

    pub fn scaled(&self, by: f64) -> Self {
        self.map(|corner| corner.map(|along| along * by))
    }

    /// The same with four triangles instead of each one.
    pub fn finer(&self) -> Self {
        let middle = |a: Point3, b: Point3| array::from_fn(|axis| (a[axis] + b[axis]) / 2.0);
        let split = |[a, b, c]: Triangle| {
            let (ab, bc, ca) = (middle(a, b), middle(b, c), middle(c, a));
            [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]
        };
        let finer = Self::new(&self.triangles().into_iter().flat_map(split).collect::<Vec<_>>());
        Self { mesh: finer.mesh, ..self.clone() }
    }

    /// Around the Z axis.
    pub fn turned(&self, degrees: f64) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        self.map(|[x, y, z]| [x * cos - y * sin, x * sin + y * cos, z])
    }

    fn map(&self, place: impl Fn(Point3) -> Point3) -> Self {
        let triangles: Vec<Triangle> = self.triangles().into_iter().map(|corners| corners.map(&place)).collect();
        Self { mesh: Self::new(&triangles).mesh, ..self.clone() }
    }

    fn triangles(&self) -> Vec<Triangle> {
        let corner = |index: &u32| array::from_fn(|axis| f64::from(self.mesh.positions[*index as usize * 3 + axis]));
        self.mesh.indices.as_chunks().0.iter().map(|corners: &[u32; 3]| corners.each_ref().map(corner)).collect()
    }
}

/// 100 x 60 x 10 mm, and grounded.
pub fn base() -> Part {
    block([100.0, 60.0], [0.0, 10.0]).grounded()
}

/// Around the Z axis, like all that follow.
pub fn block(size: [f64; 2], heights: Span) -> Part {
    prism(rectangle(size), heights, None)
}

pub fn cylinder(radius: f64, heights: Span) -> Part {
    prism(circle(radius), heights, None)
}

pub fn ring(radius: f64, of_hole: f64, heights: Span) -> Part {
    prism(circle(radius), heights, Some(circle(of_hole)))
}

pub fn drilled(size: [f64; 2], heights: Span, radius: f64) -> Part {
    prism(rectangle(size), heights, Some(circle(radius)))
}

/// Four walls around a room of the `inner` size.
pub fn walls(outer: [f64; 2], inner: [f64; 2], heights: Span) -> Part {
    prism(rectangle(outer), heights, Some(rectangle(inner)))
}

/// A case without a lid: 100 x 60 x 30 mm with walls of 4 mm.
pub fn tray() -> Part {
    block([100.0, 60.0], [0.0, 4.0]).and(&walls([100.0, 60.0], [92.0, 52.0], [4.0, 30.0]))
}

/// M3, with the thread below the ground and the head on it.
pub fn screw(length: f64) -> Part {
    cylinder(1.5, [-length, 0.0]).and(&cylinder(2.75, [0.0, 2.0]))
}

fn circle(radius: f64) -> Outline {
    array::from_fn(|point| {
        let (y, x) = ((point as f64 / POINTS as f64 - 0.125) * TAU).sin_cos();
        [x * radius, y * radius]
    })
}

fn rectangle([width, depth]: [f64; 2]) -> Outline {
    const ON_A_SIDE: usize = POINTS / 4;
    array::from_fn(|point| {
        let along = (point % ON_A_SIDE) as f64 / ON_A_SIDE as f64 - 0.5;
        let [x, y] = [[0.5, along], [-along, 0.5], [-0.5, -along], [along, -0.5]][point / ON_A_SIDE];
        [x * width, y * depth]
    })
}

fn prism(outline: Outline, [low, high]: Span, hole: Option<Outline>) -> Part {
    let mut triangles = Vec::new();
    let mut quad = |[a, b, c, d]: [Point3; 4]| triangles.extend([[a, b, c], [a, c, d]]);
    let at = |[x, y]: [f64; 2], z: f64| [x, y, z];
    let inner = hole.unwrap_or([[0.0; 2]; POINTS]);
    for point in 0..POINTS {
        let next = (point + 1) % POINTS;
        let (a, b, c, d) = (outline[point], outline[next], inner[next], inner[point]);
        quad([at(a, low), at(b, low), at(b, high), at(a, high)]);
        quad([at(c, low), at(d, low), at(d, high), at(c, high)]);
        quad([at(a, high), at(b, high), at(c, high), at(d, high)]);
        quad([at(d, low), at(c, low), at(b, low), at(a, low)]);
    }
    Part::new(&triangles)
}
