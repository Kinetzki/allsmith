use allsmith_doc_model::{DimensionId, DisplayUnits, Point2, ProjectionAngle, Sheet, TitleBlock, ViewId};
use allsmith_sheet_model::{
    CuttingLine, CuttingLineEnd, DimensionOutcome, RenderedDimension, RenderedSheet, RenderedView, TextPiece,
    ViewOutcome,
};
use uuid::Uuid;

pub fn empty_sheet() -> RenderedSheet {
    RenderedSheet {
        sheet: Sheet::default(),
        units: DisplayUnits::Millimeters,
        title_block: TitleBlock::default(),
        views: Vec::new(),
        notes: Vec::new(),
        parts_list: None,
    }
}

pub fn sheet_with(views: Vec<RenderedView>) -> RenderedSheet {
    RenderedSheet { views, ..empty_sheet() }
}

pub fn view(name: &str, position: Point2, outcome: ViewOutcome) -> RenderedView {
    RenderedView { id: ViewId(Uuid::nil()), name: name.to_owned(), position, axes: None, outcome }
}

pub fn failed(reason: &str) -> ViewOutcome {
    ViewOutcome::Failed { reason: reason.to_owned() }
}

pub fn dimension(text_at: Point2, outcome: DimensionOutcome) -> RenderedDimension {
    RenderedDimension { id: DimensionId(Uuid::nil()), text_at, outcome }
}

pub fn plain(text: &str) -> TextPiece {
    TextPiece::Plain { text: text.to_owned() }
}

pub fn stacked(upper: &str, lower: &str) -> TextPiece {
    TextPiece::Stacked { upper: upper.to_owned(), lower: lower.to_owned() }
}

/// A value without lines and arrows.
pub fn size(text: &str, rows: Vec<Vec<TextPiece>>) -> DimensionOutcome {
    DimensionOutcome::Value { value: 8.0, text: text.to_owned(), rows, lines: vec![], arrows: vec![] }
}

/// An upright line whose arrows come from the right.
pub fn cutting_line(label: &str, [lower, upper]: [Point2; 2]) -> CuttingLine {
    let end = |[x, y]: Point2, inwards: f64| CuttingLineEnd {
        stroke: [[x, y], [x, y + inwards * 6.0]],
        shaft: [[x + 10.0, y], [x + 5.0, y]],
        head: [[x, y], [x + 5.0, y + 1.0], [x + 5.0, y - 1.0]],
        label_at: [x + 13.0, y],
    };
    CuttingLine {
        section: ViewId(Uuid::nil()),
        label: label.to_owned(),
        line: [lower, upper],
        ends: [end(lower, 1.0), end(upper, -1.0)],
    }
}

/// A 40 x 10 cut view at `scale` around (100, 200), with one of everything that can be drawn.
pub fn plate_at(scale: f64) -> RenderedSheet {
    let at = |x: f64, y: f64| [100.0 + x * scale, 200.0 + y * scale];
    let outline = vec![at(-20.0, -5.0), at(20.0, -5.0), at(20.0, 5.0), at(-20.0, 5.0), at(-20.0, -5.0)];
    let below = |x: f64| [100.0 + x, 180.0];
    let width = DimensionOutcome::Value {
        value: 40.0,
        text: "40".to_owned(),
        rows: vec![vec![plain("40")]],
        lines: vec![[below(-20.0 * scale), below(20.0 * scale)]],
        arrows: vec![[below(-20.0 * scale), [-1.0, 0.0]], [below(20.0 * scale), [1.0, 0.0]]],
    };
    let mut sheet = sheet_with(vec![view(
        "Front",
        [100.0, 200.0],
        ViewOutcome::Drawn {
            model_origin: at(-20.0, -5.0),
            placements: Default::default(),
            visible: vec![vec![at(0.0, 0.0), at(3.0, 1.0), at(4.0, 4.0)]],
            hidden: vec![vec![at(7.0, -5.0), at(7.0, 5.0)]],
            smooth: vec![],
            cut_faces: vec![vec![outline]],
            hatch: vec![[at(-20.0, -5.0), at(-10.0, 5.0)]],
            dimensions: vec![dimension([100.0, 180.0], width)],
            cutting_lines: vec![cutting_line("A", [[90.0, 182.0], [90.0, 218.0]])],
            notes: vec![],
            part_numbers: None,
        },
    )]);
    sheet.sheet = Sheet { width: 297.0, height: 420.0, scale, projection: ProjectionAngle::Third };
    sheet
}
