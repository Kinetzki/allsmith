//! Cuts many small loops out of a region.

use crate::{Loop, Region, bounds::Bounds, inside::contains, meeting::meeting, points::SAME_POINT, segment::Segment};

/// A curve with a box around it, which spares most of the comparisons.
type Boxed<'a> = (Bounds, &'a Segment);

impl Region {
    /// Cuts out the holes that fit. The others are left out, and their positions in `holes` are the second result.
    ///
    /// A hole fits if it lies wholly inside, and neither touches a line of the region nor a hole that was cut before it.
    /// The region and each hole must not cross themselves.
    pub fn cut(&self, holes: &[Loop]) -> (Self, Vec<usize>) {
        let edge: Vec<Boxed> = self.edge.segments().map(|segment| (segment.bounds(), segment)).collect();
        let mut cutouts: Vec<(Bounds, Loop)> =
            self.cutouts.iter().map(|cutout| (cutout.bounds(), cutout.clone())).collect();
        let mut left_out = Vec::new();
        for (index, hole) in holes.iter().enumerate() {
            let bounds = hole.bounds().grown(SAME_POINT);
            let mut near = cutouts.iter().filter(|(around, _)| around.meets(&bounds));
            if near.all(|(_, cutout)| lie_apart(cutout, hole)) && lies_within(&edge, hole, &bounds) {
                cutouts.push((bounds, hole.running(false)));
            } else {
                left_out.push(index);
            }
        }
        let cutouts = cutouts.into_iter().map(|(_, cutout)| cutout).collect();
        (Self { edge: self.edge.clone(), cutouts }, left_out)
    }
}

fn lie_apart(a: &Loop, b: &Loop) -> bool {
    a.crossing(b).is_none() && !contains(a.segments(), b.start()) && !contains(b.segments(), a.start())
}

/// `bounds` has room for curves that touch without crossing.
fn lies_within(edge: &[Boxed], hole: &Loop, bounds: &Bounds) -> bool {
    let touches = |(_, segment): &Boxed| hole.segments().any(|curve| meeting(segment, curve).is_some());
    if edge.iter().filter(|(around, _)| around.meets(bounds)).any(touches) {
        return false;
    }
    let [x, y] = hole.start();
    // The other curves have no say in whether the edge goes around this point.
    let beside = edge.iter().filter(|(Bounds { min, max }, _)| min[1] <= y && y <= max[1] && x <= max[0]);
    contains(beside.map(|(_, segment)| *segment), [x, y])
}
