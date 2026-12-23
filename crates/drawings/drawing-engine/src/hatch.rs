use std::{collections::BTreeMap, f64::consts::FRAC_1_SQRT_2};

use allsmith_doc_model::Point2;
use glam::DVec2;

const DIRECTION: DVec2 = DVec2::new(FRAC_1_SQRT_2, FRAC_1_SQRT_2);
const ACROSS: DVec2 = DVec2::new(-FRAC_1_SQRT_2, FRAC_1_SQRT_2);

const WIDEST_SPACING: f64 = 3.0;
/// ISO 128 allows no closer parallel lines.
const CLOSEST_SPACING: f64 = 0.7;
const LINES_ACROSS_SMALL_VIEW: f64 = 15.0;
/// Keeps an absurdly large view from producing millions of lines.
const MAX_LINES: f64 = 2000.0;

/// Fills faces with 45° lines. Loops inside a face's outline are holes and stay empty.
///
/// Every face shares one set of lines, because separate cuts through one part must match.
pub fn hatch(faces: &[Vec<Vec<Point2>>]) -> Vec<[Point2; 2]> {
    let levels = faces.iter().flatten().flatten().map(|point| DVec2::from_array(*point).dot(ACROSS));
    let (low, high) = levels.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| (low.min(at), high.max(at)));
    let extent = high - low;
    if !extent.is_finite() || extent <= 0.0 {
        return Vec::new();
    }
    let spacing = (extent / LINES_ACROSS_SMALL_VIEW).clamp(CLOSEST_SPACING, WIDEST_SPACING).max(extent / MAX_LINES);
    let first_line = low + spacing / 2.0;
    faces.iter().flat_map(|loops| hatch_face(loops, first_line, spacing)).collect()
}

fn hatch_face(loops: &[Vec<Point2>], first_line: f64, spacing: f64) -> Vec<[Point2; 2]> {
    let mut crossings: BTreeMap<i64, Vec<f64>> = BTreeMap::new();
    for outline in loops {
        let points = outline.iter().map(|point| DVec2::from_array(*point));
        for (from, to) in points.clone().zip(points.cycle().skip(1)) {
            let (from, to) = if from.dot(ACROSS) <= to.dot(ACROSS) { (from, to) } else { (to, from) };
            let (low, high) = (from.dot(ACROSS), to.dot(ACROSS));
            // Counting the lower end but not the upper one makes a line through a shared corner
            // cross the outline once instead of twice.
            let first = ((low - first_line) / spacing).ceil() as i64;
            let end = ((high - first_line) / spacing).ceil() as i64;
            for line in first..end {
                let level = first_line + line as f64 * spacing;
                let at = from.lerp(to, (level - low) / (high - low));
                crossings.entry(line).or_default().push(at.dot(DIRECTION));
            }
        }
    }
    let mut segments = Vec::new();
    for (line, mut along) in crossings {
        along.sort_by(f64::total_cmp);
        let level = first_line + line as f64 * spacing;
        let point = |at: f64| (DIRECTION * at + ACROSS * level).to_array();
        segments.extend(along.as_chunks().0.iter().map(|&[from, to]| [point(from), point(to)]));
    }
    segments
}
