use allsmith_kernel_proto::Polyline;
use glam::DVec2;

/// Drops lines seen as a point and lines covered by others, for example the far edges of a
/// block straight behind its near ones. Overlapping dashes would look like a solid line.
pub fn distinct(lines: Vec<Polyline>, drawn: &[Polyline], tolerance: f64) -> Vec<Polyline> {
    // Two polylines along one curve may each deviate from it, to different sides.
    let close = tolerance * 2.0;
    let mut above: Vec<Line> = drawn.iter().map(Line::new).collect();
    let mut kept = Vec::new();
    for polyline in lines {
        let line = Line::new(&polyline);
        if line.low.distance(line.high) > close && !line.is_covered(&above, close) {
            above.push(line);
            kept.push(polyline);
        }
    }
    kept
}

struct Line {
    points: Vec<DVec2>,
    low: DVec2,
    high: DVec2,
}

impl Line {
    fn new(polyline: &Polyline) -> Self {
        let points: Vec<DVec2> = polyline.iter().map(|at| DVec2::from_array(*at)).collect();
        let low = points.iter().copied().fold(DVec2::INFINITY, DVec2::min);
        let high = points.iter().copied().fold(DVec2::NEG_INFINITY, DVec2::max);
        Self { points, low, high }
    }

    /// Several lines together may cover this one.
    fn is_covered(&self, others: &[Line], close: f64) -> bool {
        let is_near =
            |other: &&Line| (self.low - close).cmple(other.high).all() && (other.low - close).cmple(self.high).all();
        let near: Vec<&Line> = others.iter().filter(is_near).collect();
        self.points.windows(2).all(|piece| {
            let pieces = near.iter().flat_map(|other| other.points.windows(2));
            is_piece_covered(piece, pieces, close)
        })
    }
}

fn is_piece_covered<'a>(piece: &[DVec2], others: impl Iterator<Item = &'a [DVec2]>, close: f64) -> bool {
    let length = piece[0].distance(piece[1]);
    if length <= close {
        return true;
    }
    let along = (piece[1] - piece[0]) / length;
    let mut covered: Vec<[f64; 2]> = others.filter_map(|other| shadow(piece[0], along, other, close)).collect();
    covered.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mut reached = 0.0;
    for [from, to] in covered {
        if from > reached + close {
            return false;
        }
        reached = f64::max(reached, to);
    }
    reached >= length - close
}

/// The stretch of the line from `start` that `other` lies on.
fn shadow(start: DVec2, along: DVec2, other: &[DVec2], close: f64) -> Option<[f64; 2]> {
    let is_on_line = |at: DVec2| along.perp_dot(at - start).abs() <= close;
    let [a, b] = [0, 1].map(|end| along.dot(other[end] - start));
    (is_on_line(other[0]) && is_on_line(other[1])).then(|| [a.min(b), a.max(b)])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(points: &[[f64; 2]]) -> Polyline {
        points.to_vec()
    }

    #[test]
    fn covered_and_degenerate_lines_go() {
        let long = line(&[[0.0, 0.0], [10.0, 0.0]]);
        let part = line(&[[8.0, 0.0], [2.0, 0.0]]);
        let beyond = line(&[[8.0, 0.0], [12.0, 0.0]]);
        let bow = line(&[[0.0, 0.0], [5.0, 3.0], [10.0, 0.0]]);
        let point = line(&[[3.0, 3.0], [3.0, 3.0]]);
        let kept = distinct(vec![part, beyond.clone(), bow.clone(), point], std::slice::from_ref(&long), 1e-3);
        assert_eq!(kept, [beyond, bow.clone()]);
        assert_eq!(distinct(vec![long.clone(), long.clone()], &[bow], 1e-3), [long]);
    }

    #[test]
    fn several_lines_cover_one_only_without_a_gap() {
        let long = line(&[[0.0, 0.0], [10.0, 0.0]]);
        let left = line(&[[0.0, 0.0], [4.0, 0.0]]);
        let right = line(&[[10.0, 0.0], [4.0, 0.0]]);
        let short_right = line(&[[5.0, 0.0], [10.0, 0.0]]);
        assert!(distinct(vec![long.clone()], &[right, left.clone()], 1e-3).is_empty());
        assert_eq!(distinct(vec![long.clone()], &[left, short_right], 1e-3), [long]);
    }
}
