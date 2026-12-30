//! A model source and a wireframe kernel, both small enough to check by hand.

mod kernel;
mod parts;
mod shapes;

pub use kernel::FakeKernel;
pub use parts::{block, trough, wedge};
pub use shapes::{arc, cylinder, edge_ref, face as shape_face, face_ref, line, plane, topology};

use std::collections::BTreeMap;

use allsmith_doc_model::{
    AssemblyId, Dimension, DimensionKind, DimensionTarget, DisplayUnits, Drawing, DrawingId, DrawingView, Feature,
    InstanceId, ModelRef, PartId, Point2, Point3, ShapeRef, Sheet, TitleBlock, Transform, ViewDirection, ViewId,
    ViewKind, ViewSide,
};
use allsmith_drawing_engine::{ListedPart, ModelSource, PlacedPart, render};
use allsmith_kernel_proto::{StateId, Topology};
use allsmith_sheet_model::{CuttingLine, DimensionOutcome, RenderedSheet, RenderedView, TextPiece, ViewOutcome};
use uuid::Uuid;

pub struct TestPart {
    pub instance: Option<InstanceId>,
    pub topology: Topology,
    pub transform: Transform,
}

/// One model made of the given parts. The state id of a part is its position.
#[derive(Default)]
pub struct Model {
    pub parts: Vec<TestPart>,
    /// The steps of each part.
    pub features: Vec<Feature>,
    /// How far an instance goes until the model is fully apart.
    pub ways: BTreeMap<InstanceId, Point3>,
    pub listed: Vec<ListedPart>,
    /// Of the parts, those that others hide completely.
    pub hidden: Vec<usize>,
    pub error: Option<String>,
}

impl Model {
    pub fn part(topology: Topology) -> Self {
        let part = TestPart { instance: None, topology, transform: Transform::IDENTITY };
        Self { parts: vec![part], ..Self::default() }
    }
}

impl ModelSource for Model {
    fn placed_parts(&self, _model: ModelRef, exploded: f64) -> Result<Vec<PlacedPart<'_>>, String> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        let parts = self.parts.iter().enumerate().map(|(index, part)| {
            let way = part.instance.and_then(|instance| self.ways.get(&instance)).copied().unwrap_or_default();
            let mut transform = part.transform;
            for (along, way) in transform.translation.iter_mut().zip(way) {
                *along += way * exploded;
            }
            let (instance, topology, features) = (part.instance, &part.topology, &self.features);
            PlacedPart { instance, name: "part", state: state(index), topology, features, transform }
        });
        Ok(parts.collect())
    }

    fn listed_parts(&self, _assembly: AssemblyId) -> Result<Vec<ListedPart>, String> {
        self.error.clone().map_or_else(|| Ok(self.listed.clone()), Err)
    }
}

pub fn state(index: usize) -> StateId {
    StateId([index as u8; 32])
}

pub fn render_with(drawing: &Drawing, model: &Model) -> (RenderedSheet, FakeKernel) {
    let kernel = FakeKernel::of(model);
    (render(drawing, DisplayUnits::Millimeters, model, &kernel).unwrap(), kernel)
}

pub fn drawing(views: Vec<DrawingView>, dimensions: Vec<Dimension>) -> Drawing {
    Drawing {
        id: DrawingId::new(),
        name: "test".to_owned(),
        sheet: Sheet::default(),
        title_block: TitleBlock::default(),
        views,
        dimensions,
        notes: vec![],
        parts_list: false,
    }
}

pub fn view_id(number: u128) -> ViewId {
    ViewId(Uuid::from_u128(number))
}

pub fn view(number: u128, position: Point2, kind: ViewKind) -> DrawingView {
    DrawingView { id: view_id(number), name: format!("view {number}"), ..DrawingView::new(kind, position) }
}

pub fn base(direction: ViewDirection) -> ViewKind {
    ViewKind::Base { model: ModelRef::Part(PartId(Uuid::nil())), direction, exploded: 0.0 }
}

pub fn exploded(direction: ViewDirection, exploded: f64) -> ViewKind {
    ViewKind::Base { model: ModelRef::Assembly(AssemblyId(Uuid::nil())), direction, exploded }
}

