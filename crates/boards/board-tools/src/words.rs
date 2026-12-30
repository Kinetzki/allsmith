//! Puts what a tool did into words.

use allsmith_electronics_state::BoardItem;

use crate::Remark;

/// Nobody looks through more than that one by one.
const MOST_NAMED: usize = 50;
/// In one sentence.
const MOST_LISTED: usize = 10;

/// Such as `1 track` or `12 tracks`.
pub fn counted(count: usize, one: &str) -> String {
    if count == 1 { format!("1 {one}") } else { format!("{count} {one}s") }
}

/// The word that goes with this many.
pub fn fitting(count: usize, one: &'static str, many: &'static str) -> &'static str {
    if count == 1 { one } else { many }
}

/// Such as `U2, U3 and U4`. Of many only the first ones are named.
pub fn listed(names: &[String]) -> String {
    let (named, others) = names.split_at(names.len().min(MOST_LISTED));
    let more = (!others.is_empty()).then(|| format!("{} more", others.len()));
    let all: Vec<_> = named.iter().cloned().chain(more).collect();
    match &all[..] {
        [first @ .., last] if !first.is_empty() => format!("{} and {last}", first.join(", ")),
        all => all.concat(),
    }
}

impl Remark {
    pub(crate) fn on(items: &[BoardItem], what: impl Into<String>, reason: impl Into<String>) -> Self {
        let items = items.iter().take(MOST_NAMED).map(ToString::to_string).collect();
        Self { items, what: what.into(), reason: reason.into() }
    }
}
