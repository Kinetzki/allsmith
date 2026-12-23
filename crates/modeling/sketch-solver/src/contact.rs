//! Tangency at a point that is known to lie on both curves.
//!
//! When a line ends on the circle it touches, "distance to the centre equals the radius" has
//! zero slope at the solution, so the solver converges slowly and sees freedom that is not
//! there. Comparing directions at the shared point avoids both.

use allsmith_doc_model::EntityId;

use crate::{
    clusters::Groups,
    rules::{Line, Round, Rule, SourcedRule},
};

pub(crate) fn use_contact_points(rules: Vec<SourcedRule>) -> Vec<SourcedRule> {
    let known = Known::from(&rules);
    let improve = |rule| match rule {
        Rule::LineTangent(line, round) => known
            .shared(&known.on_line(line), &known.on_round(round))
            .map_or(rule, |[_, contact]| Rule::LineTangentAt(line, round, contact)),
        Rule::RoundTangent(a, b) => known
            .shared(&known.on_round(a), &known.on_round(b))
            .map_or(rule, |[on_a, on_b]| Rule::RoundTangentAt(a, on_a, b, on_b)),
        _ => rule,
    };
    rules.iter().map(|rule| SourcedRule { source: rule.source, rule: improve(rule.rule) }).collect()
}

struct Known<'a> {
    rules: &'a [SourcedRule],
    same_place: Groups,
}

impl<'a> Known<'a> {
    fn from(rules: &'a [SourcedRule]) -> Self {
        let mut same_place = Groups::of(std::iter::empty());
        for rule in rules {
            if let Rule::Coincident(a, b) = rule.rule {
                same_place.join(a, b);
            }
        }
        Self { rules, same_place }
    }

    fn on_line(&self, line: Line) -> Vec<EntityId> {
        let on_it = self.rules.iter().filter_map(|rule| match rule.rule {
            Rule::OnLine(point, other) | Rule::Midpoint(point, other) if other == line => Some(point),
            _ => None,
        });
        line.into_iter().chain(on_it).collect()
    }

    fn on_round(&self, round: Round) -> Vec<EntityId> {
        let on_it = self.rules.iter().filter_map(|rule| match rule.rule {
            Rule::OnRound(point, other) if other == round => Some(point),
            _ => None,
        });
        on_it.collect()
    }

    /// The first pair, one from each list, that coincides.
    fn shared(&self, a: &[EntityId], b: &[EntityId]) -> Option<[EntityId; 2]> {
        let place = |id: EntityId| self.same_place.root(id);
        a.iter().find_map(|a| b.iter().find(|b| place(*a) == place(**b)).map(|b| [*a, *b]))
    }
}
