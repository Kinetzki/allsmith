use allsmith_doc_model::{Point2, Point3};
use allsmith_mesh_data::{IndexRange, Mesh, SceneShape};
use allsmith_sketch_outline::{Loop, Segment, SegmentKind};
use i_triangle::{i_overlay::i_float::int::point::IntPoint, int::triangulator::IntTriangulator};

use super::Prism;

const NM_PER_MM: f64 = 1e6;

impl Prism<'_> {
    /// Its faces and edges, in the order of `topology`. `colors` has one for each face, or none at all when they get that
    /// of the body.
    pub fn look(&self, colors: &[[u8; 3]]) -> SceneShape {
        let mut mesh = Mesh::default();
        self.add_caps(&mut mesh);
        for line in self.area.loops() {
            for segment in line.segments() {
                self.add_side(&mut mesh, segment, line);
            }
        }
        SceneShape::with_face_colors(mesh, colors)
    }

    fn add_caps(&self, mesh: &mut Mesh) {
        let ring = |line: &Loop| line.corners().into_iter().map(in_nanometres).collect();
        let rings: Vec<Vec<IntPoint<i64>>> = self.area.loops().map(ring).collect();
        // Straight pieces can cross where the curves themselves only come close. This puts them in order first.
        let mut triangulator = IntTriangulator::<i64, u32>::default();
        // Corners between two pieces of the same straight line are corners of the sides, so the caps need them too.
        triangulator.overlay.options.preserve_input_collinear = true;
        let cut = triangulator.triangulate_shape(&rings);
        let triangles = cut.indices.as_chunks().0;
        for (z, up) in [(0.0, -1.0), (self.height, 1.0)] {
            let first = next_vertex(mesh);
            for corner in &cut.points {
                add_vertex(mesh, on_grid(*corner), z, [0.0, 0.0, up]);
            }
            let turned = triangles.iter().map(|[a, b, c]| if up > 0.0 { [*a, *b, *c] } else { [*a, *c, *b] });
            add_face(mesh, turned.map(|corners| corners.map(|corner| first + corner)));
        }
    }

    fn add_side(&self, mesh: &mut Mesh, segment: &Segment, line: &Loop) {
        let first = next_vertex(mesh);
        let mut corners = Vec::new();
        for corner in segment.corners().chain([segment.end]) {
            let normal = outward(segment, corner);
            let corner = on_grid(in_nanometres(corner));
            add_vertex(mesh, corner, 0.0, normal);
            add_vertex(mesh, corner, self.height, normal);
            corners.push(corner);
        }
        // The material lies on the left of the curve, so it runs from left to right for who looks at it from outside.
        let pieces = (0..corners.len() as u32 - 1).map(|piece| first + 2 * piece);
        add_face(mesh, pieces.flat_map(|low| [[low, low + 2, low + 3], [low, low + 3, low + 1]]));

        for z in [0.0, self.height] {
            add_edge(mesh, corners.iter().map(|[x, y]| [*x, *y, z]));
        }
        if line.curves.len() > 1 {
            add_edge(mesh, [0.0, self.height].map(|z| [corners[0][0], corners[0][1], z]));
        }
    }
}

fn outward(segment: &Segment, [x, y]: Point2) -> Point3 {
    if segment.kind == SegmentKind::Line {
        let [x, y] = segment.direction();
        return [y, -x, 0.0];
    }
    let length = if segment.clockwise { -segment.radius } else { segment.radius };
    [(x - segment.center[0]) / length, (y - segment.center[1]) / length, 0.0]
}

/// The caps need whole numbers. The sides take the same corners, so that no gap opens between them.
fn in_nanometres([x, y]: Point2) -> IntPoint<i64> {
    IntPoint::new((x * NM_PER_MM).round() as i64, (y * NM_PER_MM).round() as i64)
}

fn on_grid(corner: IntPoint<i64>) -> Point2 {
    [corner.x as f64 / NM_PER_MM, corner.y as f64 / NM_PER_MM]
}

fn next_vertex(mesh: &Mesh) -> u32 {
    (mesh.positions.len() / 3) as u32
}

fn add_vertex(mesh: &mut Mesh, [x, y]: Point2, z: f64, normal: Point3) {
    mesh.positions.extend([x, y, z].map(|part| part as f32));
    mesh.normals.extend(normal.map(|part| part as f32));
}

fn add_face(mesh: &mut Mesh, triangles: impl Iterator<Item = [u32; 3]>) {
    let start = mesh.indices.len() as u32;
    mesh.indices.extend(triangles.flatten());
    mesh.faces.push(IndexRange { start, count: mesh.indices.len() as u32 - start });
}

fn add_edge(mesh: &mut Mesh, points: impl IntoIterator<Item = Point3>) {
    let start = (mesh.edge_positions.len() / 3) as u32;
    mesh.edge_positions.extend(points.into_iter().flatten().map(|part| part as f32));
    mesh.edges.push(IndexRange { start, count: (mesh.edge_positions.len() / 3) as u32 - start });
}
