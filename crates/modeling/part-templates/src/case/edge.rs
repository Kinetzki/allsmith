use allsmith_doc_model::Point2;
use allsmith_sketch_outline::{
    Loop, Region, Segment, SegmentKind,
    points::{cross, distance, dot, moved, way},
};

/// An outline as short straight pieces, counter-clockwise. That is close enough to tell what is near to it.
pub struct Edge(Vec<Point2>);

impl Edge {
    pub fn of(outline: &Loop) -> Self {
        let mut corners = Vec::new();
        for segment in Region::new(outline, &[]).edge.segments() {
            split(segment, 7, &mut corners);
        }
        Self(corners)
    }

    fn pieces(&self) -> impl Iterator<Item = [Point2; 2]> {
        let next = self.0.iter().cycle().skip(1);
        self.0.iter().zip(next).map(|(start, end)| [*start, *end])
    }

    /// How far a place is outside. Below 0 it is inside.
    pub fn outside(&self, place: Point2) -> f64 {
        let away = |[start, end]: [Point2; 2]| {
            let along = way(start, end);
            let share = dot(way(start, place), along) / dot(along, along);
            distance(moved(start, along, share.clamp(0.0, 1.0)), place)
        };
        let is_crossed = |[start, end]: &[Point2; 2]| {
            let is_right = cross(way(*start, *end), way(*start, place)) < 0.0;
            (start[1] > place[1]) != (end[1] > place[1]) && is_right == (start[1] > end[1])
        };
        let nearest = self.pieces().map(away).fold(f64::INFINITY, f64::min);
        let is_inside = self.pieces().filter(is_crossed).count() % 2 == 1;
        if is_inside { -nearest } else { nearest }
    }

    /// Where a straight way through `from` leads out, as distances from there. Below 0 that is behind it.
    pub fn exits(&self, from: Point2, along: Point2) -> impl Iterator<Item = f64> {
        self.pieces().filter_map(move |[start, end]| {
            let (piece, to_start) = (way(start, end), way(from, start));
            let turn = cross(along, piece);
            let is_met = turn > 1e-12 && (0.0..1.0).contains(&(cross(to_start, along) / turn));
            is_met.then(|| cross(to_start, piece) / turn)
        })
    }
}

/// Where the pieces of a curve start: one of a line, and twice as many of an arc for each of `times`.
fn split(segment: &Segment, times: u32, starts: &mut Vec<Point2>) {
    if times == 0 || segment.kind == SegmentKind::Line {
        return starts.push(segment.start);
    }
    let middle = segment.middle();
    for (start, end) in [(segment.start, middle), (middle, segment.end)] {
        split(&Segment { kind: SegmentKind::Arc, start, end, ..*segment }, times - 1, starts);
    }
}

/// Places on the sides of a box, half a millimetre apart at most.
pub fn places_around(corners: [Point2; 4]) -> impl Iterator<Item = Point2> {
    (0..4).flat_map(move |index| {
        let (start, end) = (corners[index], corners[(index + 1) % 4]);
        let steps = (distance(start, end) * 2.0).ceil().max(1.0);
        (0..steps as u32).map(move |step| moved(start, way(start, end), f64::from(step) / steps))
    })
}
