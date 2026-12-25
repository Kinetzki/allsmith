//! KiCad's layers, for both directions.

use std::borrow::Cow;

use allsmith_electronics_model::{CopperLayer, Layer, LayerSet, NotALayer};

use crate::{KicadError, left_out::LeftOuts, reader::List};

/// How KiCad's names for its layers differ between its files and its windows.
const IN_WINDOWS: [(&str, &str); 7] = [
    ("Adhes", "Adhesive"),
    ("SilkS", "Silkscreen"),
    ("CrtYd", "Courtyard"),
    ("Dwgs.User", "User.Drawings"),
    ("Cmts.User", "User.Comments"),
    ("Eco1.User", "User.Eco1"),
    ("Eco2.User", "User.Eco2"),
];

impl List<'_, '_> {
    /// Also understands names for several layers, such as `*.Cu`. Unknown ones are left out.
    pub fn layers(&mut self, left_out: &mut LeftOuts) -> Result<LayerSet, KicadError> {
        let mut layers = LayerSet::default();
        while let Some(word) = self.next_word()? {
            match named(word.raw()) {
                Ok(more) => layers = layers.and(more),
                Err(_) => left_out.add("unknown layers", self),
            }
        }
        Ok(layers)
    }
}

/// The name that people see for the layer that a file calls so.
pub(crate) fn in_windows(name: &str) -> Cow<'_, str> {
    let found = IN_WINDOWS.iter().find(|(file, _)| name.ends_with(file));
    found.map_or(Cow::Borrowed(name), |(file, window)| Cow::Owned(name.replace(file, window)))
}

pub(crate) fn named(name: &str) -> Result<LayerSet, NotALayer> {
    match name {
        "*In.Cu" => Ok((1..CopperLayer::MAX_COUNT).filter_map(CopperLayer::inner).map(Layer::Copper).collect()),
        _ => LayerSet::from_names([name]),
    }
}
