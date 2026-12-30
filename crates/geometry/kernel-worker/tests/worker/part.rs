//! A part built step by step. Its ids are numbered, so the same steps give the same names.

use std::{cell::RefCell, rc::Rc};

use allsmith_doc_model::{
    BodyId, EntityId, Feature, FeatureId, FeatureKind, PlaneRef, Point2, ShapeRef, Sketch, SketchEntity,
    SketchGeometry, Transform,
};
use allsmith_kernel_proto::{
    BodyMesh, EdgeInfo, FaceInfo, KernelError, KernelRequest, KernelResponse, PlacedState, SketchPlane, StateId,
    SurfaceKind, Tolerance, Topology,
};
use kernel_worker::Worker;
use uuid::Uuid;

pub const GROUND: PlaneRef = PlaneRef::Xy { offset: 0.0 };

type Answer = Result<KernelResponse, KernelError>;

/// Several parts may share one kernel, so state ids are numbered here.
#[derive(Clone)]
pub struct Kernel {
    call: Rc<RefCell<dyn FnMut(KernelRequest) -> Answer>>,
    states: Rc<RefCell<u64>>,
}

impl Kernel {
    pub fn new(call: impl FnMut(KernelRequest) -> Answer + 'static) -> Self {
        Self { call: Rc::new(RefCell::new(call)), states: Rc::default() }
    }

    pub fn call(&self, request: KernelRequest) -> Answer {
        (self.call.borrow_mut())(request)
    }

    fn next_state(&self) -> StateId {
        *self.states.borrow_mut() += 1;
        let mut id = [0; 32];
        id[..8].copy_from_slice(&self.states.borrow().to_le_bytes());
        StateId(id)
    }
}

impl Default for Kernel {
    fn default() -> Self {
        let mut worker = Worker::default();
        Self::new(move |request| worker.handle(request))
    }
}

pub struct Part {
    pub kernel: Kernel,
    pub state: Option<StateId>,
    /// Where the last sketch lies.
    pub plane: Option<SketchPlane>,
    ids: u128,
}

impl Part {
    pub fn new() -> Self {
        Self::on(&Kernel::default())
    }

    pub fn on(kernel: &Kernel) -> Self {
        Self { kernel: kernel.clone(), state: None, plane: None, ids: 0 }
    }

    fn id(&mut self) -> Uuid {
        self.ids += 1;
        Uuid::from_u128(self.ids)
    }

    /// Adds steps without shifting the ids of those that follow.
    pub fn insert(&mut self, steps: impl FnOnce(&mut Self)) {
        let next = std::mem::replace(&mut self.ids, 1_000_000);
        steps(self);
        self.ids = next;
    }

    pub fn try_import(&mut self, kind: FeatureKind, import: Option<Vec<u8>>) -> Result<FeatureId, KernelError> {
        let id = FeatureId(self.id());
        let feature = Box::new(Feature { id, ..Feature::new(kind) });
        let output = self.kernel.next_state();
        let built = self.kernel.call(KernelRequest::Build { input: self.state, output, feature, import })?;
        if let KernelResponse::Built { sketch_plane: Some(plane), .. } = built {
            self.plane = Some(plane);
        }
        self.state = Some(output);
        Ok(id)
    }

    pub fn try_add(&mut self, kind: FeatureKind) -> Result<FeatureId, KernelError> {
        self.try_import(kind, None)
    }

    pub fn add(&mut self, kind: FeatureKind) -> FeatureId {
        self.try_add(kind).unwrap()
    }

    pub fn sketch(&mut self, plane: PlaneRef, draw: impl FnOnce(&mut Drawing)) -> FeatureId {
        self.sketch_with(plane, draw).0
    }

    /// The sketch too, for what else can be made of it.
    pub fn sketch_with(&mut self, plane: PlaneRef, draw: impl FnOnce(&mut Drawing)) -> (FeatureId, Sketch) {
        let mut drawing = Drawing { entities: Vec::new(), part: self };
        draw(&mut drawing);
        let sketch = Sketch { plane, entities: drawing.entities, constraints: vec![] };
        (self.add(FeatureKind::Sketch { sketch: sketch.clone() }), sketch)
    }

