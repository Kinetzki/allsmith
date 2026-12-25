use allsmith_doc_model::{FeatureId, HoleDepth, HoleStyle, Point2};
use allsmith_occt_bridge::{Frame, Loop, Origin, Region, Relation, Segment, SegmentKind, profile, revolve};
use glam::DVec3;

use crate::{
    error::{Attempt, Rejection, Result, positive, rejected},
    named::NamedShape,
    placement::on_plane,
    state::PartState,
};

pub struct Drill {
    pub diameter: f64,
    pub depth: HoleDepth,
    pub style: HoleStyle,
}

/// One solid per free-standing point of the sketch, shaped like the material to remove.
pub fn cutters(
    state: &PartState,
    feature: FeatureId,
    sketch: FeatureId,
    drill: &Drill,
    body: &NamedShape,
) -> Result<Vec<NamedShape>> {
    let placed = state.sketch(sketch)?;
    let points = allsmith_sketch_outline::free_points(&placed.sketch);
    if points.is_empty() {
        return Err(rejected("the sketch has no free-standing point to drill at"));
    }
    let measures = body.shape.measure().map_err(Rejection::from)?;
    let (low, high) = (DVec3::from_array(measures.bounds_min), DVec3::from_array(measures.bounds_max));
    let normal = DVec3::from_array(placed.frame.normal);
    points
        .into_iter()
        .map(|(id, at)| {
            let top = on_plane(&placed.frame, at);
            // Long enough to leave the body in any direction, so patterns may turn the hole.
            let through = 2.0 * (top.distance(low.midpoint(high)) + low.distance(high));
            let steps = drill.steps(through)?;
            // The outline is drawn as radius against depth, from the axis outwards.
            let x = DVec3::from_array(placed.frame.x_direction);
            let half = Frame { origin: top.to_array(), x_direction: x.to_array(), normal: x.cross(-normal).to_array() };
            let outline = profile(&half, &[region(&steps)]).map_err(Rejection::from)?;
            let built = revolve(&outline.shape, top.to_array(), (-normal).to_array(), 360.0)
                .attempt("the hole could not be shaped")?;
            let name = |origin: &Origin| {
                let step = outline.edges.iter().position(|edge| *edge == origin.source)?;
                (origin.relation == Relation::FromEdge).then(|| format!("{feature}/{}/{id}", steps[step].role))
            };
            Ok(NamedShape::new(built, &feature.to_string(), name).map_err(Rejection::from)?)
        })
        .collect()
}

/// A corner of the outline, and the role of the face made by the line that starts there.
struct Step {
    corner: Point2,
    role: &'static str,
}

impl Drill {
    fn steps(&self, through: f64) -> Result<Vec<Step>> {
        positive("the diameter", self.diameter)?;
        let radius = self.diameter / 2.0;
        let depth = match self.depth {
            HoleDepth::Blind { depth } => {
                positive("the depth", depth)?;
                depth
            }
            HoleDepth::Through => through,
        };
        let step = |x: f64, y: f64, role| Step { corner: [x, y], role };
        let mut steps = vec![step(0.0, 0.0, "top")];
        match self.style {
            HoleStyle::Simple => steps.push(step(radius, 0.0, "side")),
            HoleStyle::Counterbore { diameter, depth: bore } => {
                positive("the counterbore depth", bore)?;
                check_wider(diameter, self.diameter)?;
                check_deeper(depth, bore)?;
                steps.push(step(diameter / 2.0, 0.0, "counterbore"));
                steps.push(step(diameter / 2.0, bore, "counterbore_floor"));
                steps.push(step(radius, bore, "side"));
            }
            HoleStyle::Countersink { diameter, angle } => {
                check_wider(diameter, self.diameter)?;
                if !(angle > 0.0 && angle < 180.0) {
                    return Err(rejected("the countersink angle must be between 0 and 180 degrees"));
                }
                let sink = (diameter / 2.0 - radius) / (angle / 2.0).to_radians().tan();
                check_deeper(depth, sink)?;
                steps.push(step(diameter / 2.0, 0.0, "countersink"));
                steps.push(step(radius, sink, "side"));
            }
        }
        steps.push(step(radius, depth, "floor"));
        steps.push(step(0.0, depth, "axis"));
        Ok(steps)
    }
}

fn check_wider(outer: f64, hole: f64) -> Result<()> {
    if outer.is_finite() && outer > hole {
        Ok(())
    } else {
        Err(rejected("the hole's head must be wider than the hole"))
    }
}

fn check_deeper(hole: f64, head: f64) -> Result<()> {
    if head < hole { Ok(()) } else { Err(rejected("the hole's head is deeper than the hole")) }
}

fn region(steps: &[Step]) -> Region {
    let corners = steps.iter().map(|step| step.corner);
    let segments = corners.clone().zip(corners.cycle().skip(1)).map(|(start, end)| Segment {
        kind: SegmentKind::Line,
        start,
        end,
        center: [0.0; 2],
        radius: 0.0,
        clockwise: false,
    });
    Region { loops: vec![Loop { segments: segments.collect() }] }
}
