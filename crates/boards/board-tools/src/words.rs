//! Puts what a tool did into words.

use allsmith_electronics_state::BoardItem;

use crate::Remark;

/// Nobody looks through more than that one by one.
const MOST_NAMED: usize = 50;

/// Such as `1 track` or `12 tracks`.
pub fn counted(count: usize, one: &str) -> String {
    if count == 1 { format!("1 {one}") } else { format!("{count} {one}s") }
}

/// The word that goes with this many.
pub fn fitting(count: usize, one: &'static str, many: &'static str) -> &'static str {
    if count == 1 { one } else { many }
}

impl Remark {
    pub(crate) fn on(items: &[BoardItem], what: impl Into<String>, reason: impl Into<String>) -> Self {
        let items = items.iter().take(MOST_NAMED).map(ToString::to_string).collect();
        Self { items, what: what.into(), reason: reason.into() }
    }
}
