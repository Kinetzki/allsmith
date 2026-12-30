use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{SIZES, ScrewSize};

/// How much deeper the hole for an insert is than the insert, so that molten plastic has somewhere to go (A861).
const BELOW_INSERT: f64 = 1.0;
/// Of the cone of countersunk heads, in degrees.
const CONE: f64 = 90.0;

/// How a screw sits in its hole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ScrewFit {
    /// It goes through with little play.
    Fine,
    #[default]
    Medium,
    /// It goes through with much play.
    Coarse,
    /// The thread is cut into the hole.
    Thread,
    /// An insert of brass is melted into the hole, M2 to M6.
    Insert,
}

/// What sinks into the surface. Only a screw that goes through a hole has its head there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ScrewHead {
    /// The head lies on the surface.
    #[default]
    None,
    /// A counterbore for a cap screw. A button head fits as well.
    Cap,
    /// A cone of 90°, M2 to M10.
    Countersunk,
}

/// The upper end of a hole, written like that of a hole step.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export)]
pub enum HoleTop {
    Simple,
    Counterbore { diameter: f64, depth: f64 },
    Countersink { diameter: f64, angle: f64 },
}

/// A hole as the table has it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ScrewHole {
    pub size: &'static str,
    pub fit: ScrewFit,
    pub head: ScrewHead,
    pub diameter: f64,
    /// Only the hole for an insert has one. Any other is as deep as it is wanted.
    pub depth: Option<f64>,
    pub style: HoleTop,
    /// Such as `M3x0.5`, for a hole into which it is cut.
    pub thread: Option<String>,
}

/// All holes of the table, each size with its usual ones first.
pub fn holes() -> impl Iterator<Item = ScrewHole> {
    use {ScrewFit::*, ScrewHead::*};
    let heads = [None, Cap, Countersunk];
    SIZES.iter().flat_map(move |size| {
        let through = [Medium, Fine, Coarse].into_iter().flat_map(move |fit| heads.map(|head| (fit, head)));
        let all = through.chain([(Thread, None), (Insert, None)]);
        all.filter_map(|(fit, head)| hole(size, fit, head))
    })
}

/// None where the table has no such hole.
pub fn hole(size: &ScrewSize, fit: ScrewFit, head: ScrewHead) -> Option<ScrewHole> {
    let (diameter, depth, thread) = match fit {
        ScrewFit::Fine => (size.holes.fine, None, None),
        ScrewFit::Medium => (size.holes.medium, None, None),
        ScrewFit::Coarse => (size.holes.coarse, None, None),
        ScrewFit::Thread => (size.holes.thread, None, Some(size.thread())),
        ScrewFit::Insert => (size.insert?.hole, Some(size.insert?.length + BELOW_INSERT), None),
    };
    let goes_through = matches!(fit, ScrewFit::Fine | ScrewFit::Medium | ScrewFit::Coarse);
    let style = match head {
        ScrewHead::None => HoleTop::Simple,
        _ if !goes_through => return None,
        ScrewHead::Cap => HoleTop::Counterbore { diameter: size.counterbore.diameter, depth: size.counterbore.depth },
        ScrewHead::Countersunk => HoleTop::Countersink { diameter: size.countersink?, angle: CONE },
    };
    Some(ScrewHole { size: size.name, fit, head, diameter, depth, style, thread })
}
