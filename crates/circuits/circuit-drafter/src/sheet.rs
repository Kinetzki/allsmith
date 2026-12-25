//! Finds room on a page.

use allsmith_electronics_model::{Bounds, Point, Size};

/// KiCad's grid. Pins have to lie on it, so that wires can meet them (A116).
pub const GRID: i64 = 1_270_000;
/// Along the edge of a page.
const MARGIN: i64 = 10 * GRID;
/// Between any two things.
const GAP: i64 = 2 * GRID;

/// Something that stands on a page already.
pub enum Taken {
    Box(Bounds),
    Line(Point, Point),
}

impl Taken {
    /// What it covers of the strip between two heights, from left to right.
    fn across(&self, low: i64, high: i64) -> Option<(i64, i64)> {
        let (left, right) = match *self {
            Self::Box(Bounds { min, max }) => (min.y < high && low < max.y).then_some((min.x, max.x))?,
            Self::Line(from, to) => {
                let (lower, upper) = if from.y <= to.y { (from, to) } else { (to, from) };
                if upper.y <= low || high <= lower.y {
                    return None;
                }
                if lower.y == upper.y {
                    (lower.x, upper.x)
                } else {
                    let x_at = |y: i64| {
                        let along = i128::from(upper.x - lower.x) * i128::from(y - lower.y);
                        lower.x + (along / i128::from(upper.y - lower.y)) as i64
                    };
                    (x_at(low.max(lower.y)), x_at(high.min(upper.y)))
                }
            }
        };
        Some((left.min(right), left.max(right)))
    }
}

/// The room on one page. It fills up in the order of reading, in rows whose symbols stand on one line.
pub struct Sheet {
    size: Size,
    /// The page without its margin.
    area: Bounds,
    taken: Vec<Taken>,
    row: Option<Row>,
    /// Lines above which there is no room for something of this size, nor for anything larger.
    searched: Vec<(Bounds, i64)>,
}

#[derive(Clone, Copy)]
struct Row {
    /// The height at which its symbols stand.
    line: i64,
    right: i64,
    bottom: i64,
}

impl Sheet {
    pub fn new(size: Size, taken: Vec<Taken>) -> Self {
        let corner = Point::nm(size.width.nm(), size.height.nm());
        let area = Bounds { min: Point::ORIGIN, max: corner }.grown(-MARGIN);
        Self { size, area, taken, row: None, searched: Vec::new() }
    }

    pub fn is_blank(&self) -> bool {
        self.taken.is_empty()
    }

    /// Takes room for something that reaches as far as `cell` around its place. `next` are the cells that will follow:
    /// a new row begins where all that fit into it can stand on one line.
    pub fn take(&mut self, cell: Bounds, next: &[Bounds]) -> Option<Point> {
        let place = self.place_in_row(cell).or_else(|| self.place_in_new_row(cell, next))?;
        self.taken.push(Taken::Box(moved(cell, place)));
        Some(place)
    }

    /// The upper left corner, for something that is larger than a page.
    pub fn take_corner(&mut self, cell: Bounds) -> Point {
        let x = up_to_grid(self.area.min.x - cell.min.x).min(down_to_grid(self.size.width.nm()));
        let y = down_to_grid(self.area.max.y - cell.max.y).max(0);
        let place = Point::nm(x, y);
        self.taken.push(Taken::Box(moved(cell, place)));
        place
    }

    fn place_in_row(&mut self, cell: Bounds) -> Option<Point> {
        let row = self.row?;
        let x = self.gap(cell, row.line, row.right)?;
        self.row = Some(Row { right: x + cell.max.x, bottom: row.bottom.min(row.line + cell.min.y), ..row });
        Some(Point::nm(x, row.line))
    }

    /// Below the last row at first, then wherever there is room.
    fn place_in_new_row(&mut self, cell: Bounds, next: &[Bounds]) -> Option<Point> {
        let tall = Bounds { max: Point::nm(cell.max.x, self.top_of_row(cell, next)), ..cell };
        let below = self.row.take().map(|row| row.bottom - GAP);
        let place = below.and_then(|top| self.first_gap(tall, top));
        let place = place.or_else(|| self.search(tall)).or_else(|| self.search(cell))?;
        self.row = Some(Row { line: place.y, right: place.x + cell.max.x, bottom: place.y + cell.min.y });
        Some(place)
    }

    /// How far a row that begins with `cell` reaches above its line.
    fn top_of_row(&self, cell: Bounds, next: &[Bounds]) -> i64 {
        let mut width = self.area.width() - cell.width();
        let row = next.iter().take_while(|cell| {
            width -= GAP + cell.width();
            width >= 0
        });
        let fitting = row.filter(|cell| cell.height() <= self.area.height());
        fitting.map(|cell| cell.max.y).fold(cell.max.y, i64::max)
    }

    /// The first room from the top of the page.
    fn search(&mut self, cell: Bounds) -> Option<Point> {
        let smaller = self.searched.iter().filter(|(size, _)| cell.contains(size.min) && cell.contains(size.max));
        let known = smaller.map(|(_, line)| *line).min();
        let top = known.map_or(self.area.max.y, |line| self.area.max.y.min(line + cell.max.y));
        let place = self.first_gap(cell, top);
        let line = place.map_or(self.area.min.y, |place| place.y);
        if known != Some(line) {
            self.searched.push((cell, line));
        }
        place
    }

    /// The first room below `top`, in the order of reading.
    fn first_gap(&self, cell: Bounds, top: i64) -> Option<Point> {
        let mut line = down_to_grid(top - cell.max.y);
        while line + cell.min.y >= self.area.min.y {
            if let Some(x) = self.gap(cell, line, self.area.min.x) {
                return Some(Point::nm(x, line));
            }
            line -= GRID;
        }
        None
    }

    /// The first room on this line to the right of `from`.
    fn gap(&self, cell: Bounds, line: i64, from: i64) -> Option<i64> {
        if line + cell.max.y > self.area.max.y || line + cell.min.y < self.area.min.y {
            return None;
        }
        let wide = cell.grown(GAP);
        let across = |taken: &Taken| taken.across(line + wide.min.y, line + wide.max.y);
        let mut taken: Vec<(i64, i64)> = self.taken.iter().filter_map(across).collect();
        taken.sort_unstable();
        let mut x = up_to_grid(from - cell.min.x);
        for (left, right) in taken {
            if x + wide.max.x <= left {
                break;
            }
            if x + wide.min.x < right {
                x = up_to_grid(right - wide.min.x);
            }
        }
        (x + cell.max.x <= self.area.max.x).then_some(x)
    }
}

pub fn moved(cell: Bounds, by: Point) -> Bounds {
    Bounds { min: cell.min + by, max: cell.max + by }
}

fn down_to_grid(value: i64) -> i64 {
    value.div_euclid(GRID) * GRID
}

fn up_to_grid(value: i64) -> i64 {
    -down_to_grid(-value)
}
