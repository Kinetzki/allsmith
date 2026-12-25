use allsmith_electronics_model::{Bounds, Point};

/// A straight piece of a closed line.
pub type Edge = [Point; 2];

/// Along slanted lines the rectangles stand out in steps of this height.
pub const STEP: i64 = 500_000;
/// Rows are not cut thinner than this, which costs no more than that much room.
const THINNEST: i64 = 200_000;
/// However high it is, something is covered in so many steps at most.
const MOST_STEPS: i64 = 2_000;

/// Upright rectangles that together cover whatever lies in an odd number of the closed lines. Where these are upright
/// nothing else is covered.
pub fn cover(edges: &[Edge]) -> Vec<Bounds> {
    let mut rows = rows(edges);
    for edge in edges {
        let [low, high] = if edge[0].y <= edge[1].y { *edge } else { [edge[1], edge[0]] };
        let first = rows.partition_point(|row| row.high <= low.y);
        rows[first..].iter_mut().take_while(|row| row.low < high.y).for_each(|row| row.add(low, high));
    }
    let mut covered: Vec<Bounds> = Vec::new();
    // Those that end where the next row begins.
    let mut open = 0..0;
    for row in &mut rows {
        let first = covered.len();
        let spans = row.filled();
        let is_the_same = spans.len() == open.len()
            && covered[open.clone()]
                .iter()
                .zip(&spans)
                .all(|(above, [from, to])| above.max.y == row.low && above.min.x == *from && above.max.x == *to);
        if is_the_same {
            covered[open.clone()].iter_mut().for_each(|above| above.max.y = row.high);
            continue;
        }
        let rectangle = |[from, to]: [i64; 2]| Bounds { min: Point::nm(from, row.low), max: Point::nm(to, row.high) };
        covered.extend(spans.into_iter().map(rectangle));
        open = first..covered.len();
    }
    covered
}

/// The four sides of an upright rectangle.
pub fn around(bounds: Bounds) -> Vec<Edge> {
    ring(&bounds.corners())
}

/// The sides of a polygon that does not repeat its first corner.
pub fn ring(corners: &[Point]) -> Vec<Edge> {
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).map(|(from, to)| [*from, *to]).collect()
}

struct Row {
    low: i64,
    high: i64,
    /// From where to where lines run in it.
    touched: Vec<[i64; 2]>,
    /// Where lines cross its middle.
    crossings: Vec<f64>,
}

/// From bottom to top, cut wherever a line ends, and in steps where one is slanted.
fn rows(edges: &[Edge]) -> Vec<Row> {
    let mut ends: Vec<i64> = edges.iter().flatten().map(|end| end.y).collect();
    ends.sort_unstable();
    ends.dedup();
    let (Some(&bottom), Some(&top)) = (ends.first(), ends.last()) else { return Vec::new() };
    let mut levels = vec![bottom];
    for end in ends {
        if levels.last().is_some_and(|last| end - last >= THINNEST) || (end == top && end != bottom) {
            levels.push(end);
        }
    }
    let mut is_slanted = vec![false; levels.len()];
    for [from, to] in edges.iter().filter(|[from, to]| from.x != to.x && from.y != to.y) {
        let first = levels.partition_point(|level| *level <= from.y.min(to.y)).saturating_sub(1);
        let last = levels.partition_point(|level| *level < from.y.max(to.y));
        is_slanted[first..last].fill(true);
    }
    let step = STEP.max((top - bottom) / MOST_STEPS);
    let mut rows = Vec::new();
    for (pair, is_slanted) in levels.windows(2).zip(is_slanted) {
        let height = pair[1] - pair[0];
        let pieces = if is_slanted { (height + step - 1) / step } else { 1 };
        let level = |piece: i64| pair[0] + height * piece / pieces;
        rows.extend((0..pieces).map(|piece| Row {
            low: level(piece),
            high: level(piece + 1),
            touched: Vec::new(),
            crossings: Vec::new(),
        }));
    }
    rows
}