    pub fn topology(&self) -> Topology {
        match self.kernel.call(KernelRequest::Topology { state: self.state.unwrap() }).unwrap() {
            KernelResponse::Topology(topology) => topology,
            other => panic!("{other:?}"),
        }
    }

    pub fn meshes(&self, linear: f64, angular: f64) -> Vec<BodyMesh> {
        let tolerance = Tolerance { linear, angular };
        match self.kernel.call(KernelRequest::Tessellate { state: self.state.unwrap(), tolerance }).unwrap() {
            KernelResponse::Meshes(meshes) => meshes,
            other => panic!("{other:?}"),
        }
    }

    pub fn volume(&self) -> f64 {
        self.topology().bodies.iter().map(|body| body.volume).sum()
    }

    pub fn placed(&self, name: &str, translation: [f64; 3]) -> PlacedState {
        let transform = Transform { translation, ..Transform::IDENTITY };
        PlacedState { name: name.into(), state: self.state.unwrap(), transform }
    }

    /// The only face that fits.
    pub fn face(&self, fits: impl Fn(&FaceInfo) -> bool) -> FaceInfo {
        let faces = self.topology().bodies.into_iter().flat_map(|body| body.faces);
        only(faces.filter(|face| fits(face)).collect())
    }

    /// The only edge that fits.
    pub fn edge(&self, fits: impl Fn(&EdgeInfo) -> bool) -> EdgeInfo {
        let edges = self.topology().bodies.into_iter().flat_map(|body| body.edges);
        only(edges.filter(|edge| fits(edge)).collect())
    }

    pub fn face_facing(&self, direction: [f64; 3]) -> ShapeRef {
        self.face(|face| face.surface == SurfaceKind::Plane && near(face.direction, direction)).reference
    }

    pub fn edge_at(&self, middle: [f64; 3]) -> ShapeRef {
        self.edge(|edge| near(edge.origin, middle)).reference
    }
}

fn only<T: std::fmt::Debug>(mut found: Vec<T>) -> T {
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

pub fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6)
}

pub fn first_body(feature: FeatureId) -> BodyId {
    BodyId { feature, index: 0 }
}

pub struct Drawing<'a> {
    entities: Vec<SketchEntity>,
    part: &'a mut Part,
}

impl Drawing<'_> {
    fn add(&mut self, geometry: SketchGeometry, construction: bool) -> EntityId {
        let id = EntityId(self.part.id());
        self.entities.push(SketchEntity { id, construction, ..SketchEntity::new(geometry) });
        id
    }

    pub fn point(&mut self, at: Point2) -> EntityId {
        self.add(SketchGeometry::Point { at }, false)
    }

    pub fn line(&mut self, start: Point2, end: Point2) -> EntityId {
        let (start, end) = (self.point(start), self.point(end));
        self.add(SketchGeometry::Line { start, end }, false)
    }

    pub fn axis(&mut self, start: Point2, end: Point2) -> EntityId {
        let (start, end) = (self.point(start), self.point(end));
        self.add(SketchGeometry::Line { start, end }, true)
    }

    pub fn arc(&mut self, center: Point2, start: Point2, end: Point2) -> EntityId {
        let (center, start, end) = (self.point(center), self.point(start), self.point(end));
        self.add(SketchGeometry::Arc { center, start, end }, false)
    }

    pub fn circle(&mut self, center: Point2, radius: f64) -> EntityId {
        let center = self.point(center);
        self.add(SketchGeometry::Circle { center, radius }, false)
    }

    /// Neighbouring lines share their corner, as the app draws them.
    pub fn polygon(&mut self, corners: &[Point2]) -> Vec<EntityId> {
        let points: Vec<EntityId> = corners.iter().map(|at| self.point(*at)).collect();
        let next = points.iter().cycle().skip(1);
        points
            .iter()
            .zip(next)
            .map(|(start, end)| self.add(SketchGeometry::Line { start: *start, end: *end }, false))
            .collect()
    }

    pub fn rectangle(&mut self, [x0, y0]: Point2, [x1, y1]: Point2) -> Vec<EntityId> {
        self.polygon(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]])
    }
}
