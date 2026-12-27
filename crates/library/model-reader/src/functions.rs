//! The functions that formulas may use.

use std::ops::RangeInclusive;

pub struct Known {
    pub arguments: RangeInclusive<usize>,
    /// Whether the simulator has it only in formulas that may use nets.
    pub needs_nets: bool,
}

/// `name` is in small letters.
pub fn known(name: &str) -> Option<Known> {
    let (arguments, needs_nets) = match name {
        "abs" | "acos" | "acosh" | "arctan" | "asin" | "asinh" | "atan" | "atanh" | "ceil" | "cos" | "cosh" | "exp"
        | "floor" | "int" | "ln" | "log" | "log10" | "nint" | "sgn" | "sin" | "sinh" | "sqrt" | "tan" | "tanh" => {
            (1..=1, false)
        }
        "max" | "min" | "pow" | "pwr" | "pwrs" => (2..=2, false),
        "dnlim" | "if" | "limit" | "uplim" => (3..=3, false),
        "ddt" | "stp" | "u" | "uramp" => (1..=1, true),
        "pwl" | "table" => (3..=usize::MAX, true),
        _ => return None,
    };
    Some(Known { arguments, needs_nets })
}
