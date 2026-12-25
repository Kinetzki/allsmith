//! Boards without a project around them.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

use allsmith_board_solid::{BoardSolid, Body, ComponentSolid, Loading, ShapeFiles, Shapes, Source};
use allsmith_doc_model::{EntityId, Point2, Point3, Transform};
use allsmith_electronics_model::{
    Angle, BoardId, ComponentId, ComponentModel, Footprint, Length, Point, Presence, Ratio, Side,
};
use allsmith_electronics_state::{FootprintOwner, PlacedFootprint};
use allsmith_kernel_proto::{
    BodyTopology, ExchangeFormat, Kernel, KernelRequest, KernelResponse, PlacedState, StateId, Topology,
};
use allsmith_sketch_outline::{Curve, Loop, Region, Segment};
use glam::{DQuat, DVec3};
use sha2::{Digest, Sha256};

use crate::worker::RealWorker;

pub const THICKNESS: Length = Length::from_um(1_600);

/// A project with one board.
pub struct Bench {
    pub worker: Arc<RealWorker>,
    pub files: Arc<Files>,
    pub shapes: Shapes,
    pub board: BoardId,
    pub outline: Region,
    pub thickness: Length,
    pub footprints: Vec<Arc<PlacedFootprint>>,
}

impl Bench {
    pub fn new(outline: Region, footprints: impl IntoIterator<Item = PlacedFootprint>) -> Self {
        let (worker, files) = (Arc::new(RealWorker::default()), Arc::new(Files::default()));
        Self {
            shapes: Shapes::new(worker.clone(), files.clone()),
            worker,
            files,
            board: BoardId::new(),
            outline,
            thickness: THICKNESS,
            footprints: footprints.into_iter().map(Arc::new).collect(),
        }
    }

    /// 100 by 100 mm.
    pub fn with(footprints: impl IntoIterator<Item = PlacedFootprint>) -> Self {
        Self::new(Region::new(&rectangle([0.0, 0.0], [100.0, 100.0]), &[]), footprints)
    }

    /// The same project after it was closed and opened again.
    pub fn reopened(self) -> Self {
        let shapes = Shapes::new(self.worker.clone(), self.files.clone());
        Self { shapes, ..self }
    }

    pub fn solid(&self) -> BoardSolid {
        self.solid_after(None)
    }

    pub fn solid_after(&self, previous: Option<&BoardSolid>) -> BoardSolid {
        let Self { board, outline, thickness, footprints, .. } = self;
        let source = Source { board: *board, outline, thickness: *thickness, footprints };
        BoardSolid::new(source, &self.shapes, previous).unwrap()
    }

    pub fn want(&self) {
        self.shapes.want([(self.board, self.footprints.as_slice())]);
    }

    /// Says how many shapes were loaded or found unusable.
    pub fn load_all(&self) -> usize {
        self.want();
        let changes =
            std::iter::repeat_with(|| self.shapes.load_next()).take_while(|loading| *loading != Loading::Done);
        changes.inspect(|loading| assert_eq!(*loading, Loading::Changed { boards: vec![self.board] })).count()
    }

    /// The plate as the kernel builds and describes it.
    pub fn built(&self, board: &BoardSolid) -> BodyTopology {
        let state = board.plate.solid.state;
        board.restore(&[state], &self.shapes).unwrap();
        topology(&*self.worker, state).bodies.remove(0)
    }

    /// A STEP file of a block, made by the kernel. The middle of its underside is the origin.
    pub fn block(&self, [x, y, z]: [f64; 3]) -> Vec<u8> {
        let outline = Region::new(&rectangle([-x / 2.0, -y / 2.0], [x / 2.0, y / 2.0]), &[]);
        let source = Source { board: BoardId::new(), outline: &outline, thickness: length(z), footprints: &[] };
        let block = BoardSolid::new(source, &self.shapes, None).unwrap();
        let state = block.plate.solid.state;
        block.restore(&[state], &self.shapes).unwrap();
        // This is no work that a test asked for.
        self.worker.made();
        step(&*self.worker, vec![PlacedState { name: "Block".into(), state, transform: Transform::IDENTITY }])
    }
}

pub fn topology(kernel: &dyn Kernel, state: StateId) -> Topology {
    match kernel.call(KernelRequest::Topology { state }).unwrap() {
        KernelResponse::Topology(topology) => topology,
        other => panic!("{other:?}"),
    }
}

