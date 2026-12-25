use std::sync::Arc;

use allsmith_doc_checks::{Check, DocError, Within};

use crate::{AcceptedProblem, check, limits::MAX_ACCEPTED};

/// Takes the place of what was accepted about the same problem.
pub fn accept(list: &mut Vec<Arc<AcceptedProblem>>, problem: &AcceptedProblem) -> Check {
    check::accepted_problem(problem).within("problem")?;
    let problem = Arc::new(problem.clone());
    match list.iter_mut().find(|known| known.is_about(&problem.rule, &problem.items)) {
        Some(known) => *known = problem,
        None => list.push(problem),
    }
    check::at_most("accepted problems", list.len(), MAX_ACCEPTED)
}

pub fn take_back(list: &mut Vec<Arc<AcceptedProblem>>, rule: &str, items: &[String]) -> Check {
    let place = list.iter().position(|known| known.is_about(rule, items));
    let place = place.ok_or_else(|| DocError::NotFound { what: "accepted problem", id: rule.to_owned() })?;
    list.remove(place);
    Ok(())
}
