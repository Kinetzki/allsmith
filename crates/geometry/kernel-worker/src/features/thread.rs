//! Real metric threads: a groove along a spiral in the side of a shaft or of a hole.

use allsmith_doc_model::{FeatureId, ShapeRef};
use allsmith_kernel_proto::SurfaceKind;
use allsmith_occt_bridge::{BooleanKind, Frame, OcctError, Origin, Profile, Shape, Spiral, coil, profile, revolve};
use glam::DVec3;

use super::{
    combine::combine,
    solid::{FLAT, name_swept},
};
use crate::{
    datum::moved,
    error::{Attempt, Rejection, Result, millimetres, positive, rejected},
    named::NamedShape,
    placement::rotation,
    sketch::polygon,
    state::PartState,
};

const MAX_TURNS: f64 = 150.0;

/// How far the groove reaches beyond the surface, in parts of the pitch. Its turns must not touch each other there.
const OVER: f64 = 0.08;

/// The groove of a metric thread, in parts of the pitch. It gets narrower with its depth, by 30 degrees on each side.
struct Form {
    depth: f64,
    /// From the middle to where a flank leaves the surface.
    opening: f64,
}

/// The height of the triangle from which the norm derives the depths.
const TRIANGLE: f64 = 0.866_025_403_784_438_6;
const NARROWING: f64 = 0.5 / TRIANGLE;
const IN_SHAFT: Form = Form { depth: 17.0 / 24.0 * TRIANGLE, opening: 7.0 / 16.0 };
const IN_HOLE: Form = Form { depth: 5.0 / 8.0 * TRIANGLE, opening: 3.0 / 8.0 };

pub struct Thread<'a> {
    pub face: &'a ShapeRef,
    pub pitch: f64,
    pub length: Option<f64>,
    pub from_end: bool,
    pub left_handed: bool,
    pub play: f64,
}

pub fn cut(state: &mut PartState, feature: FeatureId, thread: &Thread) -> Result<()> {
    let Thread { face, pitch, length, from_end, left_handed, play } = *thread;
    positive("the pitch", pitch)?;
    if !(0.0..=pitch / 4.0).contains(&play) {
        return Err(rejected("the play must be from 0 to a quarter of the pitch"));
    }
    let found = state.find(face)?;
    if state.topology()?.bodies[found.body].faces[found.shape].surface != SurfaceKind::Cylinder {
        return Err(rejected("a thread needs the round side of a shaft or of a hole"));
    }
    let body = state.bodies[found.body].solid.clone();
    let round = body.shape.round_face(found.shape).map_err(Rejection::from)?;
    if !round.is_whole {
        return Err(rejected("a thread needs a round face that goes all the way around"));
    }
    if pitch > round.radius {
        return Err(rejected(format!(
            "a pitch of {} is too large for a diameter of {}",
            millimetres(pitch),
            millimetres(2.0 * round.radius)
        )));
    }
    let is_partial = length.is_some_and(|length| length < round.length - FLAT);
    let length = length.filter(|_| is_partial).unwrap_or(round.length);
    if length / pitch > MAX_TURNS {
        return Err(rejected(format!(
            "the thread would have {:.0} turns, and more than {MAX_TURNS} take too long; use a shorter length",
            (length / pitch).ceil()
        )));
    }

    let axis = if from_end { reversed(&moved(&round.begin, round.length)) } else { round.begin };
    let into = if round.is_hole { 1.0 } else { -1.0 };
    let past = |end: &Frame| past_end(&body.shape, end, round.radius + into * pitch / 20.0, pitch);
    let start = -past(&reversed(&axis)).map_err(Rejection::from)?;
    let past_length = if is_partial { -0.5 } else { past(&moved(&axis, length)).map_err(Rejection::from)? };
    let end = length / pitch + past_length;
    if length < pitch || end - start < 1.0 {
        return Err(rejected("the thread is too short: at least one whole turn has to fit"));
    }

    let crest = round.radius + into * play;
    let cutter = Cutter { feature, axis, pitch, start, end, crest, into };
    let mut solid = body.clone();
    if play > 0.0 {
        let ring = cutter.ring(round.radius, &body.names[found.shape])?;
        solid = combine(&solid, &[ring], BooleanKind::Cut, feature)?;
    }
    let groove = cutter.groove(left_handed)?;
    state.bodies[found.body].solid = combine(&solid, &[groove], BooleanKind::Cut, feature)?;
    Ok(())
}

fn reversed(frame: &Frame) -> Frame {
    Frame { normal: frame.normal.map(|part| -part), ..*frame }
}

