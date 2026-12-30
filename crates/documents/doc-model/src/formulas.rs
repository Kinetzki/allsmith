//! Numbers of steps and sketches that follow formulas (D140).

use std::{collections::BTreeMap, mem};

use crate::{
    BodyMotion, DocError, ExtrudeEnd, Feature, FeatureKind, HoleDepth, HoleStyle, NamedNumber, PlaneRef,
    SketchConstraint,
    validate::values::{Within, invalid},
};

/// Formulas by the place of their number inside `kind`, such as `distance` or `depth.depth`.
pub type Formulas = BTreeMap<String, String>;

/// Computers differ in the last digit of a sine. Without this, opening a project on another one would change it.
const SAME: f64 = 1e-12;
/// A count can come from a division, which is not always exact.
const WHOLE: f64 = 1e-6;

/// What the named numbers give.
#[derive(Default)]
pub(crate) struct Results<'a>(BTreeMap<&'a str, f64>);

impl<'a> Results<'a> {
    pub fn of(numbers: &'a [NamedNumber]) -> Self {
        Self(numbers.iter().map(|number| (number.name.as_str(), number.value)).collect())
    }

    pub fn insert(&mut self, name: &'a str, value: f64) {
        self.0.insert(name, value);
    }

    pub fn give(&self, formula: &str) -> Result<f64, String> {
        allsmith_formula::value(formula, &|name| self.0.get(name).copied()).map_err(|error| error.to_string())
    }
}

/// Puts a result in the place of a measure. Tells whether it is another one now.
pub(crate) fn replace(number: &mut f64, result: f64) -> bool {
    let is_same = (result - *number).abs() <= SAME * result.abs();
    if !is_same {
        *number = result;
    }
    !is_same
}

/// A number in a step that a formula can stand for.
enum Slot<'a> {
    Measure(&'a mut f64),
    Count(&'a mut u32),
}

impl Slot<'_> {
    fn number(&self) -> f64 {
        match self {
            Self::Measure(measure) => **measure,
            Self::Count(count) => f64::from(**count),
        }
    }

    /// Tells whether the number is another one now.
    fn take(&mut self, result: f64) -> Result<bool, String> {
        match self {
            Self::Measure(measure) => Ok(replace(measure, result)),
            Self::Count(count) => {
                let whole = result.round();
                if (result - whole).abs() > WHOLE || !(0.0..=f64::from(u32::MAX)).contains(&whole) {
                    return Err(format!("has to be a whole number, and the formula gives {result}"));
                }
                let whole = whole as u32;
                Ok(mem::replace(*count, whole) != whole)
            }
        }
    }
}

