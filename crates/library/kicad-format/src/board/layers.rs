//! The layers that a board has.

use allsmith_electronics_model::CopperLayer;

use crate::{KicadError, layers::in_windows, left_out::LeftOuts, reader::List};

/// How many of them are copper. `(layers (0 "F.Cu" signal) (2 "B.Cu" signal "Solder side") …)`
pub fn read(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<u8, KicadError> {
    let mut copper: usize = 0;
    while let Some(mut layer) = list.next_list()? {
        let (name, kind) = (layer.word()?.raw(), layer.word()?.raw());
        if layer.next_word()?.is_some_and(|given| !["", name, &*in_windows(name)].contains(&given.raw())) {
            left_out.add("names of layers", &layer);
        }
        let is_copper = name.ends_with(".Cu");
        if is_copper && kind != "signal" {
            left_out.add("kinds of copper layers", &layer);
        }
        copper += usize::from(is_copper);
    }
    let count = u8::try_from(copper).ok().filter(|count| (2..=CopperLayer::MAX_COUNT).contains(count));
    count.filter(|count| count.is_multiple_of(2)).ok_or_else(|| {
        list.error(format!(
            "a board has an even number of copper layers from 2 to {}, not {copper}",
            CopperLayer::MAX_COUNT
        ))
    })
}
