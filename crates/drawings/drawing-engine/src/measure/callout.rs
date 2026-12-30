//! What stands at a hole. The numbers are those of the step that drilled it, because its walls alone do not tell how
//! deep it is meant to be, nor which holes belong together (A760).

use std::collections::BTreeMap;

use allsmith_doc_model::{DimensionTolerance, DisplayUnits, FeatureKind, HoleDepth, HoleStyle};
use allsmith_kernel_proto::FaceInfo;

use super::{
    circle::{self, Circle},
    target::Located,
};
use crate::{number::Unit, text::Row};

/// The part of a hole that has its diameter.
const WALL: &str = "side";
const SAME_SIZE: f64 = 1e-6;

const NO_HOLE: &str = "a hole callout needs the round edge or the wall of a hole";
const THREAD_HAS_A_CLASS: &str =
    "a threaded hole takes no tolerance here; write its class into the thread, such as M6x1-6H";

pub struct Callout {
    pub diameter: f64,
    pub rows: Vec<Row>,
    /// What the arrow points at.
    pub circle: Circle,
}

/// A round shape that no hole step made shows its diameter.
pub fn of(
    located: &Located<'_>,
    units: DisplayUnits,
    tolerance: Option<DimensionTolerance>,
) -> Result<Callout, String> {
    let picked = circle::of(located).map_err(|_| NO_HOLE.to_owned());
    let Some(hole) = Hole::behind(located) else {
        let circle = picked?;
        let mut row = Row::default();
        row.size("⌀", circle.radius * 2.0, Unit::Length(units), tolerance);
        return Ok(Callout { diameter: circle.radius * 2.0, rows: vec![row], circle });
    };
    // A countersink, a flat floor and a rim in a curved surface are no circles.
    let circle = match (picked, hole.wall) {
        (Err(_), Some(wall)) => circle::of(&located.beside(wall)),
        (picked, _) => picked,
    }?;
    let rows = hole.rows(units, tolerance)?;
    Ok(Callout { diameter: hole.diameter * hole.factor, rows, circle })
}

/// A hole with the numbers of its step.
struct Hole<'a> {
    diameter: f64,
    depth: HoleDepth,
    style: HoleStyle,
    thread: Option<&'a str>,
    /// How much larger the hole is than its step says, because its body was scaled later.
    factor: f64,
    /// How many of its size the step and its repeats made.
    count: usize,
    wall: Option<&'a FaceInfo>,
}

impl<'a> Hole<'a> {
    /// The hole that the shape belongs to, by the names of its faces.
    fn behind(located: &Located<'a>) -> Option<Self> {
        let drilled = faces_in(located.name()).filter_map(Made::read).filter_map(|made| {
            let step = located.features.iter().find(|feature| feature.id.to_string() == made.step)?;
            let FeatureKind::Hole { diameter, depth, style, thread, .. } = &step.kind else { return None };
            Some((made, *diameter, *depth, *style, thread.as_deref()))
        });
        let (made, diameter, depth, style, thread) = drilled.min_by_key(|(made, ..)| made.role != WALL)?;

        let mut walls: BTreeMap<Place<'a>, Option<&FaceInfo>> = BTreeMap::new();
        let all = located.faces().filter_map(|face| Some((Made::read(&face.reference.name)?, face)));
        for (other, face) in all.filter(|(other, _)| other.step == made.step) {
            let wall = walls.entry(other.place).or_default();
            if other.role == WALL {
                *wall = Some(face);
            }
        }
        let wall = walls.get(&made.place).copied().flatten();
        let radius = wall.and_then(|wall| wall.radius);
        let scaled = radius.map(|radius| radius * 2.0 / diameter).filter(|scaled| !is_same(Some(*scaled), Some(1.0)));
        Some(Self {
            diameter,
            depth,
            style,
            thread,
            factor: scaled.unwrap_or(1.0),
            count: walls.values().filter(|other| is_same(other.and_then(|wall| wall.radius), radius)).count(),
            wall,
        })
    }

    fn rows(&self, units: DisplayUnits, tolerance: Option<DimensionTolerance>) -> Result<Vec<Row>, String> {
        let unit = Unit::Length(units);
        let length = |value: f64| unit.format(value * self.factor);
        let depth = match self.depth {
            HoleDepth::Blind { depth } => format!(" ↧{}", length(depth)),
            HoleDepth::Through => String::new(),
        };
        let mut first = Row::default();
        if self.count > 1 {
            first.text(&format!("{}× ", self.count));
        }
        let mut below = Vec::new();
        match self.thread {
            Some(_) if tolerance.is_some() => return Err(THREAD_HAS_A_CLASS.to_owned()),
            Some(thread) => {
                first.text(thread);
                if !depth.is_empty() {
                    below.push(Row::of(&format!("⌀{}{depth}", length(self.diameter))));
                }
            }
            None => {
                first.size("⌀", self.diameter * self.factor, unit, tolerance);
                first.text(&depth);
            }
        }
        match self.style {
            HoleStyle::Simple => {}
            HoleStyle::Counterbore { diameter, depth } => {
                below.push(Row::of(&format!("⌴ ⌀{} ↧{}", length(diameter), length(depth))));
            }
            HoleStyle::Countersink { diameter, angle } => {
                below.push(Row::of(&format!("⌵ ⌀{} × {}", length(diameter), Unit::Degrees.format(angle))));
            }
        }
        Ok(std::iter::once(first).chain(below).collect())
    }
}

fn is_same(a: Option<f64>, b: Option<f64>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => (a - b).abs() < SAME_SIZE * b,
        (a, b) => a == b,
    }
}

/// Where a face comes from, as its name says: `<step>/<role>/<point>`, behind the copies on the way to it.
struct Made<'a> {
    step: &'a str,
    role: &'a str,
    place: Place<'a>,
}

/// Which of a step's holes it is: the copies, each as the step that made them and its number, and the point.
type Place<'a> = (Vec<[&'a str; 2]>, &'a str);

impl<'a> Made<'a> {
    fn read(name: &'a str) -> Option<Self> {
        let parts: Vec<&str> = name.split('/').collect();
        let (mut rest, mut copies) = (parts.as_slice(), Vec::new());
        loop {
            rest = match rest {
                [by, "copy", number, inner @ ..] => {
                    copies.push([*by, *number]);
                    inner
                }
                // A body that was split has no more holes than before.
                [_, "back", inner @ ..] => inner,
                [step, role, point] => return Some(Self { step, role, place: (copies, point) }),
                _ => return None,
            };
        }
    }
}

/// The two faces beside an edge, or the face itself. Names in brackets are part of another name.
fn faces_in(name: &str) -> impl Iterator<Item = &str> {
    let mut depth = 0;
    name.split(move |sign| {
        match sign {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        sign == '|' && depth == 0
    })
}
