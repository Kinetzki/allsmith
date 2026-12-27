//! What a statement takes from elsewhere.

use std::collections::{BTreeMap, BTreeSet};

use crate::names;

/// A part and where something stands in one of its tables.
pub type Place = (usize, usize);

/// Values by name: how they are spelled and what defines them. Those that nothing defines have to be given.
#[derive(Debug, Clone, Default)]
pub struct Values(BTreeMap<String, (String, Option<Place>)>);

impl FromIterator<(String, Option<Place>)> for Values {
    fn from_iter<I: IntoIterator<Item = (String, Option<Place>)>>(values: I) -> Self {
        let mut all = Self::default();
        for (name, place) in values {
            all.insert(name, place);
        }
        all
    }
}

impl Values {
    /// Returns whether it is new.
    pub fn insert(&mut self, name: String, place: Option<Place>) -> bool {
        let key = names::key(&name);
        let is_new = !self.0.contains_key(&key);
        let known = self.0.entry(key).or_insert_with(|| (name.clone(), place));
        // Of two spellings always the same one, whatever comes first.
        known.0 = known.0.clone().min(name);
        is_new
    }

    pub fn has(&self, name: &str) -> bool {
        self.0.contains_key(&names::key(name))
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, Option<Place>)> {
        self.0.values().map(|(name, place)| (name.as_str(), *place))
    }
}

#[derive(Debug, Clone, Default)]
pub struct Uses {
    pub values: Values,
    pub functions: BTreeSet<Place>,
    pub models: BTreeSet<Place>,
    pub parts: BTreeSet<usize>,
    /// Elements whose current is used.
    pub currents: BTreeSet<String>,
    pub nets: Names,
    /// Whether it has nets or the time in a formula.
    pub needs_nets: bool,
}

impl Uses {
    pub fn extend(&mut self, other: Self) -> Result<(), String> {
        for (name, place) in other.values.iter() {
            self.values.insert(name.to_owned(), place);
        }
        self.functions.extend(other.functions);
        self.models.extend(other.models);
        self.parts.extend(other.parts);
        self.currents.extend(other.currents);
        self.needs_nets |= other.needs_nets;
        self.nets.extend(other.nets)
    }
}

/// Names as they are written, with whether they had to be changed for that. Two must not become one.
#[derive(Debug, Clone, Default)]
pub struct Names(BTreeMap<String, bool>);

impl Names {
    /// Of a net or an element.
    pub fn on_line(&mut self, word: &str) -> Result<String, String> {
        self.keep(word, names::unmistakable(names::checked(word)?))
    }

    /// Of a value or a function.
    pub fn in_formula(&mut self, word: &str) -> Result<String, String> {
        self.keep(word, names::own(names::identifier(word)?))
    }

    pub fn extend(&mut self, others: Self) -> Result<(), String> {
        others.0.into_iter().try_for_each(|(key, is_changed)| self.insert(key, is_changed))
    }

    pub fn has(&self, name: &str) -> bool {
        self.0.contains_key(&names::key(name))
    }

    /// In small letters.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    fn keep(&mut self, word: &str, name: String) -> Result<String, String> {
        self.insert(names::key(&name), name != word)?;
        Ok(name)
    }

    fn insert(&mut self, key: String, is_changed: bool) -> Result<(), String> {
        if *self.0.entry(key.clone()).or_insert(is_changed) == is_changed {
            return Ok(());
        }
        Err(format!("it has {key} and the same name without `_`, which the simulator takes for its own"))
    }
}
