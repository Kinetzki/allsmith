use std::sync::Mutex;

use allsmith_doc_model::{Point2, Point3};
use allsmith_kernel_proto::{
    CurveKind, EdgeInfo, Kernel, KernelError, KernelRequest, KernelResponse, PlacedState, ProjectedView, ViewRequest,
};
use glam::{DQuat, DVec3};

use super::{Model, TestPart, state};

type Answer = Box<dyn Fn(&ViewRequest) -> Option<Result<KernelResponse, KernelError>> + Send + Sync>;

/// Projects every edge as the contract of `ViewRequest` says, without hiding any.
pub struct FakeKernel {
    edges: Vec<Vec<EdgeInfo>>,
    pub cut_faces: Vec<Vec<Vec<Point3>>>,
    /// Answers instead of the projection when it returns something.
    pub answer: Answer,
    pub requests: Mutex<Vec<(Vec<PlacedState>, ViewRequest)>>,
}

impl FakeKernel {
    pub fn of(model: &Model) -> Self {
        let edges_of = |part: &TestPart| part.topology.bodies.iter().flat_map(|body| body.edges.clone()).collect();
        Self {
            edges: model.parts.iter().map(edges_of).collect(),
            cut_faces: Vec::new(),
            answer: Box::new(|_| None),
            requests: Mutex::default(),
        }
    }

    pub fn views(&self) -> Vec<ViewRequest> {
        self.requests.lock().unwrap().iter().map(|(_, view)| *view).collect()
    }
}

impl Kernel for FakeKernel {
    fn call(&self, request: KernelRequest) -> Result<KernelResponse, KernelError> {
        let KernelRequest::ProjectView { items, view } = request else { panic!("unexpected request") };
        self.requests.lock().unwrap().push((items.clone(), view));
        if let Some(answer) = (self.answer)(&view) {
            return answer;
        }
        let (toward_viewer, up) = (DVec3::from_array(view.toward_viewer), DVec3::from_array(view.up));
        let right = up.cross(toward_viewer);
        let flat = |point: DVec3| -> Point2 { [point.dot(right), point.dot(up)] };
        let mut visible = Vec::new();
        for item in &items {
            let index = (0..self.edges.len()).find(|index| state(*index) == item.state).expect("a known state");
            let rotation = DQuat::from_array(item.transform.rotation);
            let translation = DVec3::from_array(item.transform.translation);
            for edge in &self.edges[index] {
                visible.push(points(edge).into_iter().map(|point| flat(rotation * point + translation)).collect());
            }
        }
        let flat_loop = |outline: &Vec<Point3>| outline.iter().map(|p| flat(DVec3::from_array(*p))).collect();
        let cut_faces = if view.section.is_some() { self.cut_faces.as_slice() } else { &[] };
        let cut_faces = cut_faces.iter().map(|loops| loops.iter().map(flat_loop).collect()).collect();
        Ok(KernelResponse::View(ProjectedView { visible, cut_faces, ..ProjectedView::default() }))
    }
}

fn points(edge: &EdgeInfo) -> Vec<DVec3> {
    let (CurveKind::Circle, Some(radius)) = (edge.curve, edge.radius) else {
        return vec![DVec3::from_array(edge.start), DVec3::from_array(edge.end)];
    };
    let (centre, x) = (DVec3::from_array(edge.origin), DVec3::from_array(edge.x_direction));
    let y = DVec3::from_array(edge.direction).cross(x);
    let from = DVec3::from_array(edge.start) - centre;
    let start = from.dot(y).atan2(from.dot(x));
    let at = |turned: f64| {
        let (sin, cos) = (start + turned).sin_cos();
        centre + (x * cos + y * sin) * radius
    };
    let turn = edge.length / radius;
    let ends_at_end = at(turn).distance(DVec3::from_array(edge.end)) < 1e-6;
    let turn = if ends_at_end { turn } else { -turn };
    (0..=72).map(|step| at(turn * f64::from(step) / 72.0)).collect()
}
