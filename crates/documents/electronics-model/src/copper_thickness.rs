use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{CopperLayer, Length};

/// Of the finished board, plating included, as manufacturers name it (D122).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct CopperThickness {
    /// On the front and on the back.
    pub outer: Length,
    /// On every layer between them.
    pub inner: Length,
}

impl CopperThickness {
    /// What manufacturers make unless somebody asks for more: 1 oz/ft² outside and half of it inside (D123).
    pub const USUAL: Self = Self { outer: Length::from_um(35), inner: Length::from_nm(17_500) };

    pub fn is_usual(&self) -> bool {
        *self == Self::USUAL
    }

    pub fn on(self, layer: CopperLayer) -> Length {
        if layer.side().is_some() { self.outer } else { self.inner }
    }

    /// Of all layers of a board together.
    pub fn total(self, copper_layers: u8) -> Length {
        CopperLayer::stack(copper_layers).fold(Length::ZERO, |sum, layer| sum + self.on(layer))
    }
}

impl Default for CopperThickness {
    fn default() -> Self {
        Self::USUAL
    }
}
