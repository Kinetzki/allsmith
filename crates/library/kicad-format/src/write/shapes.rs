//! 3D shapes from files, which KiCad has to find outside its own folder (A583, A584).

use std::collections::BTreeMap;

use allsmith_electronics_model::{ComponentModel, Footprint};

use super::file_names::{Taken, part_file_name};
use crate::shape_fields::split_step;

const ENDING: &str = "step";

/// Where the files of 3D shapes lie that are not KiCad's own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShapeFolder {
    /// As footprints name it, with `/`.
    pub path: String,
    /// What the files are called there, by the names of the project's copies.
    pub files: BTreeMap<String, String>,
}

impl ShapeFolder {
    /// Gives a name to the shapes from files that these footprints have. The same content gets only one.
    pub(super) fn for_all(path: String, footprints: &[&Footprint]) -> Self {
        let mut copies: BTreeMap<&str, &str> = BTreeMap::new();
        for shape in footprints.iter().flat_map(|footprint| &footprint.models).filter(|shape| shape.is_from_file()) {
            let Some(copy) = &shape.copy else { continue };
            copies.entry(copy).and_modify(|file| *file = shape.file.as_str().min(file)).or_insert(&shape.file);
        }
        // The ids of footprints are random, and must not decide which of two files gets the number.
        let mut copies: Vec<(&str, &str)> = copies.into_iter().map(|(copy, file)| (file, copy)).collect();
        copies.sort_unstable();
        let mut taken = Taken::default();
        let named = |(file, copy): (&str, &str)| {
            let name = shape_file_names(file).find(|name| taken.takes(name))?;
            Some((copy.to_owned(), name))
        };
        Self { path, files: copies.into_iter().filter_map(named).collect() }
    }

    /// None when nobody has the file any more.
    pub(super) fn file_of(&self, shape: &ComponentModel) -> Option<&str> {
        self.files.get(shape.copy.as_ref()?).map(String::as_str)
    }
}

/// What the file of a 3D shape can be called that was called `file` elsewhere: like that as far as Windows and KiCad
/// allow it, and then the same with a number.
pub fn shape_file_names(file: &str) -> impl Iterator<Item = String> + use<> {
    let file = file.rsplit(['/', '\\']).next().unwrap_or_default();
    let (stem, ending) = split_step(file).unwrap_or((file, ENDING));
    // KiCad would look for a variable behind these.
    let (stem, ending) = (part_file_name(&stem.replace(['$', '%'], "_")), ending.to_owned());
    let numbers = (1_u32..).map(|number| if number == 1 { String::new() } else { format!("_{number}") });
    numbers.map(move |number| format!("{stem}{number}.{ending}"))
}
