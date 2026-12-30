//! A line of letters as one solid.

use std::array::from_fn;

use allsmith_doc_model::{FeatureId, Point2, TextAlign};
use allsmith_lettering::{Area, Font, Outline, Piece};
use allsmith_occt_bridge::{self as occt, BooleanKind, Frame, Origin, Relation, Shape};
use glam::DVec3;

use super::combine::combine;
use crate::{
    error::{Attempt, Rejection, Result, positive, rejected},
    named::NamedShape,
    placement::{on_plane, rotation},
};

pub struct Line<'a> {
    pub text: &'a str,
    /// That of a capital letter.
    pub height: f64,
    pub align: TextAlign,
}

/// The plane with its origin at `at`, turned around that point.
pub fn turned(plane: &Frame, at: Point2, degrees: f64) -> Result<Frame> {
    if !(at[0].is_finite() && at[1].is_finite() && degrees.is_finite()) {
        return Err(rejected("the place of the text is not a number"));
    }
    let origin = on_plane(plane, at).to_array();
    let x = rotation(origin, plane.normal, degrees).transform_vector3(DVec3::from_array(plane.x_direction));
    Ok(Frame { origin, x_direction: x.to_array(), normal: plane.normal })
}

/// The letters stand on the X axis of `frame` and reach `depth` along its normal, or against it if that is negative.
pub fn solid(feature: FeatureId, line: &Line, frame: &Frame, depth: f64) -> Result<NamedShape> {
    let Line { text, height, align } = *line;
    positive("the height", height)?;
    let font = Font::embedded().attempt("the letters cannot be drawn")?;
    let letters = font.outlines(text, height).map_err(|missing| rejected(missing.to_string()))?;
    let shift = match align {
        TextAlign::Left => 0.0,
        TextAlign::Center => -font.width(text, height) / 2.0,
        TextAlign::Right => -font.width(text, height),
    };
    let frame = Frame { origin: on_plane(frame, [shift, 0.0]).to_array(), ..*frame };
    let strokes = (1..)
        .zip(&letters)
        .flat_map(|(letter, drawn)| (1..).zip(&drawn.areas).map(move |(area, shape)| Stroke { letter, area, shape }));
    let mut solids = Vec::new();
    for group in overlapping(strokes) {
        // One name for their caps, so that those become one face.
        let cap = group.iter().map(Stroke::number).min().unwrap_or_default();
        let of_group =
            group.iter().map(|stroke| stroke.solid(feature, cap, &frame, depth)).collect::<Result<Vec<_>>>()?;
        solids.push(match of_group.as_slice() {
            [] => continue,
            [only] => only.clone(),
            [first, others @ ..] => combine(first, others, BooleanKind::Union, feature)?,
        });
    }
    if solids.is_empty() {
        return Err(rejected("the text has nothing that could be seen"));
    }
    together(&solids)
}

/// An area of a letter. Both numbers count from 1.
struct Stroke<'a> {
    letter: usize,
    area: usize,
    shape: &'a Area,
}

impl Stroke<'_> {
    fn number(&self) -> [usize; 2] {
        [self.letter, self.area]
    }

    /// The corners of a box that holds it.
    fn bounds(&self) -> [Point2; 2] {
        let points = self.shape.edge.pieces.iter().flat_map(|piece| match *piece {
            Piece::Line { to } => [to, to],
            Piece::Curve { over, to } => [over, to],
        });
        points.fold([[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]], |bounds, at| around(bounds, [at, at]))
    }

    fn solid(&self, feature: FeatureId, cap: [usize; 2], frame: &Frame, depth: f64) -> Result<NamedShape> {
        let outline = occt::profile(frame, &[region(self.shape)]).map_err(Rejection::from)?;
        let way = DVec3::from_array(frame.normal) * depth;
        let built = occt::extrude(&outline.shape, way.to_array()).attempt("the letters could not be shaped")?;
        let of_letter = |[letter, area]: [usize; 2], role: &str| format!("{feature}/{letter}/{area}/{role}");
        let sides: Vec<String> = (1..)
            .zip(self.shape.outlines())
            .flat_map(|(line, outline)| (1..=outline.pieces.len()).map(move |piece| format!("side/{line}/{piece}")))
            .collect();
        let name = |origin: &Origin| match origin.relation {
            Relation::Start => Some(of_letter(cap, "cap/start")),
            Relation::End => Some(of_letter(cap, "cap/end")),
            Relation::FromEdge => {
                let side = outline.edges.iter().position(|edge| *edge == origin.source)?;
                Some(of_letter(self.number(), &sides[side]))
            }
            _ => None,
        };
        Ok(NamedShape::new(built, &feature.to_string(), name).map_err(Rejection::from)?)
    }
}

/// Puts what may overlap into one group, going by boxes. A letter and its cedilla do, and so may a letter and an accent
/// that is a character of its own.
fn overlapping<'a>(strokes: impl Iterator<Item = Stroke<'a>>) -> Vec<Vec<Stroke<'a>>> {
    let mut groups: Vec<([Point2; 2], Vec<Stroke>)> = Vec::new();
    for stroke in strokes {
        let (mut bounds, mut group) = (stroke.bounds(), vec![stroke]);
        while let Some(at) = groups.iter().position(|(other, _)| do_overlap(bounds, *other)) {
            let (other, strokes) = groups.remove(at);
            bounds = around(bounds, other);
            group.extend(strokes);
        }
        groups.push((bounds, group));
    }
    groups.into_iter().map(|(_, group)| group).collect()
}

fn do_overlap([low, high]: [Point2; 2], [other_low, other_high]: [Point2; 2]) -> bool {
    (0..2).all(|axis| low[axis] <= other_high[axis] && other_low[axis] <= high[axis])
}

fn around([low, high]: [Point2; 2], [other_low, other_high]: [Point2; 2]) -> [Point2; 2] {
    [from_fn(|axis| low[axis].min(other_low[axis])), from_fn(|axis| high[axis].max(other_high[axis]))]
}

/// One shape of several that do not touch each other.
fn together(solids: &[NamedShape]) -> Result<NamedShape> {
    let shapes: Vec<Shape> = solids.iter().map(|solid| solid.shape.clone()).collect();
    let shape = occt::compound(&shapes).map_err(Rejection::from)?;
    Ok(NamedShape { shape, names: solids.iter().flat_map(|solid| solid.names.iter().cloned()).collect() })
}

fn region(area: &Area) -> occt::Region {
    let line = |outline: &Outline| occt::Loop { segments: outline.drawn().map(segment).collect() };
    occt::Region { loops: area.outlines().map(line).collect() }
}

fn segment((start, piece): (Point2, Piece)) -> occt::Segment {
    let (kind, center) = match piece {
        Piece::Line { .. } => (occt::SegmentKind::Line, [0.0; 2]),
        Piece::Curve { over, .. } => (occt::SegmentKind::Parabola, over),
    };
    occt::Segment { kind, start, end: piece.to(), center, radius: 0.0, clockwise: false }
}
