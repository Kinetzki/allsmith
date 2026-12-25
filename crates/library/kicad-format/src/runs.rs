//! Straight lines and the places on them.

use allsmith_electronics_model::Point;

/// How far a label can be from a line that it names: one of KiCad's steps, because slanted lines miss its places.
pub(crate) const NEAR: i64 = 100;

/// Lines that touch each other in one straight line, taken as one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Run {
    /// The left end, or the lower one of an upright run. Along the run, points grow in the order of `Point`.
    from: Point,
    to: Point,
}

pub(crate) struct Runs {
    runs: Vec<Run>,
    /// The run of each line. None for one without a length.
    pub of_lines: Vec<Option<usize>>,
}

/// A place at or near a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Touch {
    /// Its index.
    pub place: usize,
    pub run: usize,
    pub is_exact: bool,
}

/// Counts comparisons, so that no file can ask for more of them than a computer makes in a few seconds.
pub(crate) struct Effort(usize);

/// The comparisons between slanted lines and places. All others are found without comparing.
const MAX_EFFORT: usize = 500_000_000;

impl Effort {
    pub fn new() -> Self {
        Self(MAX_EFFORT)
    }

    /// None when that is too much.
    pub fn spend(&mut self, comparisons: usize) -> Option<()> {
        self.0 = self.0.checked_sub(comparisons)?;
        Some(())
    }
}

impl Run {
    fn between((a, b): (Point, Point)) -> Option<Self> {
        (a != b).then(|| Self { from: a.min(b), to: a.max(b) })
    }

    /// The same for all pieces of one line: its direction in the smallest whole numbers, and its distance from the
    /// origin in a unit that depends on the direction.
    fn line(&self) -> (Point, i128) {
        let along = self.to - self.from;
        let (mut divisor, mut rest) = (along.x, along.y);
        while rest != 0 {
            (divisor, rest) = (rest, divisor % rest);
        }
        let direction = Point::nm(along.x / divisor.abs(), along.y / divisor.abs());
        (direction, cross(direction, self.from))
    }

    fn holds(&self, point: Point) -> bool {
        (self.from..=self.to).contains(&point) && cross(self.to - self.from, point - self.from) == 0
    }

    /// Whether the point is less than two steps away, as KiCad's `TestSegmentHit` has it for a reach of one.
    fn is_near(&self, point: Point) -> bool {
        let (along, away) = (self.to - self.from, point - self.from);
        let far = 2.0 * NEAR as f64;
        let length = dot(along, along);
        let part = (dot(along, away) / length).clamp(0.0, 1.0);
        let (x, y) = (away.x as f64 - along.x as f64 * part, away.y as f64 - along.y as f64 * part);
        x * x + y * y < far * far
    }
}

fn cross(a: Point, b: Point) -> i128 {
    i128::from(a.x) * i128::from(b.y) - i128::from(a.y) * i128::from(b.x)
}

fn dot(a: Point, b: Point) -> f64 {
    a.x as f64 * b.x as f64 + a.y as f64 * b.y as f64
}

impl Runs {
    pub fn new(lines: impl Iterator<Item = (Point, Point)>) -> Self {
        let mut of_lines = Vec::new();
        let mut pieces = Vec::new();
        for (index, line) in lines.enumerate() {
            of_lines.push(None);
            pieces.extend(Run::between(line).map(|run| (run.line(), run, index)));
        }
        pieces.sort_unstable();
        let mut runs: Vec<Run> = Vec::new();
        let mut last_line = None;
        for (line, piece, index) in pieces {
            match runs.last_mut() {
                Some(run) if last_line == Some(line) && piece.from <= run.to => run.to = run.to.max(piece.to),
                _ => runs.push(piece),
            }
            last_line = Some(line);
            of_lines[index] = Some(runs.len() - 1);
        }
        Self { runs, of_lines }
    }

