//! Obeys rules one after the other. That finds the sides that fit together when the drawing is
//! on others, and which rules contradict each other when none fit.

use crate::{
    drawn::Shape,
    numeric::{Problem, SHAKES},
    rules::SourcedRule,
};

/// A contradiction of fewer rules than this is searched for rules that it does not need. In
/// large groups every round of that takes long, so they get fewer.
const MAX_ROUNDS: usize = 12;
const MAX_ROUNDS_TIMES_RULES: usize = 1000;

/// Fails with rules that contradict each other. If they are few, none of them can be left out.
pub(crate) fn step_by_step(
    problem: &Problem<'_>,
    drawn: &Shape,
    rules: &[SourcedRule],
) -> Result<Shape, Vec<SourcedRule>> {
    let (mut first, mut others): (Vec<_>, Vec<_>) = rules.iter().copied().partition(|rule| rule.source.is_none());
    // The other rules decide where the geometry lies, and that decides the sides.
    others.sort_by_key(|rule| rule.rule.has_two_sides());
    let demanded = first.len();
    let many = (MAX_ROUNDS_TIMES_RULES / rules.len()).clamp(1, MAX_ROUNDS);
    let mut suspects = 0;
    loop {
        let mut steps = Steps { problem, obeyed: Vec::new(), shape: drawn.clone() };
        if steps.add(&first).is_some() {
            return Err(first);
        }
        let (suspected, rest) = others.split_at(suspects);
        let misfit = steps.add(suspected).or_else(|| steps.add(rest).map(|misfit| suspects + misfit));
        let Some(misfit) = misfit else { return Ok(steps.shape) };
        if suspects.max(first.len() - demanded) >= many {
            return Err([first.as_slice(), &others[..=misfit]].concat());
        }
        // A misfit contradicts some of the rules before it. Putting it first brings those out one
        // by one, until the first rules alone contradict each other.
        let contradicting = others.remove(misfit);
        first.push(contradicting);
        // Those that a compromise can obey seldom belong to them.
        let all = [steps.obeyed.as_slice(), &[contradicting]].concat();
        suspects = problem.approach(&all, &steps.shape, &steps.shape, &[]).map_or(0, |compromise| {
            let is_obeyed = |rule: &SourcedRule| problem.obeys(&[*rule], &compromise);
            others[..misfit].sort_by_cached_key(is_obeyed);
            others[..misfit].partition_point(|rule| !is_obeyed(rule))
        });
    }
}

/// A shape on its way through the rules.
struct Steps<'a> {
    problem: &'a Problem<'a>,
    obeyed: Vec<SourcedRule>,
    shape: Shape,
}

impl Steps<'_> {
    /// Adds all rules at once if possible and otherwise half by half. Returns the place of the
    /// first rule that cannot be obeyed together with those before it.
    fn add(&mut self, rules: &[SourcedRule]) -> Option<usize> {
        let all = [self.obeyed.as_slice(), rules].concat();
        if let Some(shape) = self.obey(&all, rules) {
            (self.obeyed, self.shape) = (all, shape);
            return None;
        }
        let (first, second) = rules.split_at(rules.len() / 2);
        if first.is_empty() {
            return Some(0);
        }
        self.add(first).or_else(|| self.add(second).map(|misfit| first.len() + misfit))
    }

    fn obey(&self, all: &[SourcedRule], added: &[SourcedRule]) -> Option<Shape> {
        if self.problem.obeys(all, &self.shape) {
            return Some(self.shape.clone());
        }
        let [rule] = added else { return self.problem.obey(all, &self.shape, &SHAKES[..1]) };
        let across = || self.problem.obey_across(&self.obeyed, *rule, &self.shape);
        self.problem.obey(all, &self.shape, &SHAKES).or_else(|| rule.rule.has_two_sides().then(across).flatten())
    }
}
