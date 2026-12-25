//! Answers what is under a point of a flat scene.

use std::{collections::HashSet, sync::Arc};

use glam::DVec2;

use super::{Names, ShownPiece, index::points};

/// A stroke that looks thinner than this is hard to hit. All of these are CSS pixels.
const THIN: f64 = 5.0;

/// How close to the middle of a thin stroke is close enough.
const REACH: f64 = 4.0;

/// Something this wide can still be hit beside a thin stroke that runs through its middle.
const WIDE: f64 = 24.0;

/// How far a place may lie outside of a triangle, as a share of its size. Closes the seams between neighbours.
const SEAM: f64 = 1e-9;

struct Hit<'a> {
    item: &'a str,
    /// The place in the drawing order: the piece, whether it is a stroke, which lie above the triangles, and which.
    level: (usize, bool, u32),
    /// Millimetres to what is drawn, 0 on it.
    distance: f64,
    is_thin: bool,
    is_wide: bool,
}

/// How large a pixel is, in millimetres.
#[derive(Clone, Copy)]
pub(super) struct PixelSize {
    pub css: f64,
    /// No stroke is drawn thinner than this.
    pub device: f64,
}

/// The items at a place, each once, in this order:
///
/// 1. What the place lies on, the uppermost first, down to the first thing that is `WIDE` or wider, such as a copper
///    area, the body of a symbol or a large pad.
/// 2. Strokes that look thinner than `THIN` and whose middle is within `REACH`, the nearest first. It does not matter
///    whether they are drawn above or below the wide thing.
/// 3. The wide thing and whatever else the place lies on, the uppermost first.
///
/// So a track is found on an area, a wire beside a symbol and a pin beside a body without having to aim. A small pad
/// is found under the end of a thin track wherever the track does not cover it, and a large one wherever the track
/// is not within `REACH`. What belongs to no item or was lifted neither is found nor hides anything.
pub(super) fn pick(pieces: &[Arc<ShownPiece>], lifted: &Names, place: DVec2, pixel: PixelSize) -> Vec<String> {
    let mut hits = Vec::new();
    for (position, shown) in pieces.iter().enumerate() {
        add_triangles(position, shown, place, pixel, &mut hits);
        add_strokes(position, shown, place, pixel, &mut hits);
    }
    hits.retain(|hit| !lifted.contains(hit.item));
    let uppermost_wide = hits.iter().filter(|hit| hit.is_wide).map(|hit| hit.level).max();
    let group = |hit: &Hit| match hit.distance == 0.0 && Some(hit.level) > uppermost_wide {
        true => 1,
        false if hit.is_thin => 2,
        false => 3,
    };
    hits.sort_by(|a, b| group(a).cmp(&group(b)).then(a.distance.total_cmp(&b.distance)).then(b.level.cmp(&a.level)));
    let mut found = HashSet::new();
    hits.iter().filter(|hit| found.insert(hit.item)).map(|hit| hit.item.to_owned()).collect()
}

fn add_triangles<'a>(position: usize, shown: &'a ShownPiece, place: DVec2, pixel: PixelSize, hits: &mut Vec<Hit<'a>>) {
    let (piece, index) = (&shown.piece, shown.index());
    index.triangles_at(place, |number| {
        let [item] = piece.triangle_items[number as usize];
        if let Some(name) = piece.item(item)
            && is_inside(place, points(piece, &piece.triangles[number as usize]).map(|corner| corner.as_dvec2()))
        {
            let is_wide = index.breadth(item) >= WIDE * pixel.css;
            hits.push(Hit { item: name, level: (position, false, number), distance: 0.0, is_thin: false, is_wide });
        }
    });
}

fn add_strokes<'a>(position: usize, shown: &'a ShownPiece, place: DVec2, pixel: PixelSize, hits: &mut Vec<Hit<'a>>) {
    let piece = &shown.piece;
    shown.index().strokes_near(place, REACH * pixel.css, |number| {
        let [item] = piece.stroke_items[number as usize];
        let Some(name) = piece.item(item) else { return };
        let [x1, y1, x2, y2, width] = piece.strokes[number as usize].map(f64::from);
        let width = width.max(pixel.device);
        let (is_thin, is_wide) = (width < THIN * pixel.css, width >= WIDE * pixel.css);
        let from_middle = distance(place, DVec2::new(x1, y1), DVec2::new(x2, y2));
        if from_middle <= width / 2.0 || is_thin && from_middle <= REACH * pixel.css {
            let distance = (from_middle - width / 2.0).max(0.0);
            hits.push(Hit { item: name, level: (position, true, number), distance, is_thin, is_wide });
        }
    });
}

fn is_inside(place: DVec2, [a, b, c]: [DVec2; 3]) -> bool {
    let area = (b - a).perp_dot(c - a);
    let share = |from: DVec2, to: DVec2| (to - from).perp_dot(place - from) / area;
    area != 0.0 && [share(a, b), share(b, c), share(c, a)].iter().all(|share| *share >= -SEAM)
}

/// From a place to the nearest point of a line.
fn distance(place: DVec2, start: DVec2, end: DVec2) -> f64 {
    let along = end - start;
    let share =
        if along == DVec2::ZERO { 0.0 } else { ((place - start).dot(along) / along.length_squared()).clamp(0.0, 1.0) };
    place.distance(start + along * share)
}
