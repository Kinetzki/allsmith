//! The small axis cross in the lower left corner, as strokes in device pixels.

use bytemuck::{Pod, Zeroable};
use glam::{DMat4, DVec2, DVec3};

use crate::theme::{AXIS_X, AXIS_Y, AXIS_Z, Color};

/// CSS pixels.
const AXIS_LENGTH: f64 = 34.0;
const CORNER_DISTANCE: f64 = 58.0;
const LABEL_DISTANCE: f64 = 45.0;
const LABEL_SIZE: f64 = 4.0;
const AXIS_WIDTH: f64 = 2.5;
const LABEL_WIDTH: f64 = 1.6;

pub(super) const MAX_STROKES: usize = 11;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(super) struct Stroke {
    start: [f32; 2],
    end: [f32; 2],
    color: Color,
    width: f32,
}

type Glyph = &'static [[(f64, f64); 2]];

/// Letters as lines between points from -1 to 1, with Y pointing down.
const LETTER_X: Glyph = &[[(-0.8, -1.0), (0.8, 1.0)], [(0.8, -1.0), (-0.8, 1.0)]];
const LETTER_Y: Glyph = &[[(-0.8, -1.0), (0.0, 0.0)], [(0.8, -1.0), (0.0, 0.0)], [(0.0, 0.0), (0.0, 1.0)]];
const LETTER_Z: Glyph = &[[(-0.8, -1.0), (0.8, -1.0)], [(0.8, -1.0), (-0.8, 1.0)], [(-0.8, 1.0), (0.8, 1.0)]];

/// Farthest axis first, so nearer ones are drawn over it.
pub(super) fn strokes(view: &DMat4, picture_height: f64, pixel_ratio: f64) -> Vec<Stroke> {
    let center = DVec2::new(CORNER_DISTANCE, picture_height / pixel_ratio - CORNER_DISTANCE);
    let mut axes = [(DVec3::X, AXIS_X, LETTER_X), (DVec3::Y, AXIS_Y, LETTER_Y), (DVec3::Z, AXIS_Z, LETTER_Z)]
        .map(|(axis, color, letter)| (view.transform_vector3(axis), color, letter));
    axes.sort_by(|(a, ..), (b, ..)| a.z.total_cmp(&b.z));

    let mut strokes = Vec::with_capacity(MAX_STROKES);
    for (axis, color, letter) in axes {
        let direction = DVec2::new(axis.x, -axis.y);
        let mut add = |start: DVec2, end: DVec2, width: f64| {
            let [start, end] = [start, end].map(|point| (point * pixel_ratio).as_vec2().to_array());
            strokes.push(Stroke { start, end, color, width: (width * pixel_ratio) as f32 });
        };
        add(center, center + direction * AXIS_LENGTH, AXIS_WIDTH);
        // An axis that points at the viewer has no room for its letter.
        if direction.length() > 0.3 {
            let middle = center + direction * LABEL_DISTANCE;
            for line in letter {
                let [start, end] = line.map(|(x, y)| middle + DVec2::new(x, y) * LABEL_SIZE);
                add(start, end, LABEL_WIDTH);
            }
        }
    }
    strokes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Projection, StandardView, ViewSpec,
        camera::{Camera, Size},
    };

    fn axes_seen_from(from: StandardView) -> Vec<(Color, [f32; 2])> {
        let size = Size { width: 200.0, height: 200.0 };
        let spec = ViewSpec::Fit { from, projection: Projection::Orthographic };
        let lens = Camera::from_spec(&spec, &[], size).unwrap().lens([].into_iter(), size);
        let strokes = strokes(&lens.view, 200.0, 1.0);
        assert!(strokes.len() <= MAX_STROKES);
        strokes
            .into_iter()
            .filter(|stroke| stroke.width == AXIS_WIDTH as f32)
            .map(|stroke| {
                (stroke.color, [stroke.end[0] - stroke.start[0], stroke.end[1] - stroke.start[1]].map(f32::round))
            })
            .collect()
    }

    #[test]
    fn axes_point_where_the_view_shows_them() {
        let front = axes_seen_from(StandardView::Front);
        assert!(front.contains(&(AXIS_X, [34.0, 0.0])) && front.contains(&(AXIS_Z, [0.0, -34.0])), "{front:?}");
        let top = axes_seen_from(StandardView::Top);
        assert!(top.contains(&(AXIS_X, [34.0, 0.0])) && top.contains(&(AXIS_Y, [0.0, -34.0])), "{top:?}");
        assert_eq!(top.last(), Some(&(AXIS_Z, [0.0, 0.0])), "the axis toward the viewer is drawn last");
    }
}
