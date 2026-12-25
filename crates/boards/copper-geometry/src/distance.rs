use allsmith_electronics_model::{Patch, Point};

/// Corners are rounded to whole nanometres and half widths are cut off. What was drawn touching can therefore miss
/// by this much.
pub const ROUNDING: f64 = 3.0;

/// Far below a nanometre, and far above what is lost in f64.
const NOTHING: f64 = 1e-7;

/// In nanometres. Zero when they touch or overlap.
pub fn distance(a: &Patch, b: &Patch) -> f64 {
    between(&a.core, &b.core, a.radius + b.radius)
}

/// Whether they do more than just meet at their rounded edges.
pub fn overlap(a: &Patch, b: &Patch) -> bool {
    let gap = between_cores(&a.core, &b.core);
    gap == 0.0 || gap < (a.radius + b.radius) as f64 - NOTHING
}

/// The same for two patches in parts, with the sum of their radii.
pub fn between(a: &[Point], b: &[Point], radii: i64) -> f64 {
    let gap = between_cores(a, b) - radii as f64;
    if gap < ROUNDING { 0.0 } else { gap }
}

type Vector = [f64; 2];
type Edge = [Vector; 2];

/// Infinite when one of them is empty.
fn between_cores(a: &[Point], b: &[Point]) -> f64 {
    let (Some(&origin), Some(&other)) = (a.first(), b.first()) else { return f64::INFINITY };
    // Differences of whole nanometres are exact in f64. Even over several metres their products are only wrong from
    // the sixteenth digit on, which is far below a nanometre once a length is taken from them.
    let (a_edges, b_edges) = (edges(a, origin), edges(b, origin));
    let a_surrounds_b = a.len() > 2 && surrounds(a_edges.clone(), seen_from(origin, other));
    let b_surrounds_a = b.len() > 2 && surrounds(b_edges.clone(), [0.0, 0.0]);
    if a_surrounds_b || b_surrounds_a {
        return 0.0;
    }
    let mut nearest = f64::INFINITY;
    for one in a_edges {
        for other in b_edges.clone() {
            if between_boxes(one, other) < nearest {
                nearest = nearest.min(between_edges(one, other));
            }
        }
        if nearest == 0.0 {
            break;
        }
    }
    nearest
}

fn seen_from(origin: Point, point: Point) -> Vector {
    let Point { x, y } = point - origin;
    [x as f64, y as f64]
}

/// A single point counts as an edge without length. A line of two points has one edge, a polygon is closed.
fn edges(core: &[Point], origin: Point) -> impl Iterator<Item = Edge> + Clone {
    let closing = if core.len() == 2 { None } else { core.last().zip(core.first()) };
    let pairs = core.windows(2).map(|pair| (&pair[0], &pair[1])).chain(closing);
    pairs.map(move |(from, to)| [seen_from(origin, *from), seen_from(origin, *to)])
}

/// Whether a ray from the point to the right leaves the polygon.
fn surrounds(edges: impl Iterator<Item = Edge>, point: Vector) -> bool {
    let is_right_of_point = |[from, to]: &Edge| {
        let (lower, upper) = if from[1] < to[1] { (*from, *to) } else { (*to, *from) };
        lower[1] <= point[1] && point[1] < upper[1] && cross(lower, upper, point) > 0.0
    };
    edges.filter(is_right_of_point).count() % 2 == 1
}

/// Positive when the point lies to the left of the way from `from` to `to`.
fn cross(from: Vector, to: Vector, point: Vector) -> f64 {
    (to[0] - from[0]) * (point[1] - from[1]) - (to[1] - from[1]) * (point[0] - from[0])
}

/// Never more than the distance of the edges, and much cheaper.
fn between_boxes([a, b]: Edge, [c, d]: Edge) -> f64 {
    let along = |axis: usize| {
        let after = c[axis].min(d[axis]) - a[axis].max(b[axis]);
        let before = a[axis].min(b[axis]) - c[axis].max(d[axis]);
        after.max(before)
    };
    along(0).max(along(1))
}

fn between_edges([a, b]: Edge, [c, d]: Edge) -> f64 {
    let is_parted = |from, to, one, other| (cross(from, to, one) > 0.0) != (cross(from, to, other) > 0.0);
    if is_parted(a, b, c, d) && is_parted(c, d, a, b) {
        return 0.0;
    }
    let to_ab = to_edge(c, [a, b]).min(to_edge(d, [a, b]));
    let to_cd = to_edge(a, [c, d]).min(to_edge(b, [c, d]));
    to_ab.min(to_cd)
}

fn to_edge(point: Vector, [from, to]: Edge) -> f64 {
    let along = [to[0] - from[0], to[1] - from[1]];
    let square = along[0] * along[0] + along[1] * along[1];
    let part = if square > 0.0 {
        let projected = (point[0] - from[0]) * along[0] + (point[1] - from[1]) * along[1];
        (projected / square).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (point[0] - from[0] - part * along[0]).hypot(point[1] - from[1] - part * along[1])
}