    /// Which places lie on which runs, by place. With a `reach` of `NEAR`, also those right beside them. None when
    /// there are too many to compare.
    pub fn touches(&self, places: &[Point], reach: i64, effort: &mut Effort) -> Option<Vec<Touch>> {
        let sorted = |key: fn(Point) -> (i64, i64)| {
            let mut sorted: Vec<_> = places.iter().enumerate().map(|(index, place)| (key(*place), index)).collect();
            sorted.sort_unstable();
            sorted
        };
        let (rows, columns) = (sorted(|place| (place.y, place.x)), sorted(|place| (place.x, place.y)));
        let mut touches = Vec::new();
        for (index, run) in self.runs.iter().enumerate() {
            let mut add = |place: usize| {
                let is_exact = run.holds(places[place]);
                if is_exact || (reach > 0 && run.is_near(places[place])) {
                    touches.push(Touch { place, run: index, is_exact });
                }
            };
            let steps = [0, -reach, reach];
            let steps = if reach > 0 { steps.as_slice() } else { &steps[..1] };
            if run.from.y == run.to.y {
                for step in steps {
                    let row = run.from.y + step;
                    between(&rows, (row, run.from.x - reach), (row, run.to.x + reach)).for_each(&mut add);
                }
            } else if run.from.x == run.to.x {
                for step in steps {
                    let column = run.from.x + step;
                    between(&columns, (column, run.from.y - reach), (column, run.to.y + reach)).for_each(&mut add);
                }
            } else {
                let (left, right) = ((run.from.x - reach, i64::MIN), (run.to.x + reach, i64::MAX));
                let beside = between(&columns, left, right);
                effort.spend(beside.len())?;
                beside.for_each(&mut add);
            }
        }
        touches.sort_unstable();
        Some(touches)
    }

    pub fn len(&self) -> usize {
        self.runs.len()
    }

    /// Whether the run goes on at both sides of a place that lies on it.
    pub fn passes(&self, run: usize, place: Point) -> bool {
        self.runs.get(run).is_some_and(|run| run.from < place && place < run.to)
    }
}

type Keyed = ((i64, i64), usize);

fn between(sorted: &[Keyed], first: (i64, i64), last: (i64, i64)) -> impl ExactSizeIterator<Item = usize> {
    let start = sorted.partition_point(|(key, _)| *key < first);
    let end = sorted.partition_point(|(key, _)| *key <= last).max(start);
    sorted[start..end].iter().map(|(_, index)| *index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: i64, y: i64) -> Point {
        Point::nm(x * 100, y * 100)
    }

    fn touches(lines: &[(Point, Point)], places: &[Point], reach: i64) -> Vec<(usize, usize, bool)> {
        let runs = Runs::new(lines.iter().copied());
        let touches = runs.touches(places, reach, &mut Effort::new()).unwrap();
        touches.into_iter().map(|touch| (touch.place, touch.run, touch.is_exact)).collect()
    }

    #[test]
    fn lines_that_touch_in_one_direction_are_one_run() {
        let lines = [
            (p(0, 0), p(10, 0)),
            (p(20, 0), p(10, 0)),
            (p(15, 0), p(30, 0)),
            (p(31, 0), p(40, 0)),
            (p(10, 0), p(10, 5)),
            (p(0, 0), p(3, 3)),
            (p(9, 9), p(3, 3)),
            (p(0, 1), p(3, 4)),
            (p(7, 7), p(7, 7)),
        ];
        let runs = Runs::new(lines.into_iter());
        let of = |line: usize| runs.of_lines[line];
        assert_eq!((of(0), of(1)), (of(1), of(2)), "end to end and one over the other");
        assert_ne!(of(2), of(3), "a gap");
        assert_ne!(of(0), of(4), "a corner");
        assert_eq!(of(5), of(6));
        assert_ne!(of(5), of(7), "side by side");
        assert_eq!(of(8), None);
    }

    #[test]
    fn places_are_found_on_level_upright_and_slanted_lines() {
        let lines = [(p(0, 0), p(10, 0)), (p(5, -5), p(5, 5)), (p(0, 10), p(30, 20))];
        let places = [p(5, 0), p(10, 0), p(11, 0), p(5, 6), p(15, 15), p(15, 14), p(1, 10)];
        let exact: Vec<_> = touches(&lines, &places, 0).into_iter().map(|(place, _, _)| place).collect();
        assert_eq!(exact, [0, 0, 1, 4]);
        let near = touches(&lines, &places, NEAR);
        let near: Vec<_> = near.iter().filter(|(_, _, is_exact)| !is_exact).map(|(place, _, _)| *place).collect();
        assert_eq!(near, [2, 3, 5, 6], "one step beside");
    }

    #[test]
    #[ignore = "slow"]
    fn far_too_many_slanted_lines_are_refused() {
        let lines = (0..2_000).map(|n| (p(0, n * 10), p(1_000_000, n * 10 + 1)));
        let places: Vec<_> = (0..300_000).map(|n| p(n, 0)).collect();
        assert!(Runs::new(lines).touches(&places, 0, &mut Effort::new()).is_none());
    }
}