pub fn step(kernel: &dyn Kernel, items: Vec<PlacedState>) -> Vec<u8> {
    match kernel.call(KernelRequest::Export { items, format: ExchangeFormat::Step }).unwrap() {
        KernelResponse::File(file) => file,
        other => panic!("{other:?}"),
    }
}

/// What a project and KiCad's folder hold, by the names in the footprints.
#[derive(Default)]
pub struct Files {
    pub steps: Mutex<BTreeMap<String, Vec<u8>>>,
    pub prepared: Mutex<BTreeMap<String, Vec<u8>>>,
}

impl Files {
    pub fn add(&self, name: &str, file: Vec<u8>) {
        self.steps.lock().unwrap().insert(name.into(), file);
    }
}

impl ShapeFiles for Files {
    fn content(&self, shape: &ComponentModel) -> Result<Option<String>, String> {
        let digest = |file: &Vec<u8>| format!("{:?}", <[u8; 32]>::from(Sha256::digest(file)));
        Ok(self.steps.lock().unwrap().get(&shape.file).map(digest))
    }

    fn step(&self, shape: &ComponentModel) -> Result<Vec<u8>, String> {
        self.steps.lock().unwrap().get(&shape.file).cloned().ok_or_else(|| "it is gone".into())
    }

    fn prepared(&self, name: &str) -> Option<Vec<u8>> {
        self.prepared.lock().unwrap().get(name).cloned()
    }

    fn keep_prepared(&self, name: &str, form: &[u8]) {
        self.prepared.lock().unwrap().insert(name.into(), form.to_vec());
    }
}

/// A component on the front.
pub fn placed(footprint: Footprint, x: f64, y: f64) -> PlacedFootprint {
    PlacedFootprint {
        owner: FootprintOwner::Component(ComponentId::new()),
        reference: String::new(),
        value: String::new(),
        nets: vec![None; footprint.pads.len()],
        footprint: Arc::new(footprint),
        at: point(x, y),
        angle: Angle::ZERO,
        side: Side::Front,
        is_placed: true,
        is_locked: false,
        is_fitted: true,
        presence: Presence::default(),
        reference_place: None,
        value_place: None,
        copper_layers: 2,
    }
}

/// A 3D shape at the origin of its footprint.
pub fn model(file: &str) -> ComponentModel {
    ComponentModel {
        file: file.into(),
        copy: None,
        offset: [Length::ZERO; 3],
        rotation: [Angle::ZERO; 3],
        scale: [Ratio::ONE; 3],
    }
}

pub fn point(x: f64, y: f64) -> Point {
    Point::try_from([x, y]).unwrap()
}

pub fn length(mm: f64) -> Length {
    Length::try_from(mm).unwrap()
}

pub fn line(segments: impl IntoIterator<Item = Segment>) -> Loop {
    Loop { curves: segments.into_iter().map(|segment| Curve { entity: EntityId::new(), segment }).collect() }
}

pub fn polygon(corners: &[Point2]) -> Loop {
    line(corners.iter().zip(corners.iter().cycle().skip(1)).map(|(from, to)| Segment::line(*from, *to)))
}

pub fn rectangle([left, front]: Point2, [right, back]: Point2) -> Loop {
    polygon(&[[left, front], [right, front], [right, back], [left, back]])
}

pub fn circle(center: Point2, radius: f64) -> Loop {
    line([Segment::circle(center, radius)])
}

/// The lowest and highest corner of these bodies as they are shown, in whole micrometres.
pub fn extent(bodies: &[Body]) -> [[i64; 3]; 2] {
    let corners = bodies.iter().flat_map(|Body { solid, transform }| {
        let rotation = DQuat::from_array(transform.rotation);
        let positions = solid.shape.mesh().positions.as_chunks::<3>().0;
        positions.iter().map(move |at| {
            let at = rotation * DVec3::from_array(at.map(f64::from)) + DVec3::from_array(transform.translation);
            at.to_array()
        })
    });
    let start = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    let [low, high] = corners.fold(start, |[low, high], at: Point3| {
        [[0, 1, 2].map(|axis| low[axis].min(at[axis])), [0, 1, 2].map(|axis| high[axis].max(at[axis]))]
    });
    [low, high].map(|corner| corner.map(|mm| (mm * 1e3).round() as i64))
}

pub fn component<'a>(board: &'a BoardSolid, placed: &PlacedFootprint) -> &'a Arc<ComponentSolid> {
    board.components.iter().find(|component| component.owner == placed.owner).expect("the component has a body")
}