/// Every number of a step that a formula can stand for, with its place.
fn slots(kind: &mut FeatureKind) -> Vec<(String, Slot<'_>)> {
    use Slot::{Count, Measure};
    let slots = match kind {
        FeatureKind::Sketch { sketch } => return plane("sketch.plane", &mut sketch.plane),
        FeatureKind::Mirror { plane: across, .. } | FeatureKind::SplitBody { plane: across, .. } => {
            return plane("plane", across);
        }
        FeatureKind::MoveBodies { motion: BodyMotion::Mirror { plane: across }, copies, .. } => {
            let copies = ("copies".to_owned(), Count(copies));
            return plane("motion.plane", across).into_iter().chain([copies]).collect();
        }
        FeatureKind::MoveBodies { motion, copies, .. } => {
            let mut slots = match motion {
                BodyMotion::Move { x, y, z } => {
                    vec![("motion.x", Measure(x)), ("motion.y", Measure(y)), ("motion.z", Measure(z))]
                }
                BodyMotion::Turn { angle, .. } => vec![("motion.angle", Measure(angle))],
                BodyMotion::Scale { factor } => vec![("motion.factor", Measure(factor))],
                BodyMotion::Mirror { .. } => Vec::new(),
            };
            slots.push(("copies", Count(copies)));
            slots
        }
        FeatureKind::Extrude { distance, until, other_side, .. } => {
            let end = match until {
                None => Some(("distance", Measure(distance))),
                Some(ExtrudeEnd::ThroughAll) => None,
                Some(ExtrudeEnd::Face { offset, .. }) => Some(("until.offset", Measure(offset))),
            };
            end.into_iter().chain(other_side.as_mut().map(|distance| ("other_side", Measure(distance)))).collect()
        }
        FeatureKind::Chamfer { distance, second, .. } => {
            let second = second.as_mut().map(|second| ("second.distance", Measure(&mut second.distance)));
            [("distance", Measure(distance))].into_iter().chain(second).collect()
        }
        FeatureKind::Revolve { angle, .. } => vec![("angle", Measure(angle))],
        FeatureKind::Fillet { radius, .. } => vec![("radius", Measure(radius))],
        FeatureKind::Shell { thickness, .. } => vec![("thickness", Measure(thickness))],
        FeatureKind::Hole { diameter, depth, style, .. } => {
            let mut slots = vec![("diameter", Measure(diameter))];
            if let HoleDepth::Blind { depth } = depth {
                slots.push(("depth.depth", Measure(depth)));
            }
            match style {
                HoleStyle::Simple => {}
                HoleStyle::Counterbore { diameter, depth } => {
                    slots.extend([("style.diameter", Measure(diameter)), ("style.depth", Measure(depth))]);
                }
                HoleStyle::Countersink { diameter, angle } => {
                    slots.extend([("style.diameter", Measure(diameter)), ("style.angle", Measure(angle))]);
                }
            }
            slots
        }
        FeatureKind::Text { plane: on, height, depth, x, y, angle, .. } => {
            let own = [("height", height), ("depth", depth), ("x", x), ("y", y), ("angle", angle)];
            let own = own.map(|(place, number)| (place.to_owned(), Measure(number)));
            return plane("plane", on).into_iter().chain(own).collect();
        }
        FeatureKind::Thread { pitch, length, play, .. } => {
            let length = length.as_mut().map(|length| ("length", Measure(length)));
            [("pitch", Measure(pitch)), ("play", Measure(play))].into_iter().chain(length).collect()
        }
        FeatureKind::LinearPattern { spacing, count, second, .. } => {
            let second = second.as_mut().map(|second| {
                [("second.spacing", Measure(&mut second.spacing)), ("second.count", Count(&mut second.count))]
            });
            let first = [("spacing", Measure(spacing)), ("count", Count(count))];
            first.into_iter().chain(second.into_iter().flatten()).collect()
        }
        FeatureKind::CircularPattern { angle, count, .. } => vec![("angle", Measure(angle)), ("count", Count(count))],
        FeatureKind::Sweep { .. }
        | FeatureKind::Loft { .. }
        | FeatureKind::Boolean { .. }
        | FeatureKind::Imported { .. } => Vec::new(),
    };
    slots.into_iter().map(|(place, slot)| (place.to_owned(), slot)).collect()
}

fn plane<'p>(place: &str, plane: &'p mut PlaneRef) -> Vec<(String, Slot<'p>)> {
    let (offset, angle) = match plane {
        PlaneRef::Xy { offset }
        | PlaneRef::Xz { offset }
        | PlaneRef::Yz { offset }
        | PlaneRef::Face { offset, .. }
        | PlaneRef::Middle { offset, .. } => (offset, None),
        PlaneRef::Turned { offset, angle, .. } => (offset, Some(angle)),
    };
    let angle = angle.map(|angle| (format!("{place}.angle"), Slot::Measure(angle)));
    angle.into_iter().chain([(format!("{place}.offset"), Slot::Measure(offset))]).collect()
}

