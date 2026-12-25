use std::collections::BTreeMap;

use allsmith_electronics_model::{NetName, Rules};

/// How much room copper asks for, in nanometres.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Clearance {
    /// Set at a pad itself. As in KiCad, it counts instead of all others, and only the board's minimum can raise it.
    pub own: Option<i64>,
    /// That of the net class. For an area its own one, if that is larger.
    pub usual: i64,
}

impl Clearance {
    pub fn between(self, other: Self, minimum: i64) -> i64 {
        let own = self.own.max(other.own);
        own.unwrap_or(self.usual.max(other.usual)).max(minimum)
    }
}

/// What the net classes of a board ask for.
#[derive(Debug, Clone)]
pub struct ClassClearances {
    default: i64,
    named: BTreeMap<NetName, i64>,
}

impl ClassClearances {
    pub fn new(rules: &Rules) -> Self {
        let mut named = BTreeMap::new();
        for class in &rules.classes {
            for net in &class.nets {
                named.entry(net.clone()).or_insert(class.class.clearance.nm());
            }
        }
        Self { default: rules.default.clearance.nm(), named }
    }

    pub fn of(&self, net: Option<&NetName>) -> Clearance {
        let usual = net.and_then(|net| self.named.get(net)).copied().unwrap_or(self.default);
        Clearance { own: None, usual }
    }
}
