//! The two texts that every component shows. They are kept as seen from its symbol or footprint, so they go along with
//! it, also after they were moved on their own.

use std::fmt;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Angle, Frame, Symbol, TextPlace, Turn, UnitPlace};

const HALF_TURN: Angle = Angle::from_degrees(180);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Caption {
    /// Such as `R1`.
    Reference,
    /// Such as `10k`.
    Value,
}

impl Caption {
    pub const ALL: [Self; 2] = [Self::Reference, Self::Value];

    /// The one of the two that is meant.
    pub fn of<T>(self, reference: T, value: T) -> T {
        match self {
            Self::Reference => reference,
            Self::Value => value,
        }
    }
}

impl fmt::Display for Caption {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.of("reference", "value"))
    }
}

impl UnitPlace {
    /// Where the text stands as seen from the symbol, whether it was moved or not.
    pub fn caption(&self, caption: Caption, symbol: &Symbol) -> TextPlace {
        let own = caption.of(symbol.reference_text, symbol.value_text);
        caption.of(self.reference_text, self.value_text).unwrap_or(own)
    }
}

impl TextPlace {
    /// Where a text of a footprint stands on the board. `angle` is that of the footprint.
    pub fn on_board(self, footprint: &Frame, angle: Angle) -> Self {
        let angle = if footprint.is_mirrored() { angle - self.angle + HALF_TURN } else { angle + self.angle };
        Self { at: footprint.point(self.at), angle, ..self }
    }

    /// The way back: where a text on the board stands as seen from the footprint.
    pub fn off_board(self, footprint: &Frame, angle: Angle) -> Self {
        let angle = if footprint.is_mirrored() { angle - self.angle + HALF_TURN } else { self.angle - angle };
        Self { at: footprint.own_point(self.at), angle, ..self }
    }

    /// Where a text of a symbol stands on the page. It fills the same place as if it were mirrored with the symbol, but
    /// it never is.
    pub fn on_page(self, symbol: &Frame, turn: Turn) -> Self {
        let placed = Self { at: symbol.point(self.at), angle: self.angle + turn.into(), ..self };
        if symbol.is_mirrored() { placed.mirrored() } else { placed }
    }

    /// The way back: where a text on the page stands as seen from the symbol.
    pub fn off_page(self, symbol: &Frame, turn: Turn) -> Self {
        let text = if symbol.is_mirrored() { self.mirrored() } else { self };
        Self { at: symbol.own_point(self.at), angle: text.angle - turn.into(), ..text }
    }
}
