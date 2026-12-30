//! Bounds on user input (assumptions A14 and A102 in the design).

pub use allsmith_doc_checks::{MAX_NAME_CHARS, MAX_TEXT_CHARS};

pub const MAX_LENGTH_MM: f64 = 1_000_000.0;
/// In kilograms per cubic metre. Osmium, the densest thing there is, has 22,590.
pub const MAX_DENSITY: f64 = 25_000.0;
pub const MAX_NUMBERS: usize = 1000;
/// Of a note on a drawing (A763).
pub const MAX_NOTE_CHARS: usize = 500;
pub const MAX_NOTE_LINES: usize = 10;
/// In micrometres. Drawings show three decimals.
pub const MIN_ROUGHNESS: f64 = 0.001;
/// Sawn and cast surfaces come to 50.
pub const MAX_ROUGHNESS: f64 = 1000.0;
pub const MAX_PATTERN_COUNT: u32 = 1000;
pub const MAX_REPEATED_STEPS: usize = 20;
pub const MAX_BODY_COPIES: u32 = 100;
pub const MAX_LETTERS: usize = 100;
/// Of a capital letter, in millimetres.
pub const MIN_LETTER_HEIGHT: f64 = 1.0;
pub const MAX_LETTER_HEIGHT: f64 = 1000.0;
pub const MIN_PITCH: f64 = 0.2;
pub const MAX_PITCH: f64 = 10.0;
pub const MIN_SCALE: f64 = 0.001;
pub const MAX_SCALE: f64 = 1000.0;
/// Nothing can stop the solver, so no sketch may keep it busy for long.
pub const MAX_SKETCH_ENTITIES: usize = 4000;
pub const MAX_SKETCH_CONSTRAINTS: usize = 2000;
pub const MAX_SHAPE_NAME_CHARS: usize = 4000;
