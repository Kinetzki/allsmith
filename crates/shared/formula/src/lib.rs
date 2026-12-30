//! Formulas that stand for numbers, such as `wall + 0.3` (A701 to A704).
//!
//! Lengths are millimetres and angles degrees. Nothing here minds when somebody adds the two.

mod error;
mod functions;
mod names;
mod parser;
mod tokens;

pub use error::{FormulaError, NameError, Problem};
pub use names::{check_name, names, renamed};
pub use parser::value;

pub const MAX_CHARS: usize = 500;
pub const MAX_NAME_CHARS: usize = 64;
/// Parentheses, functions, signs and powers inside one another. Without a limit a text could use up the stack.
const MAX_DEPTH: usize = 50;
