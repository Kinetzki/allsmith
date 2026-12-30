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
    hidden: Vec<usize>,
    pub cut_faces: Vec<Vec<Vec<Point3>>>,
    /// Answers instead of the projection when it returns something.
    pub answer: Answer,
    /// Answers instead of the places where things can be seen.
    pub seen: Option<Result<KernelResponse, KernelError>>,
    pub requests: Mutex<Vec<(Vec<PlacedState>, ViewRequest)>>,
    /// The views in which it was asked what can be seen.
    pub looked_at: Mutex<Vec<ViewRequest>>,
}

impl FakeKernel {
    pub fn of(model: &Model) -> Self {
        let edges_of = |part: &TestPart| part.topology.bodies.iter().flat_map(|body| body.edges.clone()).collect();
        Self {
            edges: model.parts.iter().map(edges_of).collect(),
            hidden: model.hidden.clone(),
            cut_faces: Vec::new(),
            answer: Box::new(|_| None),
            seen: None,
            requests: Mutex::default(),
            looked_at: Mutex::default(),
        }
    }

    pub fn views(&self) -> Vec<ViewRequest> {
        self.requests.lock().unwrap().iter().map(|(_, view)| *view).collect()
    }

    /// The lines of one item in the coordinates of the view.
    fn projected(&self, item: &PlacedState, view: &ViewRequest) -> Vec<Vec<Point2>> {
        let rotation = DQuat::from_array(item.transform.rotation);
        let translation = DVec3::from_array(item.transform.translation);
        let edges = self.edges[self.index_of(item)].iter();
        let moved = |point: DVec3| flat(view, rotation * point + translation);
        edges.map(|edge| points(edge).into_iter().map(moved).collect()).collect()
    }

    fn index_of(&self, item: &PlacedState) -> usize {
        (0..self.edges.len()).find(|index| state(*index) == item.state).expect("a known state")
    }

    /// Nine places in the middle half of what each group covers.
    fn sightings(&self, items: &[PlacedState], groups: &[u32], view: &ViewRequest) -> Vec<Vec<Point2>> {
        let count = groups.iter().max().map_or(0, |last| *last as usize + 1);
        let mut found = vec![Vec::new(); count];
        for (item, group) in items.iter().zip(groups) {
            if self.hidden.contains(&self.index_of(item)) {
                continue;
            }
            let points = self.projected(item, view).concat();
            let end = |axis: usize, pick: fn(f64, f64) -> f64| points.iter().map(|at| at[axis]).reduce(pick).unwrap();
            let place = |axis: usize, step: usize| {
                let (low, high) = (end(axis, f64::min), end(axis, f64::max));
                low + (high - low) * (step + 1) as f64 / 4.0
            };
            found[*group as usize].extend((0..9).map(|step| [place(0, step % 3), place(1, step / 3)]));
        }
        found
    }
}

fn flat(view: &ViewRequest, point: DVec3) -> Point2 {
    let (toward_viewer, up) = (DVec3::from_array(view.toward_viewer), DVec3::from_array(view.up));
    [point.dot(up.cross(toward_viewer)), point.dot(up)]
}

impl Kernel for FakeKernel {
    fn call(&self, request: KernelRequest) -> Result<KernelResponse, KernelError> {
        let (items, view) = match request {
            KernelRequest::ProjectView { items, view } => (items, view),
            KernelRequest::Sightings { items, groups, view } => {
                self.looked_at.lock().unwrap().push(view);
                let seen = || Ok(KernelResponse::Sightings(self.sightings(&items, &groups, &view)));
                return self.seen.clone().unwrap_or_else(seen);
            }
            other => panic!("{other:?}"),
        };
        self.requests.lock().unwrap().push((items.clone(), view));
        if let Some(answer) = (self.answer)(&view) {
            return answer;
        }
        let visible = items.iter().flat_map(|item| self.projected(item, &view)).collect();
        let flat_loop = |outline: &Vec<Point3>| outline.iter().map(|p| flat(&view, DVec3::from_array(*p))).collect();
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
