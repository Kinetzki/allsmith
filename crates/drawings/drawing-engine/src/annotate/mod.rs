//! Lines and arrows of a dimension on the paper, laid out around its text.

mod arc;
mod leader;
mod round;
mod span;
mod straight;
mod text_box;

pub use text_box::TextBox;

use allsmith_sheet_model::ARROW_LENGTH;
use glam::{DVec2, DVec3};

use crate::{
    measure::{Measurement, Subject},
    placement::PaperMap,
    view_frame::ViewFrame,
};
use round::PaperCircle;
use straight::End;

/// Space between a shape and its extension line.
const EXTENSION_GAP: f64 = 1.0;
const EXTENSION_OVERSHOOT: f64 = 2.0;
/// Length of the line behind an arrow that points inwards from outside.
const TAIL: f64 = 2.0 * ARROW_LENGTH;
/// Shapes smaller than this on paper have no usable direction.
const TINY: f64 = 1e-3;

/// How a view shows the model on paper.
pub struct PaperView {
    pub frame: ViewFrame,
    pub map: PaperMap,
    /// The direction that distances leave out. Isometric views have none.
    pub depth: Option<DVec3>,
    /// Whether the parts of an assembly are pulled apart in it.
    pub is_exploded: bool,
}

impl PaperView {
    pub fn point(&self, point: DVec3) -> DVec2 {
        self.map.point(self.frame.project(point))
    }

    fn vector(&self, vector: DVec3) -> DVec2 {
        self.frame.project(vector) * self.map.scale
    }

    pub fn points(&self, points: &[DVec3]) -> Vec<DVec2> {
        points.iter().map(|point| self.point(*point)).collect()
    }
}

/// Paper millimetres. An arrow is its tip and the unit direction it points in.
#[derive(Debug, Default)]
pub struct Annotation {
    pub lines: Vec<[DVec2; 2]>,
    pub arrows: Vec<[DVec2; 2]>,
}

pub fn annotate(measurement: &Measurement, view: &PaperView, text_at: DVec2) -> Annotation {
    let text = TextBox::around_rows(text_at, &measurement.rows);
    match &measurement.subject {
        Subject::Distance(ends) => {
            let [from, to] =
                ends.each_ref().map(|end| End { foot: view.point(end.foot), reach: view.points(&end.reach) });
            straight::between(&from, &to, &text)
        }
        Subject::Radius(circle) => round::radius(&PaperCircle::new(circle, view), &text),
        Subject::Diameter(circle) => round::diameter(&PaperCircle::new(circle, view), &text),
        Subject::Hole(circle) => round::callout(&PaperCircle::new(circle, view), &text),
        Subject::Angle(corner) => arc::around(corner, view, &text),
    }
}
