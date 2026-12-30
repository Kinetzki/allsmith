//! Assemblies of one made-up part, and positions worked out without the solver.
#![allow(dead_code)]

use allsmith_doc_model::{
    Assembly, AssemblyId, BodyId, FeatureId, FrameRef, Instance, InstanceId, Joint, JointFrame, JointId, JointMotion,
    Member, PartId, Point3, ShapeKind, ShapeRef, Transform,
};
use allsmith_kernel_proto::{BodyTopology, CurveKind, EdgeInfo, FaceInfo, SurfaceKind, Topology};

pub const QUARTER_TURN_Z: [f64; 4] = [0.0, 0.0, std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2];

pub struct Fixture {
    pub part: Member,
    pub topology: Topology,
    pub assembly: Assembly,
}

impl Fixture {
    /// A 20 x 20 x 10 plate standing on the origin, with a hole along Y through `[5, _, 5]`.
    pub fn new() -> Self {
        let faces = vec![
            face("top", SurfaceKind::Plane, [0.0, 0.0, 10.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
            face("bottom", SurfaceKind::Plane, [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], [1.0, 0.0, 0.0]),
            face("hole", SurfaceKind::Cylinder, [5.0, 0.0, 5.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            face("ball", SurfaceKind::Sphere, [0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
            face("twin", SurfaceKind::Plane, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
            face("twin", SurfaceKind::Plane, [2.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
            face("flat", SurfaceKind::Plane, [0.0; 3], [0.0, 0.0, 1.0], [0.0, 0.0, 1.0]),
        ];
        let edges = vec![
            edge("rim", CurveKind::Circle, [5.0, 10.0, 5.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
            edge("side", CurveKind::Line, [0.0, 10.0, 10.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
            edge("spline", CurveKind::Other, [0.0; 3], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]),
        ];
        let body = BodyTopology {
            body: BodyId { feature: FeatureId::new(), index: 0 },
            volume: 4000.0,
            area: 1600.0,
            center: [0.0, 0.0, 5.0],
            bounds_min: [-10.0, -10.0, 0.0],
            bounds_max: [10.0; 3],
            faces,
            edges,
        };
        Self {
            part: Member::Part(PartId::new()),
            topology: Topology { bodies: vec![body] },
            assembly: Assembly { id: AssemblyId::new(), name: "A".into(), instances: vec![], joints: vec![] },
        }
    }

    /// Adds a plane with the axes the worker gives it: X is horizontal and Y points up, except
    /// on planes that look straight up or down, where X is always the part's own.
    pub fn plane(&mut self, name: &str, origin: Point3, [x, y, z]: Point3) {
        let across = x.hypot(y);
        let x_direction = if across == 0.0 { [1.0, 0.0, 0.0] } else { [-y / across, x / across, 0.0] };
        let plane = face(name, SurfaceKind::Plane, origin, [x, y, z], x_direction);
        self.topology.bodies[0].faces.push(plane);
    }

    pub fn instance(&mut self, grounded: bool, placement: Transform) -> InstanceId {
        let id = InstanceId::new();
        self.assembly.instances.push(Instance { id, name: String::new(), member: self.part, grounded, placement });
        id
    }

    pub fn joint(
        &mut self,
        parent: (InstanceId, FrameRef),
        child: (InstanceId, FrameRef),
        flip: bool,
        motion: JointMotion,
    ) -> JointId {
        let id = JointId::new();
        let side = |(instance, at)| JointFrame { instance, at };
        let joint = Joint { id, name: String::new(), parent: side(parent), child: side(child), flip, motion };
        self.assembly.joints.push(joint);
        id
    }

    pub fn solve(&self) -> Result<allsmith_assembly_solver::SolvedAssembly, allsmith_assembly_solver::JointCycle> {
        let is_there = |member| (member == self.part).then_some(&self.topology);
        let shape_of = |member| is_there(member).ok_or_else(|| "the part was deleted".to_owned());
        allsmith_assembly_solver::solve(&self.assembly, &shape_of)
    }
}

pub fn on_face(name: &str) -> FrameRef {
    FrameRef::Shape { shape: reference(ShapeKind::Face, name) }
}

pub fn on_edge(name: &str) -> FrameRef {
    FrameRef::Shape { shape: reference(ShapeKind::Edge, name) }
}

fn reference(kind: ShapeKind, name: &str) -> ShapeRef {
    ShapeRef { kind, name: name.into(), neighbors: vec![] }
}

fn face(name: &str, surface: SurfaceKind, origin: Point3, direction: Point3, x_direction: Point3) -> FaceInfo {
    let reference = reference(ShapeKind::Face, name);
    FaceInfo { reference, surface, origin, direction, x_direction, area: 1.0, radius: None }
}

fn edge(name: &str, curve: CurveKind, origin: Point3, direction: Point3, x_direction: Point3) -> EdgeInfo {
    let reference = reference(ShapeKind::Edge, name);
    EdgeInfo { reference, curve, start: origin, end: origin, origin, direction, x_direction, length: 1.0, radius: None }
}

pub fn round_edge(name: &str, middle: Point3, axis: Point3, radius: f64) -> EdgeInfo {
    let x_direction = if axis[2] == 0.0 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    let length = std::f64::consts::TAU * radius;
    EdgeInfo { length, radius: Some(radius), ..edge(name, CurveKind::Circle, middle, axis, x_direction) }
}

pub fn flat_face(name: &str, middle: Point3, normal: Point3) -> FaceInfo {
    let x_direction = if normal[2] == 0.0 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    face(name, SurfaceKind::Plane, middle, normal, x_direction)
}

pub fn topology(faces: Vec<FaceInfo>, edges: Vec<EdgeInfo>) -> Topology {
    let mut topology = Fixture::new().topology;
    (topology.bodies[0].faces, topology.bodies[0].edges) = (faces, edges);
    topology
}

pub fn moved(translation: Point3) -> Transform {
    Transform { translation, ..Transform::IDENTITY }
}

/// `q p q*` written out, so that the check shares no code with the solver.
pub fn apply(transform: &Transform, p: Point3) -> Point3 {
    let [x, y, z, w] = transform.rotation;
    let t = [2.0 * (y * p[2] - z * p[1]), 2.0 * (z * p[0] - x * p[2]), 2.0 * (x * p[1] - y * p[0])];
    let turned = [
        p[0] + w * t[0] + y * t[2] - z * t[1],
        p[1] + w * t[1] + z * t[0] - x * t[2],
        p[2] + w * t[2] + x * t[1] - y * t[0],
    ];
    std::array::from_fn(|i| turned[i] + transform.translation[i])
}

#[track_caller]
pub fn assert_near(actual: Point3, expected: Point3, what: &str) {
    let is_near = actual.iter().zip(expected).all(|(a, b)| (a - b).abs() < 1e-9);
    assert!(is_near, "{what}: {actual:?} instead of {expected:?}");
}
