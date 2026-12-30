use allsmith_doc_model::{Point2, Point3};
use allsmith_mesh_data::{IndexRange, Mesh, SceneShape};
use allsmith_sketch_outline::{Segment, SegmentKind};
use i_triangle::{i_overlay::i_float::int::point::IntPoint, int::triangulator::IntTriangulator};

use super::Prism;

const NM_PER_MM: f64 = 1e6;

impl Prism<'_> {
    /// Its faces and edges, in the order of `topology`. `colors` has one for each face, or none at all when they get that
    /// of the body.
    pub fn look(&self, colors: &[[u8; 3]]) -> SceneShape {
        let mut mesh = Mesh::default();
        let levels = [0.0, self.height];
        let lines: Vec<Vec<Segment>> = self.area.loops().map(|line| line.segments().copied().collect()).collect();
        let cap = Cap::new(&lines);
        cap.add_underside(&mut mesh, levels[0]);
        cap.add_top(&mut mesh, levels[1]);
        lines.iter().for_each(|line| add_sides(&mut mesh, line, levels));
        SceneShape::with_face_colors(mesh, colors)
    }
}

/// An area in triangles.
pub(crate) struct Cap {
    corners: Vec<Point2>,
    triangles: Vec<[u32; 3]>,
}

impl Cap {
    /// Of what the first line encloses, without what is inside of the others. Those run clockwise.
    pub fn new(lines: &[impl AsRef<[Segment]>]) -> Self {
        let ring = |line: &[Segment]| line.iter().flat_map(Segment::corners).map(in_nanometres).collect();
        let rings: Vec<Vec<IntPoint<i64>>> = lines.iter().map(|line| ring(line.as_ref())).collect();
        // Straight pieces can cross where the curves themselves only come close. This puts them in order first.
        let mut triangulator = IntTriangulator::<i64, u32>::default();
        // Corners between two pieces of the same straight line are corners of the sides, so the caps need them too.
        triangulator.overlay.options.preserve_input_collinear = true;
        let cut = triangulator.triangulate_shape(&rings);
        Self { corners: cut.points.into_iter().map(on_grid).collect(), triangles: cut.indices.as_chunks().0.to_vec() }
    }

    pub fn add_top(&self, mesh: &mut Mesh, z: f64) {
        self.add(mesh, z, 1.0, |[a, b, c]| [a, b, c]);
    }

    pub fn add_underside(&self, mesh: &mut Mesh, z: f64) {
        self.add(mesh, z, -1.0, |[a, b, c]| [a, c, b]);
    }

    fn add(&self, mesh: &mut Mesh, z: f64, up: f64, turned: fn([u32; 3]) -> [u32; 3]) {
        let first = next_vertex(mesh);
        self.corners.iter().for_each(|corner| add_vertex(mesh, *corner, z, [0.0, 0.0, up]));
        let triangles = self.triangles.iter().map(|triangle| turned(*triangle));
        add_face(mesh, triangles.map(|corners| corners.map(|corner| first + corner)));
    }
}

/// A face for each piece of a closed line from one height up to another, with its edges. The material lies on the left of
/// the line.
pub(crate) fn add_sides(mesh: &mut Mesh, line: &[Segment], [low, high]: [f64; 2]) {
    for segment in line {
        let first = next_vertex(mesh);
        let mut corners = Vec::new();
        for corner in segment.corners().chain([segment.end]) {
            let normal = outward(segment, corner);
            let corner = on_grid(in_nanometres(corner));
            add_vertex(mesh, corner, low, normal);
            add_vertex(mesh, corner, high, normal);
            corners.push(corner);
        }
        // So it runs from left to right for who looks at it from outside.
        let pieces = (0..corners.len() as u32 - 1).map(|piece| first + 2 * piece);
        add_face(mesh, pieces.flat_map(|low| [[low, low + 2, low + 3], [low, low + 3, low + 1]]));

        for z in [low, high] {
            add_edge(mesh, corners.iter().map(|[x, y]| [*x, *y, z]));
        }
        if line.len() > 1 {
            add_edge(mesh, [low, high].map(|z| [corners[0][0], corners[0][1], z]));
        }
    }
}

/// Makes one face of what `add` puts into the mesh.
pub(crate) fn as_one_face(mesh: &mut Mesh, add: impl FnOnce(&mut Mesh)) {
    let (faces, start) = (mesh.faces.len(), mesh.indices.len() as u32);
    add(mesh);
    mesh.faces.truncate(faces);
    mesh.faces.push(IndexRange { start, count: mesh.indices.len() as u32 - start });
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
