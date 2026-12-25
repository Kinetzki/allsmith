use allsmith_electronics_model::{Bounds, Point};

use crate::GRID;

/// Where the origin of a part must not lie, except on its border. The border lies on the grid.
#[derive(Debug, Clone, Copy)]
pub struct Taken {
    pub area: Bounds,
    /// By another part on the same side, with which it can be lined up.
    pub is_neighbour: bool,
}

impl Taken {
    /// A part whose room is `own` keeps off `other`.
    pub fn new(own: Bounds, other: Bounds, is_neighbour: bool) -> Self {
        let down = |value: i64| value.div_euclid(GRID) * GRID;
        let up = |value: i64| down(value + GRID - 1);
        let min = Point::nm(down(other.min.x - own.max.x), down(other.min.y - own.max.y));
        let max = Point::nm(up(other.max.x - own.min.x), up(other.max.y - own.min.y));
        Self { area: Bounds { min, max }, is_neighbour }
    }

    pub fn holds(&self, point: Point) -> bool {
        let Bounds { min, max } = self.area;
        min.x < point.x && point.x < max.x && min.y < point.y && point.y < max.y
    }

    fn swapped(self) -> Self {
        let Bounds { min, max } = self.area;
        Self { area: Bounds { min: swapped(min), max: swapped(max) }, ..self }
    }
}

fn swapped(point: Point) -> Point {
    Point::nm(point.y, point.x)
}

pub fn on_grid(point: Point) -> Point {
    let round = |value: i64| (value + GRID / 2).div_euclid(GRID) * GRID;
    Point::nm(round(point.x), round(point.y))
}

/// The way along x and y.
pub fn away(a: Point, b: Point) -> i64 {
    (a.x - b.x).abs() + (a.y - b.y).abs()
}

/// It is first looked for this near to the wish, then further away.
const FIRST_REACH: i64 = 6_000_000;
/// So many places are worth to be compared.
const MOST: usize = 100;
/// So many neighbours are worth to be lined up with.
const NEIGHBOURS: usize = 16;

/// Free places near a wish, the nearest first: where the part touches others or is lined up with them. `taken` tells
/// what reaches into a window, and beyond the board nothing is free. `size` is that of the part.
pub fn free_places(taken: impl Fn(Bounds) -> Vec<Taken>, board: Bounds, wish: Point, size: Point) -> Vec<Point> {
    let wish = on_grid(wish);
    let mut reach = FIRST_REACH;
    loop {
        let window = Bounds { min: wish, max: wish }.grown(reach);
        let near = taken(window);
        let turned = near.iter().map(|taken| taken.swapped()).collect();
        let mut found = on_levels(near, wish, size, reach);
        found.extend(on_levels(turned, swapped(wish), swapped(size), reach).into_iter().map(swapped));
        found.retain(|point| window.contains(*point));
        if !found.is_empty() || window.and(board) == window {
            found.sort_unstable_by_key(|point| (away(*point, wish), *point));
            found.dedup();
            found.truncate(MOST);
            return found;
        }
        reach *= 2;
    }
}

/// On each height that matters, the nearest free points to the left and right of the wish, and those beside the
/// neighbours that are lined up there.
fn on_levels(mut near: Vec<Taken>, wish: Point, size: Point, reach: i64) -> Vec<Point> {
    let mut levels = vec![wish.y];
    levels.extend(near.iter().flat_map(|taken| [taken.area.min.y, taken.area.max.y]));
    let mut neighbours: Vec<Bounds> = near.iter().filter(|taken| taken.is_neighbour).map(|taken| taken.area).collect();
    neighbours.sort_unstable_by_key(|area| (away(area.center(), wish), area.min, area.max));
    neighbours.truncate(NEIGHBOURS);
    let mut found = Vec::new();
    for area in neighbours {
        // Middle to middle, lower side to lower side, and upper side to upper side.
        let lined_up = [area.center().y, area.min.y + size.y, area.max.y - size.y];
        for level in lined_up.map(|level| on_grid(Point::nm(0, level)).y) {
            levels.push(level);
            let beside = [area.min.x, area.max.x].map(|x| Point::nm(x, level));
            found.extend(beside.into_iter().filter(|point| !near.iter().any(|taken| taken.holds(*point))));
        }
    }
    levels.retain(|level| (level - wish.y).abs() <= reach);
    levels.sort_unstable();
    levels.dedup();
    near.sort_unstable_by_key(|taken| taken.area.min.y);
    let mut waiting = near.iter().map(|taken| taken.area).peekable();
    let mut row: Vec<Bounds> = Vec::new();
    for level in levels {
        while let Some(area) = waiting.next_if(|area| area.min.y < level) {
            row.push(area);
        }
        row.retain(|area| level < area.max.y);
        let [mut left, mut right] = [wish.x; 2];
        while let Some(area) = row.iter().find(|area| area.min.x < left && left < area.max.x) {
            left = area.min.x;
        }
        while let Some(area) = row.iter().find(|area| area.min.x < right && right < area.max.x) {
            right = area.max.x;
        }
        found.extend([left, right].map(|x| Point::nm(x, level)));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In steps of the grid.
    fn point(x: i64, y: i64) -> Point {
        Point::nm(x * GRID, y * GRID)
    }

    fn taken([left, low, right, high]: [i64; 4]) -> Taken {
        Taken { area: Bounds { min: point(left, low), max: point(right, high) }, is_neighbour: true }
    }

    /// For a part of 0.2 x 0.2 mm on a board from -20 to 20 mm.
    fn found(taken: &[Taken], wish: Point) -> Vec<Point> {
        let within = |window: Bounds| taken.iter().filter(|taken| taken.area.overlaps(&window)).copied().collect();
        free_places(within, Bounds { min: point(-200, -200), max: point(200, 200) }, wish, point(2, 2))
    }

    #[test]
    fn t_place_01_a_part_may_touch_what_is_taken_and_never_reaches_into_it() {
        let own = Bounds { min: Point::nm(-1_030_000, -500_000), max: Point::nm(1_030_000, 500_000) };
        let other = Bounds { min: Point::nm(5_000_000, 5_000_000), max: Point::nm(7_000_000, 6_000_000) };
        // Its origin keeps 1.03 mm to the left and right, which the grid makes 1.1.
        assert_eq!(Taken::new(own, other, true).area, taken([39, 45, 81, 65]).area);
    }

    #[test]
    fn t_place_01_the_wish_itself_comes_first_when_it_is_free() {
        let found = found(&[taken([10, 10, 20, 20])], Point::nm(510_000, 480_000));
        assert_eq!(found[0], point(5, 5));
    }

    #[test]
    fn t_place_01_otherwise_the_nearest_place_beside_what_is_in_the_way() {
        let wall = [taken([0, 0, 10, 10]), taken([9, 0, 14, 4])];
        let found = found(&wall, point(8, 3));
        assert_eq!(found[0], point(8, 0));
        assert!(found.contains(&point(14, 3)) && found.contains(&point(10, 5)), "{found:?}");
        assert!(found.iter().all(|point| !wall.iter().any(|taken| taken.holds(*point))));
    }

    #[test]
    fn t_place_03_nothing_is_found_where_all_is_taken() {
        assert_eq!(found(&[taken([-10_000, -10_000, 10_000, 10_000])], point(0, 0)), []);
        // Far from the wish there is a gap.
        let halves = [taken([-10_000, -10_000, 150, 10_000]), taken([151, -10_000, 10_000, 10_000])];
        assert_eq!(found(&halves, point(-100, 7))[0], point(150, 7));
    }
}
