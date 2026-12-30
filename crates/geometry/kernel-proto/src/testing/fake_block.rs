//! A box-shaped body with the six faces and twelve edges a real one would have.

use allsmith_doc_model::{BodyId, Point2, ShapeKind, ShapeRef, Transform};
use allsmith_mesh_data::{IndexRange, Mesh};
use glam::{DAffine3, DQuat, DVec3};

use crate::{BodyMesh, BodyTopology, CurveKind, EdgeInfo, FaceInfo, SurfaceKind, ViewRequest};

const AXES: [DVec3; 3] = [DVec3::X, DVec3::Y, DVec3::Z];

/// Face `2 * axis` looks to the negative side of that axis, `2 * axis + 1` to the positive.
#[derive(Debug, Clone)]
pub(super) struct Block {
    pub body: BodyId,
    pub min: DVec3,
    pub max: DVec3,
    pub volume: f64,
    pub faces: [String; 6],
    /// Names of edges that a fillet or chamfer replaced, with the new name.
    pub blended: Vec<(String, String)>,
}

/// An edge runs along `axis`, between the faces with these indices.
struct Edge {
    axis: usize,
    faces: [usize; 2],
}

fn edges() -> impl Iterator<Item = Edge> {
    (0..3).flat_map(|axis| {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        (0..4).map(move |corner| Edge { axis, faces: [2 * u + corner % 2, 2 * v + corner / 2] })
    })
}

impl Block {
    pub fn size(&self) -> DVec3 {
        self.max - self.min
    }

    pub fn has_face(&self, name: &str) -> bool {
        self.faces.iter().any(|face| face == name)
    }

    pub fn edge_names(&self) -> impl Iterator<Item = String> {
        edges().map(|edge| self.edge_name(&edge))
    }

    fn edge_name(&self, edge: &Edge) -> String {
        let mut faces = edge.faces.map(|face| self.faces[face].as_str());
        faces.sort_unstable();
        let name = faces.join("|");
        self.blended.iter().find(|(old, _)| *old == name).map_or(name, |(_, new)| new.clone())
    }

    /// The middle of a face, its outward normal and a direction across it.
    pub fn face_frame(&self, face: usize) -> (DVec3, DVec3, DVec3) {
        let axis = face / 2;
        let is_positive = face % 2 == 1;
        let mut origin = (self.min + self.max) / 2.0;
        origin[axis] = if is_positive { self.max[axis] } else { self.min[axis] };
        let normal = if is_positive { AXES[axis] } else { -AXES[axis] };
        (origin, normal, AXES[(axis + 1) % 3])
    }

    fn edge_ends(&self, edge: &Edge) -> [DVec3; 2] {
        let mut start = self.min;
        for face in edge.faces {
            start[face / 2] = if face % 2 == 1 { self.max[face / 2] } else { self.min[face / 2] };
        }
        let mut end = start;
        end[edge.axis] = self.max[edge.axis];
        [start, end]
    }

    pub fn topology(&self) -> BodyTopology {
        let size = self.size();
        let area_of = |axis: usize| size[(axis + 1) % 3] * size[(axis + 2) % 3];
        let faces = (0..6).map(|face| {
            let (origin, normal, across) = self.face_frame(face);
            let touching = edges().filter(|edge| edge.faces.contains(&face));
            let mut neighbors: Vec<_> =
                touching.flat_map(|edge| edge.faces).filter(|n| *n != face).map(|n| self.faces[n].clone()).collect();
            neighbors.sort_unstable();
            neighbors.dedup();
            FaceInfo {
                reference: ShapeRef { kind: ShapeKind::Face, name: self.faces[face].clone(), neighbors },
                surface: SurfaceKind::Plane,
                origin: origin.to_array(),
                direction: normal.to_array(),
                x_direction: across.to_array(),
                area: area_of(face / 2),
                radius: None,
            }
        });
        let edges = edges().map(|edge| {
            let [start, end] = self.edge_ends(&edge);
            let mut neighbors = edge.faces.map(|face| self.faces[face].clone()).to_vec();
            neighbors.sort_unstable();
            EdgeInfo {
                reference: ShapeRef { kind: ShapeKind::Edge, name: self.edge_name(&edge), neighbors },
                curve: CurveKind::Line,
                start: start.to_array(),
                end: end.to_array(),
                origin: ((start + end) / 2.0).to_array(),
                direction: AXES[edge.axis].to_array(),
                x_direction: AXES[(edge.axis + 1) % 3].to_array(),
                length: (end - start).length(),
                radius: None,
            }
        });
        BodyTopology {
            body: self.body,
            volume: self.volume,
            area: 2.0 * (0..3).map(area_of).sum::<f64>(),
            center: self.min.midpoint(self.max).to_array(),
            bounds_min: self.min.to_array(),
            bounds_max: self.max.to_array(),
            faces: faces.collect(),
            edges: edges.collect(),
        }
    }

