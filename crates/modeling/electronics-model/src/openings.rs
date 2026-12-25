//! What pads leave open in the solder mask and how much paste they get, by KiCad's rules.

use crate::{Length, Openings, Pad, PadShape, Patch, Size};

/// Lies around the middle of the pad's copper, before turning. Nothing is left of it when the margin is too narrow.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Opening {
    pub patches: Vec<Patch>,
    /// Another surface, and how much of it is to be taken away all along its edge. Only pads with an own shape
    /// have one.
    pub narrowed: Option<(Vec<Patch>, Length)>,
}

impl Pad {
    pub fn mask_opening(&self, openings: &Openings) -> Opening {
        if !self.has_copper() {
            return self.shape.patches().into();
        }
        let margin = self.rules.mask_margin.unwrap_or(openings.mask_margin).nm();
        // The size of a custom pad is that of its base, so what is drawn around it can still leave an opening.
        let limit = -self.shape.size().smaller().nm() / 2;
        widened(&self.shape, [margin.max(limit); 2])
    }

    pub fn paste_opening(&self, openings: &Openings) -> Opening {
        if !self.has_copper() {
            return self.shape.patches().into();
        }
        let margin = self.rules.paste_margin.unwrap_or(openings.paste_margin);
        let ratio = self.rules.paste_ratio.unwrap_or(openings.paste_ratio);
        let Size { width, height } = self.shape.size();
        widened(&self.shape, [width, height].map(|side| (margin + ratio.of(side)).nm()))
    }

    /// Without any, a pad is an opening itself, so no margin is added.
    fn has_copper(&self) -> bool {
        self.layers.iter().any(|layer| layer.copper().is_some())
    }
}

impl From<Vec<Patch>> for Opening {
    fn from(patches: Vec<Patch>) -> Self {
        Self { patches, narrowed: None }
    }
}

/// The shape with its sides moved outwards by a margin along x and one along y, or inwards by negative ones.
fn widened(shape: &PadShape, [x, y]: [i64; 2]) -> Opening {
    let moved = |size: Size| Size::new(moved_by(size.width, 2 * x), moved_by(size.height, 2 * y));
    let widened = match shape {
        PadShape::Circle { diameter } => PadShape::Circle { diameter: moved_by(*diameter, 2 * x) },
        PadShape::Oval { size } => PadShape::Oval { size: moved(*size) },
        PadShape::Rectangle { size } => PadShape::Rounded { size: moved(*size), radius: Length::from_nm(x.max(0)) },
        PadShape::Rounded { size, radius } if x == y => {
            PadShape::Rounded { size: moved(*size), radius: moved_by(*radius, x).max(Length::ZERO) }
        }
        PadShape::Rounded { size, radius } => {
            let part = radius.mm() / size.smaller().mm();
            let radius = (part * moved(*size).smaller().nm() as f64).round() as i64;
            PadShape::Rounded { size: moved(*size), radius: Length::from_nm(radius) }
        }
        PadShape::Custom { base, size, .. } if x < 0 => {
            // Only its base follows the margin along y.
            let base = PadShape::Custom { base: *base, size: moved(*size), drawings: Vec::new() };
            let patches = if base.size().smaller() > Length::ZERO { base.patches() } else { Vec::new() };
            return Opening { patches, narrowed: Some((shape.patches(), Length::from_nm(-x))) };
        }
        PadShape::Custom { .. } => {
            return shape.patches().into_iter().map(|patch| patch.grown(x)).collect::<Vec<_>>().into();
        }
    };
    if widened.size().smaller() > Length::ZERO { widened.patches().into() } else { Opening::default() }
}

fn moved_by(length: Length, nanometres: i64) -> Length {
    Length::from_nm(length.nm() + nanometres)
}
