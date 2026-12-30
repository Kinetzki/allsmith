//! Boards to make cases for.

use allsmith_doc_model::{EntityId, Point2};
use allsmith_part_templates::{BoardComponent, BoardShape, Bulk, CaseChoices, CasePlan, MountingHole, plan_case};
use allsmith_sketch_outline::{Curve, Loop, Segment};

pub fn chain(segments: impl IntoIterator<Item = Segment>) -> Loop {
    let curve = |segment| Curve { entity: EntityId::new(), segment };
    Loop { curves: segments.into_iter().map(curve).collect() }
}

/// Straight lines from corner to corner.
pub fn lines(corners: &[Point2]) -> Loop {
    let next = corners.iter().cycle().skip(1);
    chain(corners.iter().zip(next).map(|(start, end)| Segment::line(*start, *end)))
}

/// 50 × 30 mm.
pub fn rectangle() -> Loop {
    lines(&[[0.0, 0.0], [50.0, 0.0], [50.0, 30.0], [0.0, 30.0]])
}

pub fn rounded_rectangle(radius: f64) -> Loop {
    let (near, [right, top]) = (radius * (1.0 - 0.5_f64.sqrt()), [50.0 - radius, 30.0 - radius]);
    let [far_right, far_top] = [50.0 - near, 30.0 - near];
    chain([
        Segment::line([radius, 0.0], [right, 0.0]),
        Segment::through([right, 0.0], [far_right, near], [50.0, radius]),
        Segment::line([50.0, radius], [50.0, top]),
        Segment::through([50.0, top], [far_right, far_top], [right, 30.0]),
        Segment::line([right, 30.0], [radius, 30.0]),
        Segment::through([radius, 30.0], [near, far_top], [0.0, top]),
        Segment::line([0.0, top], [0.0, radius]),
        Segment::through([0.0, radius], [near, near], [radius, 0.0]),
    ])
}

pub fn l_shape() -> Loop {
    lines(&[[0.0, 0.0], [50.0, 0.0], [50.0, 15.0], [20.0, 15.0], [20.0, 30.0], [0.0, 30.0]])
}

/// With a notch of this width in the middle of its upper side, 10 mm deep.
pub fn notched(width: f64) -> Loop {
    let (left, right) = (25.0 - width / 2.0, 25.0 + width / 2.0);
    let notch = [[right, 30.0], [right, 20.0], [left, 20.0], [left, 30.0]];
    lines(&[&[[0.0, 0.0], [50.0, 0.0], [50.0, 30.0]], &notch[..], &[[0.0, 30.0]]].concat())
}

pub fn bare(outline: Loop) -> BoardShape {
    BoardShape { outline, thickness: 1.6, holes: Vec::new(), components: Vec::new() }
}

/// 50 × 30 mm with four holes, 4 mm away from the edges.
pub fn with_holes(diameter: f64) -> BoardShape {
    let places = [[4.0, 4.0], [46.0, 4.0], [46.0, 26.0], [4.0, 26.0]];
    let hole = |(number, at)| MountingHole { name: format!("H{number}"), at, diameter };
    BoardShape { holes: (1..).zip(places).map(hole).collect(), ..bare(rectangle()) }
}

/// A box of this size around its place, on the upper side.
pub fn component(name: &str, at: Point2, [width, depth, height]: [f64; 3]) -> BoardComponent {
    let bulk = Bulk { low: [-width / 2.0, -depth / 2.0], high: [width / 2.0, depth / 2.0], height };
    BoardComponent { name: name.to_owned(), at, angle: 0.0, above: Some(bulk), below: None, is_guess: false }
}

/// The same hanging below the board.
pub fn hanging(name: &str, at: Point2, size: [f64; 3]) -> BoardComponent {
    let component = component(name, at, size);
    BoardComponent { below: component.above, above: None, ..component }
}

pub fn plan(board: &BoardShape, choices: &CaseChoices) -> CasePlan {
    plan_case(board, choices).unwrap_or_else(|error| panic!("{error}"))
}

/// What nobody has chosen anything about.
pub fn suggested(board: &BoardShape) -> CasePlan {
    plan(board, &CaseChoices::default())
}

pub fn refused(board: &BoardShape, choices: &CaseChoices) -> String {
    plan_case(board, choices).unwrap_err().to_string()
}