    pub fn mesh(&self) -> BodyMesh {
        let mut mesh = Mesh::default();
        for face in 0..6 {
            let (origin, normal, across) = self.face_frame(face);
            let up = normal.cross(across);
            let (half_across, half_up) = (across * self.size() / 2.0, up * self.size() / 2.0);
            let first = (mesh.positions.len() / 3) as u32;
            mesh.faces.push(IndexRange { start: mesh.indices.len() as u32, count: 6 });
            mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                mesh.positions.extend((origin + half_across * x + half_up * y).as_vec3().to_array());
                mesh.normals.extend(normal.as_vec3().to_array());
            }
        }
        for edge in edges() {
            mesh.edges.push(IndexRange { start: (mesh.edge_positions.len() / 3) as u32, count: 2 });
            mesh.edge_positions.extend(self.edge_ends(&edge).iter().flat_map(|end| end.as_vec3().to_array()));
        }
        BodyMesh { body: self.body, mesh }
    }

    fn corners(&self) -> impl Iterator<Item = DVec3> {
        let ends = [self.min, self.max];
        (0..8).map(move |corner| DVec3::new(ends[corner & 1].x, ends[corner >> 1 & 1].y, ends[corner >> 2].z))
    }

    /// The box around this body after moving it.
    pub fn placed(&self, transform: &Transform) -> Self {
        let rotation = DQuat::from_array(transform.rotation).normalize();
        let translation = DVec3::from_array(transform.translation);
        let (min, max) = bounds(self.corners().map(|corner| rotation * corner + translation));
        Self { min, max, ..self.clone() }
    }

    /// The box around this body after the motion, which may also change its size.
    pub fn moved(&self, motion: &DAffine3) -> Self {
        let (min, max) = bounds(self.corners().map(|corner| motion.transform_point3(corner)));
        Self { min, max, volume: self.volume * motion.matrix3.determinant().abs(), ..self.clone() }
    }

    /// Another body of the same size, whose faces are called after the old ones.
    pub fn copied(&self, body: BodyId, prefix: &str) -> Self {
        let faces = self.faces.each_ref().map(|face| format!("{prefix}/({face})"));
        Self { body, faces, blended: Vec::new(), ..self.clone() }
    }

    /// What lies in front of a plane and what lies behind it. Nothing if it does not go through the body, or not
    /// straight across.
    pub fn halves(&self, origin: DVec3, normal: DVec3) -> Option<[Self; 2]> {
        let axis = (0..3).find(|axis| normal[*axis].abs() > 0.999)?;
        let share = (self.max[axis] - origin[axis]) / self.size()[axis];
        if share <= 0.0 || share >= 1.0 {
            return None;
        }
        let (mut above, mut below) = (self.clone(), self.clone());
        (above.min[axis], below.max[axis]) = (origin[axis], origin[axis]);
        (above.volume, below.volume) = (self.volume * share, self.volume * (1.0 - share));
        Some(if normal[axis] > 0.0 { [above, below] } else { [below, above] })
    }

    /// The face that looks this way.
    pub fn face_toward(&mut self, direction: DVec3) -> &mut String {
        let axis = (0..3).max_by(|a, b| direction[*a].abs().total_cmp(&direction[*b].abs())).unwrap_or_default();
        &mut self.faces[2 * axis + usize::from(direction[axis] > 0.0)]
    }

    /// A face or an edge by itself, which is a flat box.
    pub fn shape(&self, reference: &ShapeRef) -> Option<Self> {
        let [min, max] = match reference.kind {
            ShapeKind::Face => {
                let face = self.faces.iter().position(|name| *name == reference.name)?;
                let level = if face % 2 == 1 { self.max } else { self.min };
                [self.min, self.max].map(|mut corner| {
                    corner[face / 2] = level[face / 2];
                    corner
                })
            }
            ShapeKind::Edge => self.edge_ends(&edges().find(|edge| self.edge_name(edge) == reference.name)?),
        };
        Some(Self { min, max, ..self.clone() })
    }

    pub fn shared_volume(&self, other: &Self) -> f64 {
        let shared = self.max.min(other.max) - self.min.max(other.min);
        if shared.min_element() <= 0.0 { 0.0 } else { shared.element_product() }
    }

    /// The rectangle around the body as a viewer sees it, closed.
    pub fn outline(&self, view: &ViewRequest) -> Vec<Point2> {
        let up = DVec3::from_array(view.up);
        let right = up.cross(DVec3::from_array(view.toward_viewer));
        let (min, max) = bounds(self.corners().map(|corner| DVec3::new(corner.dot(right), corner.dot(up), 0.0)));
        vec![[min.x, min.y], [max.x, min.y], [max.x, max.y], [min.x, max.y], [min.x, min.y]]
    }
}

pub(super) fn bounds(points: impl Iterator<Item = DVec3>) -> (DVec3, DVec3) {
    points.fold((DVec3::INFINITY, DVec3::NEG_INFINITY), |(min, max), point| (min.min(point), max.max(point)))
}