/// Gives the numbers of a step what their formulas give. Tells whether one of them is another now. An error names the
/// place inside `kind`.
pub(crate) fn follow(step: &mut Feature, results: &Results<'_>) -> Result<bool, DocError> {
    let mut slots = slots(&mut step.kind);
    let mut has_changed = false;
    for (place, formula) in &step.formulas {
        let Some((_, slot)) = slots.iter_mut().find(|(known, _)| known == place) else {
            let places: Vec<&str> = slots.iter().map(|(known, _)| known.as_str()).collect();
            let reason = if places.is_empty() {
                "this step has no number that can follow a formula".to_owned()
            } else {
                format!("this step has no such number to follow a formula, only {}", places.join(", "))
            };
            return Err(invalid(place, reason));
        };
        let taken = results.give(formula).and_then(|result| slot.take(result));
        has_changed |= taken.map_err(|reason| invalid(place, reason))?;
    }
    if let FeatureKind::Sketch { sketch } = &mut step.kind {
        for (index, constraint) in sketch.constraints.iter_mut().enumerate() {
            has_changed |= follow_rule(constraint, results).within_item("sketch.constraints", index)?;
        }
    }
    Ok(has_changed)
}

/// The same for the rule of one constraint.
pub(crate) fn follow_rule(constraint: &mut SketchConstraint, results: &Results<'_>) -> Result<bool, DocError> {
    let Some(formula) = &constraint.formula else { return Ok(false) };
    let Some(number) = constraint.rule.number_mut() else {
        return Err(invalid("formula", "only a distance, radius, diameter or angle can follow one"));
    };
    let result = results.give(formula).map_err(|reason| invalid("formula", reason))?;
    Ok(replace(number, result))
}

/// A step with another `kind`. Without `formulas`, each one stays whose number is the same as before (A706).
pub(crate) fn edited(
    step: &Feature,
    kind: &FeatureKind,
    formulas: Option<&Formulas>,
    results: &Results<'_>,
) -> Result<Feature, DocError> {
    let formulas = match formulas {
        Some(given) => given.clone(),
        None if step.formulas.is_empty() => Formulas::new(),
        None => {
            let (before, after) = (numbers(&step.kind), numbers(kind));
            let mut left = step.formulas.clone();
            left.retain(|place, _| after.get(place).is_some_and(|number| before.get(place) == Some(number)));
            left
        }
    };
    let mut edited = Feature { id: step.id, name: step.name.clone(), kind: kind.clone(), formulas, off: step.off };
    follow(&mut edited, results)?;
    Ok(edited)
}

fn numbers(kind: &FeatureKind) -> BTreeMap<String, f64> {
    slots(&mut kind.clone()).into_iter().map(|(place, slot)| (place, slot.number())).collect()
}

/// Every formula of a step, those of the rules in its sketch too.
pub(crate) fn formulas(step: &Feature) -> impl Iterator<Item = &String> {
    let constraints = match &step.kind {
        FeatureKind::Sketch { sketch } => &sketch.constraints[..],
        _ => &[],
    };
    step.formulas.values().chain(constraints.iter().filter_map(|constraint| constraint.formula.as_ref()))
}

pub(crate) fn formulas_mut(step: &mut Feature) -> impl Iterator<Item = &mut String> {
    let constraints = match &mut step.kind {
        FeatureKind::Sketch { sketch } => &mut sketch.constraints[..],
        _ => &mut [],
    };
    step.formulas.values_mut().chain(constraints.iter_mut().filter_map(|constraint| constraint.formula.as_mut()))
}

/// Ends the formulas of a step that use a number which is not there. What they stood for stays.
pub(crate) fn end_unknown(step: &mut Feature, results: &Results<'_>) {
    let is_known = |formula: &str| {
        allsmith_formula::names(formula).is_ok_and(|names| names.iter().all(|name| results.0.contains_key(name)))
    };
    step.formulas.retain(|_, formula| is_known(formula));
    if let FeatureKind::Sketch { sketch } = &mut step.kind {
        for constraint in &mut sketch.constraints {
            constraint.formula.take_if(|formula| !is_known(formula));
        }
    }
}
