//! What a part defines, by name.

use std::collections::{BTreeMap, BTreeSet};

use crate::names;

#[derive(Debug)]
pub struct Table<T> {
    items: Vec<(String, T)>,
    places: BTreeMap<String, usize>,
    twice: BTreeSet<String>,
}

impl<T> Default for Table<T> {
    fn default() -> Self {
        Self { items: Vec::new(), places: BTreeMap::new(), twice: BTreeSet::new() }
    }
}

impl<T> Table<T> {
    pub fn insert(&mut self, name: String, item: T) {
        let key = names::key(&name);
        if self.places.insert(key.clone(), self.items.len()).is_some() {
            self.twice.insert(key);
        }
        self.items.push((name, item));
    }

    /// Fails for a name that is there twice, since nobody knows which one is meant.
    pub fn find(&self, name: &str) -> Result<Option<usize>, String> {
        let key = names::key(name);
        if self.twice.contains(&key) {
            return Err(format!("{name} is defined twice"));
        }
        Ok(self.places.get(&key).copied())
    }

    pub fn has(&self, name: &str) -> bool {
        self.places.contains_key(&names::key(name))
    }

    pub fn get(&self, index: usize) -> (&str, &T) {
        let (name, item) = &self.items[index];
        (name, item)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &T)> {
        self.items.iter().map(|(name, item)| (name.as_str(), item))
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }
}
