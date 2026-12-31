//! The hidden fields by which a footprint says where its 3D shapes have come from (A658), for both directions. They are
//! called after the file of the shape. KiCad shows them, and keeps them when it saves the footprint.

use std::collections::BTreeMap;

use allsmith_electronics_model::{ComponentModel, ShapeOrigin};

use crate::escapes;

const ENDINGS: [&str; 2] = ["step", "stp"];
const SOURCE_AND_LICENSE: [&str; 2] = ["Source of ", "License of "];

/// The name of a STEP file in two parts, without the dot between them.
pub(crate) fn split_step(file: &str) -> Option<(&str, &str)> {
    file.rsplit_once('.').filter(|(_, ending)| ENDINGS.iter().any(|known| ending.eq_ignore_ascii_case(known)))
}

/// Names and texts for a shape whose file is called like this in the folder of the shapes. Empty texts say nothing.
pub(crate) fn of(shape: &ComponentModel, file: &str) -> Vec<(String, String)> {
    let Some(ShapeOrigin::File { source, license }) = &shape.origin else { return Vec::new() };
    let fields = SOURCE_AND_LICENSE.into_iter().zip([source, license]).filter(|(_, text)| !text.is_empty());
    fields.map(|(field, text)| (format!("{field}{file}"), text.clone())).collect()
}

/// What these fields have said, by the names of the files.
#[derive(Debug, Default)]
pub(crate) struct Origins(BTreeMap<String, [String; 2]>);

impl Origins {
    /// Whether a field is one of these.
    pub fn takes(&mut self, name: &str, text: &str) -> bool {
        let mut fields = SOURCE_AND_LICENSE.iter().enumerate();
        let found = fields.find_map(|(at, field)| Some((at, name.strip_prefix(field)?)));
        let Some((at, file)) = found.filter(|(_, file)| split_step(file).is_some()) else { return false };
        self.0.entry(file.to_owned()).or_default()[at] = escapes::unguarded(text);
        true
    }

    pub fn of(&self, file: &str) -> ShapeOrigin {
        let [source, license] = self.0.get(file).cloned().unwrap_or_default();
        ShapeOrigin::File { source, license }
    }
}
