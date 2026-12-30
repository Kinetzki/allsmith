//! Bounds on circuits and boards (assumption A159 in the design).

pub use allsmith_doc_checks::{MAX_NAME_CHARS, MAX_TEXT_CHARS};

use std::ops::RangeInclusive;

use crate::Length;

pub const MAX_COMPONENTS: usize = 5_000;
pub const MAX_PAGES: usize = 200;
pub const MAX_TRACKS: usize = 100_000;
pub const MAX_VIAS: usize = 20_000;
pub const MAX_AREAS: usize = 2_000;
/// From the origin, along each axis.
pub const MAX_DISTANCE: Length = Length::from_um(1_000_000);
/// The same on pages, and their size. KiCad's A0 is 1,189 mm wide.
pub const MAX_PAGE: Length = Length::from_um(2_000_000);

/// Of wires on a page. They are to a schematic what tracks are to a board.
pub const MAX_WIRES: usize = MAX_TRACKS;
/// Of names, supply symbols and texts on a page, and of texts and drawings on a board, each.
pub const MAX_MARKS: usize = 20_000;
/// Of pins or pads. KiCad's largest symbol has 2,597.
pub const MAX_PINS: usize = 10_000;
pub const MAX_UNITS: usize = 200;
/// In one outline or drawn shape.
pub const MAX_CORNERS: usize = 100_000;
/// Of one outline with itself. Working out its inside takes time for each of them.
pub const MAX_CROSSINGS: usize = 1_000;
pub const MAX_FIELDS: usize = 200;
pub const MAX_CLASSES: usize = 1_000;
/// Nobody makes boards with thicker copper, and 35 typed for 35 µm is far above it (A539).
pub const MAX_COPPER_THICKNESS: Length = Length::from_um(1_000);
/// Of a distance or width that a rule or a copper area asks for. Working out areas takes longer the larger they are.
pub const MAX_RULE: Length = Length::from_um(100_000);
/// That a rule can ask for, as in KiCad.
pub const MAX_SPOKES: u8 = 99;
/// Of a net class, in ampere (A791).
pub const MAX_CURRENT: f64 = 100.0;
/// How much warmer copper may get, in kelvin. The tables for it know nothing else (A792).
pub const WARMING: RangeInclusive<u8> = 10..=100;
/// On a circuit or board.
pub const MAX_ACCEPTED: usize = 10_000;
pub const MAX_TEST_SETUPS: usize = 200;
/// Of characters in the text of a simulation model. Files with models can have 2 MB (A319).
pub const MAX_MODEL_TEXT: usize = 4_000_000;
/// That a simulation model takes instead of its own.
pub const MAX_MODEL_VALUES: usize = 1_000;
pub const MAX_PROBLEM_ITEMS: usize = 100;
/// That one can add up to on a footprint (A562). Footprints of KiCad with more keep them.
pub const MAX_SHAPES: usize = 10;
/// Of characters in what somebody says about where a 3D shape is from.
pub const MAX_ORIGIN_CHARS: usize = 500;
