//! Changes to the named numbers. Everything that uses them follows.

use std::collections::BTreeMap;

use crate::{
    DocError, NamedNumber, NumberEdit, Part, Project,
    formulas::{self, Results},
    limits::MAX_NUMBERS,
    validate::{
        Links, Scope, feature as check, numbers as names,
        values::{self, Within, ensure, invalid},
    },
};

/// Of many names an error lists the first ones.
const NAMED: usize = 5;

/// The project as it will be after `edits`. What the numbers give is worked out once, after the last of them, so the
/// order in which they are added does not matter.
pub(crate) fn with_edited_numbers(project: &Project, edits: &[NumberEdit]) -> Result<Project, DocError> {
    ensure(!edits.is_empty(), "edits", "must not be empty")?;
    let mut project = project.clone();
    for (index, edit) in edits.iter().enumerate() {
        apply_edit(&mut project, edit).within_item("edits", index)?;
    }
    work_out(&mut project.numbers)?;
    let results = Results::of(&project.numbers);
    for part in &mut project.parts {
        follow(part, &results).map_err(|error| of(error, "in", &part.name))?;
    }
    Ok(project)
}

fn apply_edit(project: &mut Project, edit: &NumberEdit) -> Result<(), DocError> {
    match edit {
        NumberEdit::Set { name, formula, note } => {
            values::text("note", note.as_deref().unwrap_or_default())?;
            let formula = formula.trim().to_owned();
            if let Some(number) = project.numbers.iter_mut().find(|number| number.name == *name) {
                number.formula = formula;
                if let Some(note) = note {
                    number.note = note.trim().to_owned();
                }
                return Ok(());
            }
            names::free_name("name", name, &project.numbers)?;
            if project.numbers.len() == MAX_NUMBERS {
                return Err(DocError::LimitReached { what: "numbers", limit: MAX_NUMBERS });
            }
            let note = note.as_deref().unwrap_or_default().trim().to_owned();
            project.numbers.push(NamedNumber { name: name.clone(), formula, note, value: 0.0 });
        }
        NumberEdit::Rename { name, to } => {
            let at = position(&project.numbers, name)?;
            names::free_name("to", to, project.numbers.iter().filter(|number| number.name != *name))?;
            project.numbers[at].name = to.clone();
            let numbers = project.numbers.iter_mut().map(|number| &mut number.formula);
            let steps = project.parts.iter_mut().flat_map(|part| &mut part.features);
            for formula in numbers.chain(steps.flat_map(formulas::formulas_mut)) {
                let renamed = allsmith_formula::renamed(formula, name, to);
                *formula = renamed.map_err(|error| invalid("to", error.to_string()))?;
            }
        }
        NumberEdit::Delete { name } => {
            let at = position(&project.numbers, name)?;
            let by = users(project, name);
            if !by.is_empty() {
                return Err(DocError::InUse { what: "number", by: first_of(by) });
            }
            project.numbers.remove(at);
        }
    }
    Ok(())
}

fn position(numbers: &[NamedNumber], name: &str) -> Result<usize, DocError> {
    numbers.iter().position(|number| number.name == name).ok_or_else(|| missing(name))
}

fn missing(name: &str) -> DocError {
    DocError::NotFound { what: "number", id: name.to_owned() }
}

/// Numbers and steps with a formula that names this number.
fn users(project: &Project, name: &str) -> Vec<String> {
    let uses = |formula: &str| allsmith_formula::names(formula).is_ok_and(|names| names.contains(name));
    let numbers = project.numbers.iter().filter(|number| uses(&number.formula)).map(|number| number.name.clone());
    let steps = project.parts.iter().flat_map(|part| part.features.iter().map(move |step| (part, step)));
    let steps = steps.filter(|(_, step)| formulas::formulas(step).any(|formula| uses(formula)));
    numbers.chain(steps.map(|(part, step)| format!("{} in {}", step.name, part.name))).collect()
}

fn first_of(mut names: Vec<String>) -> Vec<String> {
    let more = names.len().saturating_sub(NAMED);
    names.truncate(NAMED);
    names.extend((more > 0).then(|| format!("{more} more")));
    names
}

/// Works out every number after those that it uses.
pub(crate) fn work_out(numbers: &mut [NamedNumber]) -> Result<(), DocError> {
    let at: BTreeMap<&str, usize> = numbers.iter().zip(0..).map(|(number, at)| (number.name.as_str(), at)).collect();
    let in_number = |at: usize, reason: String| invalid(format!("numbers.{}", numbers[at].name), reason);
    let needs = numbers.iter().enumerate().map(|(index, number)| {
        let used = allsmith_formula::names(&number.formula).map_err(|error| in_number(index, error.to_string()))?;
        // Working out the formula finds a name that is not there, and says where it stands.
        Ok(used.into_iter().filter_map(|name| at.get(name).copied()).collect())
    });
    let needs = needs.collect::<Result<Vec<Vec<usize>>, DocError>>()?;
    let order = in_order(&needs).map_err(|circle| {
        let names: Vec<String> = circle.iter().map(|at| numbers[*at].name.clone()).collect();
        let reason = match &names[..] {
            [_] => "it needs itself".to_owned(),
            _ => format!("these need each other in a circle: {}", first_of(names.clone()).join(", ")),
        };
        in_number(circle[0], reason)
    })?;
    let (mut results, mut values) = (Results::default(), vec![0.0; numbers.len()]);
    for at in order {
        let value = results.give(&numbers[at].formula).map_err(|reason| in_number(at, reason))?;
        results.insert(&numbers[at].name, value);
        values[at] = value;
    }
    for (number, value) in numbers.iter_mut().zip(values) {
        formulas::replace(&mut number.value, value);
    }
    Ok(())
}

/// An order in which each comes after all that it needs, or the members of a circle.
fn in_order(needs: &[Vec<usize>]) -> Result<Vec<usize>, Vec<usize>> {
    let (mut order, mut is_done) = (Vec::with_capacity(needs.len()), vec![false; needs.len()]);
    for start in 0..needs.len() {
        if is_done[start] {
            continue;
        }
        let mut way = vec![(start, needs[start].iter())];
        while let Some((at, left)) = way.last_mut() {
            let at = *at;
            match left.next().copied() {
                Some(next) if is_done[next] => {}
                Some(next) => {
                    if let Some(first) = way.iter().position(|(passed, _)| *passed == next) {
                        return Err(way[first..].iter().map(|(passed, _)| *passed).collect());
                    }
                    way.push((next, needs[next].iter()));
                }
                None => {
                    is_done[at] = true;
                    order.push(at);
                    way.pop();
                }
            }
        }
    }
    Ok(order)
}

/// Gives the steps of a part what their formulas give. A step that gets another number has to make sense with it.
pub(crate) fn follow(part: &mut Part, results: &Results<'_>) -> Result<(), DocError> {
    let mut changed = Vec::new();
    for (at, step) in part.features.iter_mut().enumerate() {
        if formulas::follow(step, results).map_err(|error| of(error, "of", &step.name))? {
            changed.push(at);
        }
    }
    for at in changed {
        let step = &part.features[at];
        let scope = Scope { features: &part.features, at, links: Links::MayBeBroken };
        check::kind(scope, &step.kind).map_err(|error| of(error, "of", &step.name))?;
    }
    Ok(())
}

/// Says in which step or part the field is that an error names.
fn of(error: DocError, link: &str, owner: &str) -> DocError {
    match error {
        DocError::InvalidArgs { field, reason } => invalid(format!("{field} {link} {owner}"), reason),
        other => other,
    }
}
