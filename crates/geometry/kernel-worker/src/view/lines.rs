use allsmith_kernel_proto::Polyline;
use glam::DVec2;
use rstar::{
    AABB, PointDistance, RTree,
    primitives::{GeomWithData, Line},
};

/// A piece of the line with this number.
type Piece = GeomWithData<Line<[f64; 2]>, usize>;

/// Drops lines seen as a point and lines covered by others, for example the far edges of a
/// block straight behind its near ones. Overlapping dashes would look like a solid line.
/// Lines cover those that come after them, in their own group and in the later ones.
pub fn distinct<const N: usize>(groups: [Vec<Polyline>; N], tolerance: f64) -> [Vec<Polyline>; N] {
    // Two polylines along one curve may each deviate from it, to different sides.
    let close = tolerance * 2.0;
    let all = groups.iter().flatten().enumerate();
    let pieces = RTree::bulk_load(all.flat_map(|(number, line)| pieces(number, line)).collect());
    let mut is_kept = Vec::new();
    groups.map(|group| {
        let keeps = |line: &Polyline| {
            // Several lines together may cover this one.
            let is_covered = |piece: Piece| is_covered(&piece, &pieces, &is_kept, close);
            let keeps = size(line) > close && !self::pieces(is_kept.len(), line).all(is_covered);
            is_kept.push(keeps);
            keeps
        };
        group.into_iter().filter(keeps).collect()
    })
}

fn pieces(number: usize, line: &Polyline) -> impl Iterator<Item = Piece> {
    line.windows(2).map(move |ends| Piece::new(Line::new(ends[0], ends[1]), number))
}

fn size(line: &Polyline) -> f64 {
    let points = || line.iter().copied().map(DVec2::from_array);
    points().fold(DVec2::INFINITY, DVec2::min).distance(points().fold(DVec2::NEG_INFINITY, DVec2::max))
}

/// A line without an entry in `is_kept` comes later and covers nothing yet.
fn is_covered(piece: &Piece, all: &RTree<Piece>, is_kept: &[bool], close: f64) -> bool {
    let [from, to] = [piece.geom().from, piece.geom().to].map(DVec2::from_array);
    let around = AABB::from_corners((from.min(to) - close).to_array(), (from.max(to) + close).to_array());
    let near = all.locate_in_envelope_intersecting(around);
    let mut near = near.filter(|other| is_kept.get(other.data) == Some(&true)).map(|other| other.geom());
    let length = from.distance(to);
    if length <= close {
        // Too short to lie along another one. A small circle consists of such pieces.
        let middle = from.midpoint(to).to_array();
        return near.any(|other| other.distance_2(&middle) <= close * close);
    }
    let along = (to - from) / length;
    let mut covered: Vec<[f64; 2]> = near.filter_map(|other| shadow(from, along, other, close)).collect();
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
fn shadow(start: DVec2, along: DVec2, other: &Line<[f64; 2]>, close: f64) -> Option<[f64; 2]> {
    let ends = [other.from, other.to].map(|end| DVec2::from_array(end) - start);
    let is_on_line = ends.iter().all(|end| along.perp_dot(*end).abs() <= close);
    let [a, b] = ends.map(|end| along.dot(end));
    is_on_line.then(|| [a.min(b), a.max(b)])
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
        let hidden = vec![part, beyond.clone(), bow.clone(), point];
        assert_eq!(distinct([vec![long.clone()], hidden], 1e-3), [vec![long.clone()], vec![beyond, bow.clone()]]);
        assert_eq!(distinct([vec![bow.clone(), long.clone(), long.clone()]], 1e-3), [[bow, long]]);
    }

    #[test]
    fn several_lines_cover_one_only_without_a_gap() {
        let long = line(&[[0.0, 0.0], [10.0, 0.0]]);
        let left = line(&[[0.0, 0.0], [4.0, 0.0]]);
        let right = line(&[[10.0, 0.0], [4.0, 0.0]]);
        let short_right = line(&[[5.0, 0.0], [10.0, 0.0]]);
        let [_, hidden] = distinct([vec![right, left.clone()], vec![long.clone()]], 1e-3);
        assert!(hidden.is_empty());
        let [_, hidden] = distinct([vec![left, short_right], vec![long.clone()]], 1e-3);
        assert_eq!(hidden, [long]);
    }

    /// Its pieces are shorter than the distance at which two lines count as one.
    #[test]
    fn a_small_circle_stays_and_is_drawn_once() {
        let at = |step: i32| {
            let (sin, cos) = (f64::from(step) * std::f64::consts::TAU / 16.0).sin_cos();
            [cos * 0.2, sin * 0.2]
        };
        let circle: Polyline = (0..=16).map(at).collect();
        assert_eq!(distinct([vec![circle.clone(), circle.clone()]], 0.05), [[circle]]);
    }
}
