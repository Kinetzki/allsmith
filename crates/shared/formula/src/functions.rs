//! What formulas know besides the numbers of the project.

pub(crate) enum Function {
    One(fn(f64) -> f64),
    /// Of any number of values, taken two at a time.
    Many(fn(f64, f64) -> f64),
}

pub(crate) fn function(name: &str) -> Option<Function> {
    Some(match name {
        "min" => Function::Many(f64::min),
        "max" => Function::Many(f64::max),
        "abs" => Function::One(f64::abs),
        "sqrt" => Function::One(f64::sqrt),
        "sin" => Function::One(|degrees| degrees.to_radians().sin()),
        "cos" => Function::One(|degrees| degrees.to_radians().cos()),
        "tan" => Function::One(|degrees| degrees.to_radians().tan()),
        "asin" => Function::One(|sine| sine.asin().to_degrees()),
        "acos" => Function::One(|cosine| cosine.acos().to_degrees()),
        "atan" => Function::One(|tangent| tangent.atan().to_degrees()),
        "round" => Function::One(f64::round),
        "floor" => Function::One(f64::floor),
        "ceil" => Function::One(f64::ceil),
        _ => return None,
    })
}

/// In millimetres or degrees.
pub(crate) fn unit(name: &str) -> Option<f64> {
    Some(match name {
        "mm" | "deg" => 1.0,
        "cm" => 10.0,
        "m" => 1000.0,
        "in" => 25.4,
        "mil" => 0.0254,
        _ => return None,
    })
}

pub(crate) fn constant(name: &str) -> Option<f64> {
    (name == "pi").then_some(std::f64::consts::PI)
}
