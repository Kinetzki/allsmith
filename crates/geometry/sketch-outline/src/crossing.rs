//! Whether loops cross or touch. Few curves come close to each other, so boxes around them are compared first.

use allsmith_doc_model::Point2;

use crate::{
    Loop,
    bounds::Bounds,
    meeting::{meeting, meeting_between_ends, return_to},
    points::SAME_POINT,
    segment::Segment,
};

impl Loop {
    /// Where the loops cross or touch. Lines and arcs are compared exactly, and less than 1e-5 mm apart is touching.
    pub fn crossing(&self, other: &Loop) -> Option<Point2> {
        let (small, large) = if self.curves.len() < other.curves.len() { (self, other) } else { (other, self) };
        let mut near: Vec<Piece> = pieces(0, small).collect();
        let reach = near.iter().map(|piece| piece.bounds).reduce(Bounds::and)?;
        near.extend(pieces(1, large).filter(|piece| piece.bounds.meets(&reach)));
        find(near, |a, b| if a.line == b.line { None } else { meeting(a.segment, b.segment) })
    }

    /// Where the loop crosses or touches itself, as `crossing` does for two loops.
    pub fn crosses_itself(&self) -> Option<Point2> {
        among(std::slice::from_ref(self))
    }
}

/// Where one of the loops crosses or touches itself or another one.
pub fn among(loops: &[Loop]) -> Option<Point2> {
    let all = loops.iter().enumerate().flat_map(|(line, curves)| pieces(line, curves)).collect();
    find(all, |a, b| if a.line == b.line { within(&loops[a.line], a, b) } else { meeting(a.segment, b.segment) })
}

/// Joined curves share an end, which is no crossing.
fn within(line: &Loop, a: &Piece, b: &Piece) -> Option<Point2> {
    let count = line.curves.len();
    if count == 2 {
        meeting_between_ends(a.segment, b.segment)
    } else if (a.index + 1) % count == b.index {
        return_to(a.segment, b.segment)
    } else if (b.index + 1) % count == a.index {
        return_to(b.segment, a.segment)
    } else {
        meeting(a.segment, b.segment)
    }
}

/// A curve of one of several loops.
struct Piece<'a> {
    line: usize,
    index: usize,
    segment: &'a Segment,
    /// With room for curves that touch without crossing.
    bounds: Bounds,
}

fn pieces(line: usize, curves: &Loop) -> impl Iterator<Item = Piece<'_>> {
    let numbered = curves.segments().enumerate();
    numbered.map(move |(index, segment)| Piece { line, index, segment, bounds: segment.bounds().grown(SAME_POINT) })
}

/// Goes through the pairs of pieces with boxes that meet, from left to right, until `meeting` finds a place.
fn find(mut pieces: Vec<Piece>, meeting: impl Fn(&Piece, &Piece) -> Option<Point2>) -> Option<Point2> {
    pieces.sort_by(|a, b| a.bounds.min[0].total_cmp(&b.bounds.min[0]));
    pieces.iter().enumerate().find_map(|(index, piece)| {
        let beside = pieces[index + 1..].iter().take_while(|other| other.bounds.min[0] <= piece.bounds.max[0]);
        beside.filter(|other| piece.bounds.meets(&other.bounds)).find_map(|other| meeting(piece, other))
    })
}
