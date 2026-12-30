//! Describes a prism as the kernel describes the extruded sketch. Joints are saved with these names, so both have to
//! agree on every name, neighbour and mark. The contract tests compare them.

use allsmith_doc_model::{BodyId, FeatureId, Point2, Point3, ShapeKind, ShapeRef};
use allsmith_kernel_proto::{BodyTopology, CurveKind, EdgeInfo, FaceInfo, SurfaceKind, Topology};
use allsmith_shape_refs::names::{TurnedEdge, edge_name, mark_shared_names, mark_twins, turn};
use allsmith_sketch_outline::{Loop, Segment, SegmentKind, range};

use super::Prism;

const X: Point3 = [1.0, 0.0, 0.0];
const UP: Point3 = [0.0, 0.0, 1.0];
const DOWN: Point3 = [0.0, 0.0, -1.0];
/// The kernel takes a direction that is this level for a level one.
const LEVEL: f64 = 1e-9;

impl Prism<'_> {
    /// First the underside and the top, then for each curve of each loop its side.
    ///
    /// Each curve has a lower and an upper edge, and unless it is a whole circle an upright one where it starts.
    pub fn topology(&self, feature: FeatureId) -> Topology {
        let mut shapes = Shapes::new(*self, feature);
        for line in self.area.loops() {
            shapes.add_sides(line, feature);
        }
        let Shapes { faces, edges, .. } = shapes.marked();

        let area = self.area.area();
        let sides: f64 = self.area.loops().flat_map(Loop::segments).map(Segment::length).sum();
        let [(left, right), (front, back)] = self.extent();
        let [x, y] = self.area.center();
        let body = BodyTopology {
            body: BodyId { feature, index: 0 },
            volume: area * self.height,
            area: 2.0 * area + sides * self.height,
            center: [x, y, self.height / 2.0],
            bounds_min: [left, front, 0.0],
            bounds_max: [right, back, self.height],
            faces,
            edges,
        };
        Topology { bodies: vec![body] }
    }

    /// The lowest and highest x, and the lowest and highest y.
    fn extent(&self) -> [(f64, f64); 2] {
        [0, 1].map(|axis| range(self.area.edge.segments(), |at| at[axis]))
    }
}

struct Shapes<'a> {
    prism: Prism<'a>,
    /// The names of underside and top.
    caps: [String; 2],
    faces: Vec<FaceInfo>,
    edges: Vec<EdgeInfo>,
    /// Of the edges that share name and neighbours with another one. Their positions, and how their faces turn.
    twins: Vec<(usize, String)>,
}

impl<'a> Shapes<'a> {
    fn new(prism: Prism<'a>, feature: FeatureId) -> Self {
        let caps = ["start", "end"].map(|end| format!("{feature}/cap/{end}"));
        let curves = prism.area.loops().flat_map(|line| &line.curves);
        let sides: Vec<String> = curves.map(|curve| side_name(feature, curve)).collect();
        let around: Vec<&str> = sides.iter().map(String::as_str).collect();
        let middle = prism.extent().map(|(low, high)| low.midpoint(high));
        let cap = |name: &String, height: f64, direction: Point3| FaceInfo {
            reference: reference(ShapeKind::Face, name.clone(), &around),
            surface: SurfaceKind::Plane,
            origin: at(middle, height),
            direction,
            x_direction: X,
            area: prism.area.area(),
            radius: None,
        };
        let faces = vec![cap(&caps[0], 0.0, DOWN), cap(&caps[1], prism.height, UP)];
        Self { prism, caps, faces, edges: Vec::new(), twins: Vec::new() }
    }

    fn add_sides(&mut self, line: &Loop, feature: FeatureId) {
        let height = self.prism.height;
        let sides: Vec<String> = line.curves.iter().map(|curve| side_name(feature, curve)).collect();
        let [underside, top] = &self.caps;
        for (index, segment) in line.segments().enumerate() {
            let before = &sides[(index + sides.len() - 1) % sides.len()];
            let side = &sides[index];
            let after = &sides[(index + 1) % sides.len()];

            let around = reference(ShapeKind::Face, side.clone(), &[underside, top, before, after]);
            self.faces.push(upright_face(segment, height, around));
            for (cap, z) in [(underside, 0.0), (top, height)] {
                let around = reference(ShapeKind::Edge, edge_name(cap, side), &[cap, side, before, after]);
                self.edges.push(level_edge(segment, z, around));
            }
            if segment.kind == SegmentKind::Circle {
                continue;
            }
            if sides.len() == 2 {
                self.twins.push((self.edges.len(), turn(before, side, &[underside], &[top])));
            }
            let around = reference(ShapeKind::Edge, edge_name(before, side), &[before, side, underside, top]);
            self.edges.push(upright_edge(segment.start, height, around));
        }
    }

