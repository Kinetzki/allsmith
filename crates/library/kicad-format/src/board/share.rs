//! Makes one of footprints that are the same (A147).

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_electronics_model::{Footprint, LooseFootprint, LooseId, TextPlace, limits::MAX_NAME_CHARS};

use super::{
    Link,
    items::Placed,
    likeness::{is_same, is_same_place},
};

/// Of footprints with one name. Real boards have a few, and more would take a strange one too long to compare.
const MAX_COMPARED: usize = 100;

#[derive(Default)]
pub struct Shared {
    pub loose: Vec<Arc<LooseFootprint>>,
    pub links: BTreeMap<LooseId, Link>,
    /// Each once.
    pub footprints: Vec<Footprint>,
}

pub fn share(placed: Vec<Placed>) -> Shared {
    let mut shared = Shared::default();
    let mut copies = Copies::default();
    for Placed { mut loose, footprint, link } in placed {
        let (reference, value) = (footprint.reference_text.place, footprint.value_text.place);
        let copy = copies.take(footprint, &mut shared.footprints);
        let own = |place: TextPlace, usual: &TextPlace| Some(place).filter(|place| !is_same_place(place, usual));
        loose.footprint = copy.id;
        loose.reference_text = own(reference, &copy.reference_text.place);
        loose.value_text = own(value, &copy.value_text.place);
        shared.links.insert(loose.id, link);
        shared.loose.push(Arc::new(loose));
    }
    shared
}

#[derive(Default)]
struct Copies {
    /// By the name in the file: where those stand that began with it.
    known: BTreeMap<String, Vec<usize>>,
    taken: BTreeSet<String>,
}

impl Copies {
    /// Another content under the same name becomes a second copy with a number (A174).
    fn take<'f>(&mut self, mut footprint: Footprint, footprints: &'f mut Vec<Footprint>) -> &'f Footprint {
        let known = self.known.entry(footprint.name.clone()).or_default();
        let same = known.iter().copied().take(MAX_COMPARED).find(|index| is_same(&footprints[*index], &footprint));
        let index = same.unwrap_or_else(|| {
            let index = footprints.len();
            footprint.name = free_name(&footprint.name, known.len(), &mut self.taken);
            footprints.push(footprint);
            known.push(index);
            index
        });
        &footprints[index]
    }
}

/// `R_0603`, then `R_0603_2`, `R_0603_3` and so on. A long name loses its end to the number.
fn free_name(name: &str, copies: usize, taken: &mut BTreeSet<String>) -> String {
    let first = (copies == 0).then(|| name.to_owned());
    let numbered = ((copies + 1).max(2)..).map(|number| {
        let ending = format!("_{number}");
        name.chars().take(MAX_NAME_CHARS - ending.len()).chain(ending.chars()).collect()
    });
    let free = first.into_iter().chain(numbered).find(|name| !taken.contains(name)).unwrap_or_else(|| name.to_owned());
    taken.insert(free.clone());
    free
}
