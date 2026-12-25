use std::collections::HashSet;

use allsmith_electronics_state::CircuitRule;

use crate::{
    findings::{Finding, Findings},
    survey::Survey,
    words,
};

/// Nets with more than one name (A118). Each further name counts once, where it first meets another.
pub fn check(survey: &Survey, findings: &mut Findings) {
    let mut told = HashSet::new();
    for meeting in &survey.state.netlist.meetings {
        let [net, other] = &meeting.names;
        if !told.insert(other) {
            continue;
        }
        findings.warning(CircuitRule::MultipleNetNames, || {
            let page = survey.state.circuit.pages.iter().position(|page| page.id == meeting.page);
            let mut here = page.into_iter().flat_map(|page| survey.drawing.at((page, meeting.at)));
            let here = here.find(|end| survey.name_of(*end) == Some(other.as_str()));
            let first = |name: &str| survey.names.find(name).map(|name| name.end);
            let ends = [here.or_else(|| first(other.as_str())), first(net.as_str())];
            let (net, other) = (words::short(net.as_str()), words::short(other.as_str()));
            Finding {
                items: ends.into_iter().flatten().map(|end| survey.item(end)).collect(),
                place: (Some(meeting.page), meeting.at),
                text: format!("the net {net} is also called {other}"),
            }
        });
    }
}
