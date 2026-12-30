//! What the checks of circuits and boards have found.

use std::collections::BTreeMap;

use allsmith_electronics_state::{BoardRule, CircuitRule};
use allsmith_session::{CheckedItem, Problem, Problems, ProjectView};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    checks, errors, pages,
    tool::{Outcome, Tool},
};

const GET_PROBLEMS: &str = "\
Lists what is wrong with a schematic or a board, errors first. The reply counts `errors`, `warnings` and the problems \
of each of the `rules`. Every one of the `problems` has its `rule`, a `text` that says what is wrong, the `items` that \
it is about, and its place `at`. On a board it also has the `layer`, and the `sizes` that were measured and needed.

On a board `not_judged` names what nobody has checked, such as currents when no net class has one. So an empty list of \
problems does not mean that a board is safe.

Errors keep the factory files back, warnings do not. Open connections and components without a place are errors, too. \
Only the user can accept a problem, in the app. Such a problem has the user's `note` and counts as `accepted`.

`rule` shows only the problems of one rule. A long list goes on with `start` set to the `next_start` of the reply.

Example: get_problems {item: {type: \"board\", id: \"<uuid>\"}, rule: \"clearance\"}";

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct GetProblems {
    item: CheckedItem,
    /// Such as `clearance`.
    rule: Option<String>,
    #[serde(default)]
    start: usize,
}

pub fn tools() -> Vec<Tool> {
    vec![Tool::reading("get_problems", GET_PROBLEMS, get_problems)]
}

fn get_problems(view: &ProjectView<'_>, arguments: GetProblems) -> Outcome {
    let GetProblems { item, rule, start } = arguments;
    if let Some(rule) = &rule {
        check_rule(item, rule)?;
    }
    let Problems { problems, not_judged, .. } = view.settled_problems(item)?;
    let wanted = problems.iter().filter(|problem| rule.as_ref().is_none_or(|rule| *rule == problem.rule));
    let shown = wanted.map(checks::shown).collect::<Outcome<Vec<_>>>()?;
    let mut reply = checks::counts(&problems);
    reply["revision"] = json!(view.revision());
    reply["rules"] = json!(rules(&problems));
    if !not_judged.is_empty() {
        reply["not_judged"] = json!(not_judged);
    }
    pages::add(&mut reply, "problems", shown, start);
    Ok(reply)
}

/// An empty answer to a misspelt rule would look as if all were well.
fn check_rule(item: CheckedItem, rule: &str) -> Outcome<()> {
    let known: Vec<&str> = match item {
        CheckedItem::Circuit(_) => CircuitRule::ALL.iter().map(|rule| rule.key()).collect(),
        CheckedItem::Board(_) => BoardRule::ALL.iter().map(|rule| rule.key()).collect(),
    };
    if known.contains(&rule) {
        return Ok(());
    }
    Err(errors::invalid(format!("rule: there is no `{rule}`, only {}", known.join(", "))))
}

/// Without those that were accepted.
fn rules(problems: &[Problem]) -> Vec<Value> {
    let mut counts: BTreeMap<&str, (&str, usize)> = BTreeMap::new();
    for problem in problems.iter().filter(|problem| problem.note.is_none()) {
        counts.entry(&problem.rule).or_insert((&problem.title, 0)).1 += 1;
    }
    counts.into_iter().map(|(rule, (title, count))| json!({ "rule": rule, "title": title, "count": count })).collect()
}