impl Row {
    fn add(&mut self, low: Point, high: Point) {
        if low.y == high.y {
            self.touched.push([low.x.min(high.x), low.x.max(high.x)]);
            return;
        }
        let at = |level: f64| {
            let share = (level.clamp(low.y as f64, high.y as f64) - low.y as f64) / (high.y - low.y) as f64;
            low.x as f64 + (high.x - low.x) as f64 * share
        };
        let [a, b] = [at(self.low as f64), at(self.high as f64)];
        self.touched.push([a.min(b).floor() as i64, a.max(b).ceil() as i64]);
        // A corner on the middle counts for one of its two lines only.
        let middle = (self.low + self.high) as f64 / 2.0;
        if low.y as f64 <= middle && middle < high.y as f64 {
            self.crossings.push(at(middle));
        }
    }

    /// What lies inside or is touched, from left to right.
    fn filled(&mut self) -> Vec<[i64; 2]> {
        self.touched.sort_unstable();
        self.crossings.sort_unstable_by(f64::total_cmp);
        let mut filled: Vec<[i64; 2]> = Vec::new();
        let mut add = |from: i64, to: i64| match filled.last_mut() {
            _ if to <= from => {}
            Some(last) if last[1] >= from => last[1] = last[1].max(to),
            _ => filled.push([from, to]),
        };
        let mut end: Option<i64> = None;
        for [from, to] in &self.touched {
            if let Some(end) = end.filter(|end| from > end) {
                let middle = (end + from) as f64 / 2.0;
                if self.crossings.partition_point(|crossing| *crossing < middle) % 2 == 1 {
                    add(end, *from);
                }
            }
            add(*from, *to);
            end = Some(end.map_or(*to, |end| end.max(*to)));
        }
        filled
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn um(corners: &[[i64; 2]]) -> Vec<Point> {
        corners.iter().map(|[x, y]| Point::um(*x, *y)).collect()
    }

    fn covered(rings: &[&[[i64; 2]]]) -> Vec<[i64; 4]> {
        let edges: Vec<Edge> = rings.iter().flat_map(|corners| ring(&um(corners))).collect();
        let covered = cover(&edges);
        covered.iter().map(|b| [b.min.x, b.min.y, b.max.x, b.max.y].map(|value| value / 1000)).collect()
    }

    #[test]
    fn t_place_01_upright_shapes_are_covered_exactly() {
        let square: &[[i64; 2]] = &[[0, 0], [4_000, 0], [4_000, 3_000], [0, 3_000]];
        assert_eq!(covered(&[square]), [[0, 0, 4_000, 3_000]]);

        let step: &[[i64; 2]] = &[[0, 0], [4_000, 0], [4_000, 1_000], [2_000, 1_000], [2_000, 3_000], [0, 3_000]];
        assert_eq!(covered(&[step]), [[0, 0, 4_000, 1_000], [0, 1_000, 2_000, 3_000]]);

        let hole: &[[i64; 2]] = &[[1_000, 1_000], [2_000, 1_000], [2_000, 2_000], [1_000, 2_000]];
        let around =
            [[0, 0, 4_000, 1_000], [0, 1_000, 1_000, 2_000], [2_000, 1_000, 4_000, 2_000], [0, 2_000, 4_000, 3_000]];
        assert_eq!(covered(&[square, hole]), around);
        assert_eq!(covered(&[square, square]), Vec::<[i64; 4]>::new());
        assert_eq!(covered(&[]), Vec::<[i64; 4]>::new());
        assert_eq!(covered(&[&[[0, 0], [5_000, 0]]]), Vec::<[i64; 4]>::new());
    }

    #[test]
    fn t_place_01_slanted_shapes_lie_within_their_steps() {
        let triangle: &[[i64; 2]] = &[[0, 0], [2_000, 0], [0, 2_000]];
        let steps = [[0, 0, 2_000, 500], [0, 500, 1_500, 1_000], [0, 1_000, 1_000, 1_500], [0, 1_500, 500, 2_000]];
        assert_eq!(covered(&[triangle]), steps);
    }

    #[test]
    fn t_place_01_a_step_that_is_thinner_than_a_row_is_covered_with_the_next_one() {
        let step: &[[i64; 2]] = &[
            [0, 0],
            [3_000, 0],
            [3_000, 1_000],
            [2_000, 1_000],
            [2_000, 1_050],
            [1_000, 1_050],
            [1_000, 3_000],
            [0, 3_000],
        ];
        assert_eq!(covered(&[step]), [[0, 0, 3_000, 1_000], [0, 1_000, 2_000, 3_000]]);
    }
}
