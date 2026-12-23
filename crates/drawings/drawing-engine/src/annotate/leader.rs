use glam::DVec2;

use super::{Annotation, TINY, text_box::TextBox};

/// A plain arrow from the text to each target, for shapes that the view shows end-on or that
/// offer no room for a dimension line.
pub fn leaders(text: &TextBox, targets: &[DVec2]) -> Annotation {
    let mut annotation = Annotation::default();
    for target in targets {
        let Some(toward) = direction(text.centre, *target) else { continue };
        connect(text, *target, &mut annotation);
        annotation.arrows.push([*target, toward]);
    }
    annotation
}

/// A line from the edge of the text to `end`, or nothing when the text already covers it.
pub fn connect(text: &TextBox, end: DVec2, annotation: &mut Annotation) {
    if let Some(toward) = direction(text.centre, end) {
        let start = text.reach(toward);
        if start < text.centre.distance(end) {
            annotation.lines.push([text.centre + toward * start, end]);
        }
    }
}

pub fn direction(from: DVec2, to: DVec2) -> Option<DVec2> {
    let offset = to - from;
    (offset.length() > TINY).then(|| offset.normalize())
}