    /// Marks what shares a name, the same way as the kernel.
    fn marked(mut self) -> Self {
        let faces = self.faces.iter_mut().map(|face| &mut face.reference);
        let edges = self.edges.iter_mut().map(|edge| &mut edge.reference);
        mark_shared_names(&mut faces.chain(edges).collect::<Vec<_>>());

        let mut turns = std::mem::take(&mut self.twins).into_iter().peekable();
        let turned = self.edges.iter_mut().enumerate().filter_map(|(index, edge)| {
            let (_, turn) = turns.next_if(|(twin, _)| *twin == index)?;
            Some(TurnedEdge { edge: &mut edge.reference, turn })
        });
        mark_twins(&mut turned.collect::<Vec<_>>());
        self
    }
}

fn side_name(feature: FeatureId, curve: &allsmith_sketch_outline::Curve) -> String {
    format!("{feature}/side/{}", curve.entity)
}

fn reference(kind: ShapeKind, name: String, around: &[&str]) -> ShapeRef {
    let mut neighbors: Vec<String> =
        around.iter().filter(|neighbor| **neighbor != name).map(|neighbor| (*neighbor).to_owned()).collect();
    neighbors.sort_unstable();
    neighbors.dedup();
    ShapeRef { kind, name, neighbors }
}

/// The material lies on the left of the curve, so its right is outside.
fn upright_face(segment: &Segment, height: f64, reference: ShapeRef) -> FaceInfo {
    let area = segment.length() * height;
    if segment.kind == SegmentKind::Line {
        let [x, y] = segment.direction();
        let origin = at(segment.middle(), height / 2.0);
        let (direction, x_direction) = ([y, -x, 0.0], [x, y, 0.0]);
        return FaceInfo { reference, surface: SurfaceKind::Plane, origin, direction, x_direction, area, radius: None };
    }
    FaceInfo {
        reference,
        surface: SurfaceKind::Cylinder,
        origin: at(segment.center, height / 2.0),
        direction: UP,
        x_direction: X,
        area,
        radius: Some(segment.radius),
    }
}

/// Lines run towards +Y or, if they are level in y, towards +X. Arcs run counter-clockwise.
fn level_edge(segment: &Segment, height: f64, reference: ShapeRef) -> EdgeInfo {
    let is_line = segment.kind == SegmentKind::Line;
    let [x, y] = if is_line { segment.direction() } else { [0.0; 2] };
    let is_backwards = if is_line { if y.abs() > LEVEL { y < 0.0 } else { x < 0.0 } } else { segment.clockwise };
    let (start, end) = if is_backwards { (segment.end, segment.start) } else { (segment.start, segment.end) };
    let [x, y] = if is_backwards { [-x, -y] } else { [x, y] };
    EdgeInfo {
        reference,
        curve: if is_line { CurveKind::Line } else { CurveKind::Circle },
        start: at(start, height),
        end: at(end, height),
        origin: at(if is_line { segment.middle() } else { segment.center }, height),
        direction: if is_line { [x, y, 0.0] } else { UP },
        x_direction: if is_line { [-y, x, 0.0] } else { X },
        length: segment.length(),
        radius: (!is_line).then_some(segment.radius),
    }
}

fn upright_edge(place: Point2, height: f64, reference: ShapeRef) -> EdgeInfo {
    EdgeInfo {
        reference,
        curve: CurveKind::Line,
        start: at(place, 0.0),
        end: at(place, height),
        origin: at(place, height / 2.0),
        direction: UP,
        x_direction: X,
        length: height,
        radius: None,
    }
}

fn at([x, y]: Point2, height: f64) -> Point3 {
    [x, y, height]
}