/// How far the middle of the groove may go beyond an end of the face, in parts of the pitch. It runs out into the open,
/// and stops before a shoulder or the floor of a hole. The end looks away from the face, and `radius` is in the groove.
fn past_end(body: &Shape, end: &Frame, radius: f64, pitch: f64) -> std::result::Result<f64, OcctError> {
    for (half_pitches, past) in [(1.0, -0.5), (2.0, -0.5), (3.0, 0.5)] {
        if body.is_solid_around(&moved(end, half_pitches * pitch / 2.0), radius)? {
            return Ok(past);
        }
    }
    Ok(1.0)
}

struct Cutter {
    feature: FeatureId,
    /// Runs along the thread, from the end of the face where it begins.
    axis: Frame,
    pitch: f64,
    /// Where the middle of the groove begins and ends, in pitches from there.
    start: f64,
    end: f64,
    /// The radius between the turns of the groove.
    crest: f64,
    /// The way into the material: 1 is away from the axis.
    into: f64,
}

impl Cutter {
    /// A half plane from the axis outwards, on which radius and height are drawn.
    fn half_plane(&self) -> Frame {
        let (x, normal) = (DVec3::from_array(self.axis.x_direction), DVec3::from_array(self.axis.normal));
        Frame { normal: x.cross(normal).to_array(), ..self.axis }
    }

    /// What play takes away all around, wherever the groove reaches. The face behind it stays the one it was.
    fn ring(&self, radius: f64, face: &str) -> Result<NamedShape> {
        let Self { feature, axis, pitch, crest, .. } = self;
        let outside = radius - self.into * OVER * pitch;
        let [low, high] = [crest.min(outside), crest.max(outside)];
        let [start, end] = [self.start - 0.5, self.end + 0.5].map(|turns| turns * pitch);
        let outline = profile(&self.half_plane(), &[polygon(&[[low, start], [high, start], [high, end], [low, end]])])
            .map_err(Rejection::from)?;
        let built =
            revolve(&outline.shape, axis.origin, axis.normal, 360.0).attempt("the play could not be cut off")?;
        let is_crest = |side: usize| (side == 1) == (self.into > 0.0);
        name_swept(built, *feature, |origin| {
            Some(match side_of(&outline, origin)? {
                0 => format!("{feature}/play/start"),
                2 => format!("{feature}/play/end"),
                side if is_crest(side) => face.to_owned(),
                _ => format!("{feature}/play/outside"),
            })
        })
    }

    fn groove(&self, left_handed: bool) -> Result<NamedShape> {
        let Self { feature, axis, pitch, start, end, crest, into } = self;
        let form = if *into > 0.0 { IN_HOLE } else { IN_SHAFT };
        // Counted from the middle of the part instead of the face, so that a screw and a nut that are drawn on the same
        // axis fit into each other.
        let height = DVec3::from_array(axis.origin).dot(DVec3::from_array(axis.normal)) / pitch + start;
        let turned = height.fract() * if left_handed { -360.0 } else { 360.0 };
        let turned = if *into > 0.0 { turned } else { turned + 180.0 };
        let x = rotation([0.0; 3], axis.normal, turned).transform_vector3(DVec3::from_array(axis.x_direction));
        let axis = Frame { x_direction: x.to_array(), ..moved(axis, start * pitch) };

        let at = |depth: f64| [crest + into * depth * pitch, (form.opening - depth * NARROWING) * pitch];
        let ([outside, wide], [bottom, narrow]) = (at(-OVER), at(form.depth));
        let mut corners = [[outside, -wide], [outside, wide], [bottom, narrow], [bottom, -narrow]];
        let mut roles = ["outside", "flank/end", "root", "flank/start"];
        if *into > 0.0 {
            // The bottom is further from the axis here, and an outline has to run counter-clockwise.
            corners.reverse();
            roles.swap(0, 2);
        }
        let half_plane = Self { axis, ..*self }.half_plane();
        let outline = profile(&half_plane, &[polygon(&corners)]).map_err(Rejection::from)?;
        let spiral = Spiral { axis, radius: *crest, pitch: *pitch, turns: end - start, left_handed };
        let built = coil(&outline.shape, &spiral).attempt("the thread could not be shaped")?;
        name_swept(built, *feature, |origin| {
            let role = roles[side_of(&outline, origin)?];
            let turn = origin.around.first()? + 1;
            Some(format!("{feature}/{role}/{turn}"))
        })
    }
}

/// The number of the side that a face comes from.
fn side_of(outline: &Profile, origin: &Origin) -> Option<usize> {
    outline.edges.iter().position(|edge| *edge == origin.source)
}
