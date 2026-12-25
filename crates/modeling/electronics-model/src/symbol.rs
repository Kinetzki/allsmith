use allsmith_ids::SymbolId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{Length, LibraryRef, Point, Shape, TextPlace, Turn};

/// The project's own copy of a symbol (A147). A component refers to it, so correcting it corrects all of them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, rename = "CircuitSymbol")]
pub struct Symbol {
    pub id: SymbolId,
    pub name: String,
    /// Where it was copied from.
    #[serde(default)]
    pub source: Option<LibraryRef>,
    #[serde(default)]
    pub kind: SymbolKind,
    /// The letters in front of the number in a reference, such as `R`.
    pub prefix: String,
    /// The value a new component starts with.
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub datasheet: String,
    /// The footprint its library proposes.
    #[serde(default)]
    pub footprint: Option<LibraryRef>,
    /// What a new component starts with.
    #[serde(default)]
    pub presence: Presence,
    #[serde(default)]
    pub pin_labels: PinLabels,
    pub reference_text: TextPlace,
    pub value_text: TextPlace,
    /// A component with several units can have each on another place or page.
    pub units: Vec<SymbolUnit>,
}

impl Symbol {
    /// The pins of all units.
    pub fn pins(&self) -> impl Iterator<Item = &Pin> {
        self.units.iter().flat_map(|unit| &unit.pins)
    }

    /// The pin that names the net where a supply symbol stands. A mark such as PWR_FLAG has none (A121, A122).
    pub fn naming_pin(&self) -> Option<&Pin> {
        let mut pins = self.pins();
        pins.next().filter(|pin| self.kind == SymbolKind::Supply && pin.kind == PinKind::PowerInput)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SymbolKind {
    #[default]
    Part,
    /// GND, +3V3 and the like, and marks such as PWR_FLAG. They stand on pages without being components.
    Supply,
}

/// Where a component belongs. All of them, unless a mark in KiCad says otherwise (A176).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Presence {
    pub on_board: bool,
    /// In the bill of materials.
    pub in_bill: bool,
    /// In the placement list for the assembly machine.
    pub in_placement: bool,
}

impl Default for Presence {
    fn default() -> Self {
        Self { on_board: true, in_bill: true, in_placement: true }
    }
}

impl Presence {
    /// Where both let it be.
    pub fn and(self, other: Self) -> Self {
        Self {
            on_board: self.on_board && other.on_board,
            in_bill: self.in_bill && other.in_bill,
            in_placement: self.in_placement && other.in_placement,
        }
    }
}

/// What a symbol writes at its pins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PinLabels {
    pub numbers: bool,
    pub names: bool,
    /// How far inside the body the names stand. At 0 they stand above the pins.
    pub name_offset: Length,
}

impl Default for PinLabels {
    fn default() -> Self {
        Self { numbers: true, names: true, name_offset: Length::from_um(508) }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SymbolUnit {
    /// Empty for the usual A, B, C.
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub pins: Vec<Pin>,
    #[serde(default)]
    pub drawings: Vec<SymbolDrawing>,
    #[serde(default)]
    pub texts: Vec<SymbolText>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Pin {
    /// What the pad of the footprint is called, such as `3` or `A12`.
    pub number: String,
    #[serde(default)]
    pub name: String,
    pub kind: PinKind,
    #[serde(default)]
    pub shape: PinShape,
    /// The end where wires connect.
    pub at: Point,
    /// From that end into the symbol.
    pub turn: Turn,
    pub length: Length,
    #[serde(default)]
    pub hidden: bool,
}

impl Pin {
    /// A pin that must stay unconnected does not connect with what is drawn to it, as in KiCad.
    pub fn connects(&self) -> bool {
        self.kind != PinKind::NotConnected
    }

    /// The net that a hidden supply pin belongs to because of its name (A121).
    pub fn supply_net(&self) -> Option<&str> {
        let can_name = !self.name.trim().is_empty() && !self.name.contains(char::is_control);
        (self.hidden && self.kind == PinKind::PowerInput && can_name).then_some(&self.name)
    }
}

/// KiCad's electrical types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PinKind {
    Input,
    Output,
    Bidirectional,
    TriState,
    Passive,
    /// May be connected to anything or nothing.
    Free,
    Unspecified,
    PowerInput,
    PowerOutput,
    OpenCollector,
    OpenEmitter,
    /// Must stay unconnected.
    NotConnected,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PinShape {
    #[default]
    Line,
    Inverted,
    Clock,
    InvertedClock,
    InputLow,
    ClockLow,
    OutputLow,
    EdgeClockHigh,
    NonLogic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SymbolDrawing {
    pub shape: Shape,
    /// Width of the pen.
    pub width: Length,
    #[serde(default)]
    pub fill: SymbolFill,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SymbolFill {
    #[default]
    None,
    /// In the colour of its line.
    Solid,
    /// In the colour of symbol bodies, behind everything else.
    Body,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SymbolText {
    pub text: String,
    pub place: TextPlace,
}
