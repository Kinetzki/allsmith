//! Bounds on user input (assumptions A14 and A102 in the design).

pub const MAX_LENGTH_MM: f64 = 1_000_000.0;
pub const MAX_PATTERN_COUNT: u32 = 1000;
/// Nothing can stop the solver, so no sketch may keep it busy for long.
pub const MAX_SKETCH_ENTITIES: usize = 4000;
pub const MAX_SKETCH_CONSTRAINTS: usize = 2000;
pub const MAX_NAME_CHARS: usize = 200;
/// Title block fields, thread callouts and the like.
pub const MAX_TEXT_CHARS: usize = 1000;
pub const MAX_SHAPE_NAME_CHARS: usize = 4000;
