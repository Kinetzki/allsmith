use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Angle, Frame, LayerSet, Length, Patch, Point, Ratio, Shape, Size};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Pad {
    /// The number of the pin that leads here. Several pads can share it. Empty when no pin does.
    #[serde(default)]
    pub number: String,
    pub kind: PadKind,
    /// The middle of the hole, or of the copper when there is none.
    pub at: Point,
    #[serde(default)]
    pub angle: Angle,
    pub shape: PadShape,
    /// From the middle of the hole to that of the copper, before turning.
    #[serde(default)]
    pub offset: Point,
    /// Round when both are equal, otherwise a slot with round ends.
    #[serde(default)]
    pub hole: Option<Size>,
    pub layers: LayerSet,
    #[serde(default)]
    pub rules: PadRules,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PadKind {
    Surface,
    /// With a hole whose wall conducts.
    Through,
    /// Copper without solder paste, as at the edge of a plug-in card.
    Contact,
    /// A hole without copper on its wall.
    Hole,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum PadShape {
    Circle {
        diameter: Length,
    },
    Oval {
        size: Size,
    },
    Rectangle {
        size: Size,
    },
    Rounded {
        size: Size,
        /// Of the corners.
        radius: Length,
    },
    /// Everything drawn, joined with a base in the middle where tracks end.
    Custom {
        base: PadBase,
        size: Size,
        drawings: Vec<PadDrawing>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PadBase {
    Circle,
    Rectangle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PadDrawing {
    pub shape: Shape,
    pub width: Length,
    pub filled: bool,
}

/// What a pad sets for itself. The rest comes from the board's rules.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PadRules {
    #[serde(default)]
    pub clearance: Option<Length>,
    /// How much larger the opening in the solder mask is on every side.
    #[serde(default)]
    pub mask_margin: Option<Length>,
    /// How much larger the solder paste is on every side. Usually it is smaller.
    #[serde(default)]
    pub paste_margin: Option<Length>,
    /// The same as a part of the pad's size, added to `paste_margin`.
    #[serde(default)]
    pub paste_ratio: Option<Ratio>,
    #[serde(default)]
    pub area: Option<AreaJoin>,
    #[serde(default)]
    pub spoke_width: Option<Length>,
    #[serde(default)]
    pub spoke_gap: Option<Length>,
}

/// How a copper area meets a pad of its own net.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AreaJoin {
    #[default]
    Spokes,
    Solid,
    /// Spokes to pads with a hole, solid to all others.
    SpokesForHoles,
    None,
}

impl Pad {
    /// The copper, seen from the footprint's origin.
    pub fn patches(&self) -> Vec<Patch> {
        let frame = Frame::new(self.at, self.angle).then(&Frame::new(self.offset, Angle::ZERO));
        self.shape.patches().iter().map(|patch| patch.placed(&frame)).collect()
    }

    /// KiCad gives an unplated hole a pad of the same size, which leaves no copper. A larger one leaves a ring.
    pub fn is_only_a_hole(&self) -> bool {
        let is_round = matches!(self.shape, PadShape::Circle { .. } | PadShape::Oval { .. });
        let size = self.shape.size();
        let is_drilled_away = self.hole.is_some_and(|hole| size.width <= hole.width && size.height <= hole.height);
        self.kind == PadKind::Hole && is_round && is_drilled_away && self.offset == Point::ORIGIN
    }

    /// The hole, seen from the footprint's origin.
    pub fn hole_patch(&self) -> Option<Patch> {
        self.hole.map(|size| oval(size).placed(&Frame::new(self.at, self.angle)))
    }
}

impl PadShape {
    /// The width and height of the box around it, before turning. Of a custom shape, that of its base.
    pub fn size(&self) -> Size {
        match self {
            Self::Circle { diameter } => Size::square(*diameter),
            Self::Oval { size } | Self::Rectangle { size } | Self::Rounded { size, .. } | Self::Custom { size, .. } => {
                *size
            }
        }
    }

    /// Where the first of four spokes to a copper area leads, before turning. As in KiCad, those of round pads lie
    /// between the axes (A133).
    pub fn spoke_angle(&self) -> Angle {
        match self {
            Self::Circle { .. } | Self::Custom { base: PadBase::Circle, .. } => Angle::from_degrees(45),
            _ => Angle::ZERO,
        }
    }

    /// The surface around the origin.
    pub fn patches(&self) -> Vec<Patch> {
        match self {
            Self::Circle { diameter } => vec![Patch::disc(Point::ORIGIN, diameter.nm() / 2)],
            Self::Oval { size } => vec![oval(*size)],
            Self::Rectangle { size } => vec![rounded(*size, Length::ZERO)],
            Self::Rounded { size, radius } => vec![rounded(*size, *radius)],
            Self::Custom { base, size, drawings } => {
                let base = match base {
                    PadBase::Circle => Patch::disc(Point::ORIGIN, size.width.nm() / 2),
                    PadBase::Rectangle => rounded(*size, Length::ZERO),
                };
                let drawn = drawings.iter().flat_map(|drawing| drawing.shape.patches(drawing.width, drawing.filled));
                std::iter::once(base).chain(drawn).collect()
            }
        }
    }
}

fn oval(size: Size) -> Patch {
    rounded(size, Length::from_nm(size.smaller().nm() / 2))
}

/// A rectangle whose corners have this radius. At half of its smaller side it becomes an oval or a circle.
fn rounded(size: Size, radius: Length) -> Patch {
    let radius = radius.nm().clamp(0, size.smaller().nm() / 2);
    let (x, y) = (size.width.nm() / 2 - radius, size.height.nm() / 2 - radius);
    let core = match (x > 0, y > 0) {
        (true, true) => vec![Point::nm(-x, -y), Point::nm(x, -y), Point::nm(x, y), Point::nm(-x, y)],
        (true, false) => vec![Point::nm(-x, 0), Point::nm(x, 0)],
        (false, true) => vec![Point::nm(0, -y), Point::nm(0, y)],
        (false, false) => vec![Point::ORIGIN],
    };
    Patch { core, radius }
}
