//! Where two curves meet, exact for lines and arcs. Curves closer than `SAME_POINT` count as meeting.

use allsmith_doc_model::Point2;

use crate::{
    points::{SAME_POINT, cross, distance, dot, length, moved, way},
    segment::{Segment, SegmentKind},
};

/// A place on `a` where `b` meets it.
pub fn meeting(a: &Segment, b: &Segment) -> Option<Point2> {
    closest_places(a, b).into_iter().find_map(|place| contact(a, b, place)).map(|[on_a, _]| on_a)
}

/// A place on `a` where `b`, which goes on from the end of `a`, comes back to it.
pub fn return_to(a: &Segment, b: &Segment) -> Option<Point2> {
    // Where the far end of one lies on the other, one runs back along the other, and they need not part before.
    let far_ends = [a.start, b.end].into_iter().filter_map(|end| contact(a, b, end));
    let places = closest_places(a, b).into_iter().filter_map(|place| contact(a, b, place));
    let returns = places.filter(|contact| has_parted(a, b, contact));
    far_ends.chain(returns).map(|[on_a, _]| on_a).next()
}

/// A place between the ends of two curves that share both. They can only meet there by being the same.
pub fn meeting_between_ends(a: &Segment, b: &Segment) -> Option<Point2> {
    contact(a, b, a.middle()).map(|[on_a, _]| on_a)
}

/// The points of both curves closest to `place`, if they meet there.
fn contact(a: &Segment, b: &Segment, place: Point2) -> Option<[Point2; 2]> {
    let closest = [a.nearest(place), b.nearest(place)];
    (distance(closest[0], closest[1]) < SAME_POINT).then_some(closest)
}

/// Whether the curves lead apart between the end they share and a place where they meet. Close to a sharp corner they
/// are near each other without having met again.
fn has_parted(a: &Segment, b: &Segment, [on_a, on_b]: &[Point2; 2]) -> bool {
    if distance(*on_a, a.end) < SAME_POINT || distance(*on_b, b.start) < SAME_POINT {
        return false;
    }
    let (on_the_way_a, on_the_way_b) = (Segment { start: *on_a, ..*a }.middle(), Segment { end: *on_b, ..*b }.middle());
    distance(on_the_way_a, b.nearest(on_the_way_a)) >= SAME_POINT
        || distance(on_the_way_b, a.nearest(on_the_way_b)) >= SAME_POINT
}

/// Points of which at least one lies beside every place where the curves are closest to each other: where they cross,
/// at their ends, and where an arc faces the other curve.
fn closest_places(a: &Segment, b: &Segment) -> Vec<Point2> {
    let mut places = match (a.kind, b.kind) {
        (SegmentKind::Line, SegmentKind::Line) => crossing_of_lines(a, b).into_iter().collect(),
        (SegmentKind::Line, _) => places_on_circle(b, a),
        _ => places_on_circle(a, b),
    };
    places.extend([a.start, a.end, b.start, b.end]);
    places
}

/// Nothing for parallel lines, which are closest at an end.
fn crossing_of_lines(a: &Segment, b: &Segment) -> Option<Point2> {
    let (along_a, along_b) = (way(a.start, a.end), way(b.start, b.end));
    let turn = cross(along_a, along_b);
    (turn != 0.0).then(|| moved(a.start, along_a, cross(way(a.start, b.start), along_b) / turn))
}

/// Where the whole circle of an arc crosses the endless line or whole circle of `other`, and where it faces it.
/// Nothing for circles around one centre, which are as close at an end as anywhere.
fn places_on_circle(arc: &Segment, other: &Segment) -> Vec<Point2> {
    let radius = arc.radius;
    let (towards, crossed_at) = if other.kind == SegmentKind::Line {
        let [x, y] = other.direction();
        ([-y, x], dot(way(arc.center, other.start), [-y, x]))
    } else {
        let between = way(arc.center, other.center);
        let apart = length(between);
        if apart == 0.0 {
            return Vec::new();
        }
        let crossed_at = (apart + (radius - other.radius) * (radius + other.radius) / apart) / 2.0;
        (between.map(|part| part / apart), crossed_at)
    };
    let aside = [-towards[1], towards[0]];
    let half = ((radius - crossed_at) * (radius + crossed_at)).max(0.0).sqrt();
    let place = |ahead: f64, sideways: f64| moved(moved(arc.center, towards, ahead), aside, sideways);
    vec![place(crossed_at, half), place(crossed_at, -half), place(radius, 0.0), place(-radius, 0.0)]
}
