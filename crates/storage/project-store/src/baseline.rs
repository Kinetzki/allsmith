//! Remembers what the project files held when this program last read or wrote them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{ProjectFiles, digest, digest::Digest};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Baseline(BTreeMap<String, Digest>);

impl Baseline {
    pub fn of(files: &ProjectFiles) -> Self {
        files.iter().map(|(path, content)| (path.clone(), digest::of_bytes(content.as_bytes()))).collect()
    }

    /// `None` when there is no such file.
    pub fn digest(&self, path: &str) -> Option<Digest> {
        self.0.get(path).copied()
    }

    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// Files that were edited, added or removed between the two, sorted.
    pub fn differences(&self, other: &Self) -> Vec<String> {
        let mut paths: Vec<&str> =
            self.paths().chain(other.paths()).filter(|path| self.digest(path) != other.digest(path)).collect();
        paths.sort_unstable();
        paths.dedup();
        paths.into_iter().map(str::to_owned).collect()
    }
}

impl FromIterator<(String, Digest)> for Baseline {
    fn from_iter<I: IntoIterator<Item = (String, Digest)>>(entries: I) -> Self {
        Self(entries.into_iter().collect())
    }
}