pub fn projected(parent: u128, side: ViewSide) -> ViewKind {
    ViewKind::Projected { parent: view_id(parent), side }
}

pub fn section(parent: u128, origin: [f64; 3], normal: [f64; 3]) -> ViewKind {
    ViewKind::Section { parent: view_id(parent), origin, normal }
}

pub fn dimension(view: u128, text_at: Point2, kind: DimensionKind) -> Dimension {
    Dimension::new(view_id(view), kind, text_at)
}

pub fn target(shape: ShapeRef) -> DimensionTarget {
    DimensionTarget { instance: None, shape }
}

pub fn distance(a: ShapeRef, b: ShapeRef) -> DimensionKind {
    DimensionKind::Linear { a: target(a), b: Some(target(b)) }
}

pub fn length(a: ShapeRef) -> DimensionKind {
    DimensionKind::Linear { a: target(a), b: None }
}

pub fn angle(a: ShapeRef, b: ShapeRef) -> DimensionKind {
    DimensionKind::Angle { a: target(a), b: target(b) }
}

pub fn diameter(edge: ShapeRef) -> DimensionKind {
    DimensionKind::Diameter { edge: target(edge) }
}

pub fn radial(edge: ShapeRef) -> DimensionKind {
    DimensionKind::Radial { edge: target(edge) }
}

pub fn visible(view: &RenderedView) -> &[Vec<Point2>] {
    match &view.outcome {
        ViewOutcome::Drawn { visible, .. } => visible,
        ViewOutcome::Failed { reason } => panic!("{} failed: {reason}", view.name),
    }
}

pub fn cutting_lines(view: &RenderedView) -> &[CuttingLine] {
    match &view.outcome {
        ViewOutcome::Drawn { cutting_lines, .. } => cutting_lines,
        ViewOutcome::Failed { reason } => panic!("{} failed: {reason}", view.name),
    }
}

pub fn failure(view: &RenderedView) -> &str {
    match &view.outcome {
        ViewOutcome::Drawn { .. } => panic!("{} was drawn", view.name),
        ViewOutcome::Failed { reason } => reason,
    }
}

/// Renders one dimension in a view of the given direction, centred at the sheet's origin.
pub fn dimension_in(direction: ViewDirection, model: &Model, text_at: Point2, kind: DimensionKind) -> DimensionOutcome {
    dimension_on(base(direction), model, text_at, kind)
}

pub fn dimension_on(shown: ViewKind, model: &Model, text_at: Point2, kind: DimensionKind) -> DimensionOutcome {
    let drawing = drawing(vec![view(1, [0.0, 0.0], shown)], vec![dimension(1, text_at, kind)]);
    let (sheet, _) = render_with(&drawing, model);
    match &sheet.views[0].outcome {
        ViewOutcome::Drawn { dimensions, .. } => dimensions[0].outcome.clone(),
        ViewOutcome::Failed { reason } => panic!("the view failed: {reason}"),
    }
}

pub fn value_and_text(outcome: &DimensionOutcome) -> (f64, &str) {
    match outcome {
        DimensionOutcome::Value { value, text, .. } => (*value, text),
        DimensionOutcome::Dangling { reason } => panic!("dangling: {reason}"),
    }
}

/// The rows of a text from top to bottom. Two numbers above each other are shown as `[+0.2|−0.1]`.
pub fn printed(outcome: &DimensionOutcome) -> Vec<String> {
    let DimensionOutcome::Value { rows, .. } = outcome else { panic!("{outcome:?}") };
    let shown = |piece: &TextPiece| match piece {
        TextPiece::Plain { text } => text.clone(),
        TextPiece::Stacked { upper, lower } => format!("[{upper}|{lower}]"),
    };
    rows.iter().map(|row| row.iter().map(shown).collect::<Vec<_>>().join(" ")).collect()
}

pub fn dangling(outcome: &DimensionOutcome) -> &str {
    match outcome {
        DimensionOutcome::Value { text, .. } => panic!("shows {text}"),
        DimensionOutcome::Dangling { reason } => reason,
    }
}

pub fn assert_close(actual: Point2, expected: Point2, what: &str) {
    let off = (actual[0] - expected[0]).hypot(actual[1] - expected[1]);
    assert!(off < 1e-6, "{what}: {actual:?} should be {expected:?}");
}
