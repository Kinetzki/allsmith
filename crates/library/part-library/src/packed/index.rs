use serde::{Deserialize, Serialize};

use crate::PartKind;

/// Libraries and what is in them, each sorted by name.
#[derive(Debug, Serialize, Deserialize)]
pub struct Index {
    pub symbols: Vec<Library>,
    pub footprints: Vec<Library>,
    /// Those that the symbols name.
    pub model_files: Vec<ModelFile>,
    /// In the order in which they lie in the file.
    pub blocks: Vec<Block>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Library {
    pub name: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    pub description: String,
    pub keywords: String,
    pub pins: u32,
    /// The item of the same library that this one is derived from.
    pub parent: Option<u32>,
    pub place: Place,
}

/// A file of KiCad with simulation models.
#[derive(Debug, Serialize, Deserialize)]
pub struct ModelFile {
    pub name: String,
    pub place: Place,
}

/// Where a text lies: from `start` on in an unpacked block.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Place {
    pub block: u32,
    pub start: u32,
    pub length: u32,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Block {
    pub packed: u32,
    pub unpacked: u32,
}

impl Index {
    pub fn libraries(&self, kind: PartKind) -> &[Library] {
        match kind {
            PartKind::Symbol => &self.symbols,
            PartKind::Footprint => &self.footprints,
        }
    }

    pub fn library(&self, kind: PartKind, name: &str) -> Option<&Library> {
        let libraries = self.libraries(kind);
        libraries.binary_search_by(|library| library.name.as_str().cmp(name)).ok().map(|at| &libraries[at])
    }

    /// Windows finds a file in whatever case its name is written.
    pub fn model_file(&self, name: &str) -> Option<&ModelFile> {
        self.model_files.iter().find(|file| file.name.eq_ignore_ascii_case(name))
    }
}

impl Library {
    pub fn item(&self, name: &str) -> Option<&Item> {
        self.items.binary_search_by(|item| item.name.as_str().cmp(name)).ok().map(|at| &self.items[at])
    }

    /// The item, the one it is derived from, and so on. None when the index contradicts itself.
    pub fn ancestry<'a>(&'a self, item: &'a Item) -> Option<Vec<&'a Item>> {
        let mut ancestry = vec![item];
        let mut next = item.parent;
        while let Some(parent) = next {
            let parent = self.items.get(parent as usize).filter(|_| ancestry.len() < self.items.len())?;
            ancestry.push(parent);
            next = parent.parent;
        }
        Some(ancestry)
    }
}
