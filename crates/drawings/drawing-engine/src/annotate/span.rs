use allsmith_sheet_model::ARROW_LENGTH;
use glam::DVec2;

use super::{Annotation, TAIL};

/// A dimension line unrolled to one axis, from the first shape at 0 to the second at `length`.
/// Straight and curved dimension lines share it.
pub struct Span {
    segments: Vec<[f64; 2]>,
    /// Tips, and whether each points towards higher values.
    arrows: [(f64, bool); 2],
}

/// The part of the line that the text covers.
#[derive(Clone, Copy)]
pub struct Gap {
    pub start: f64,
    pub end: f64,
}

impl Gap {
    pub fn around(centre: f64, half: f64) -> Self {
        Self { start: centre - half, end: centre + half }
    }

    fn touches(&self, length: f64) -> bool {
        self.end > 0.0 && self.start < length
    }

    /// Whether the text would run over the end of a line it does not leave room on.
    pub fn collides(&self, length: f64) -> bool {
        self.touches(length) && (self.start < 0.0 || self.end > length)
    }
}

impl Span {
    /// Arrows sit between the shapes if they fit there, otherwise outside and pointing in.
    /// A text beyond the shapes gets the line extended to it.
    pub fn new(length: f64, gap: Option<Gap>) -> Self {
        let room = match gap {
            Some(gap) if gap.touches(length) => gap.start.min(length - gap.end),
            _ => length / 2.0,
        };
        let fits = room >= 1.25 * ARROW_LENGTH;
        let tail = if fits { 0.0 } else { TAIL };
        let (low, high) = (-tail, length + tail);
        let segments = match gap {
            None => vec![[low, high]],
            Some(gap) => vec![[low.min(gap.start), gap.start], [gap.end, high.max(gap.end)]],
        };
        Self {
            segments: segments.into_iter().filter(|[from, to]| to - from > 1e-6).collect(),
            arrows: [(0.0, !fits), (length, fits)],
        }
    }

    /// Bends the line onto the paper. `at` maps a position on it, and `step` is the longest
    /// piece that may be drawn straight.
    pub fn draw(&self, at: impl Fn(f64) -> DVec2, step: f64, annotation: &mut Annotation) {
        for [from, to] in &self.segments {
            let pieces = ((to - from) / step).ceil().max(1.0);
            let along = |piece: f64| at(from + (to - from) * piece / pieces);
            annotation.lines.extend((0..pieces as u32).map(|i| [along(f64::from(i)), along(f64::from(i + 1))]));
        }
        for (tip, forward) in self.arrows {
            let back = if forward { tip - ARROW_LENGTH } else { tip + ARROW_LENGTH };
            annotation.arrows.push([at(tip), (at(tip) - at(back)).normalize_or(DVec2::X)]);
        }
    }
}
