//! How KiCad says a line looks: `(stroke (width 0.12) (type solid))`.

use allsmith_electronics_model::Length;

use crate::{KicadError, effects::note_colour, left_out::LeftOuts, measures::Editor, reader::List};

/// The width of the pen, if the list names one. Dashes and colours are left out.
pub(crate) fn width(
    list: &mut List<'_, '_>,
    editor: Editor,
    left_out: &mut LeftOuts,
) -> Result<Option<Length>, KicadError> {
    let mut width = None;
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "width" => width = Some(item.length(editor)?),
            "type" => {
                if !matches!(item.word()?.raw(), "solid" | "default") {
                    left_out.add("line patterns", &item);
                }
            }
            "color" => note_colour(&mut item, left_out)?,
            _ => left_out.add_unknown(&item),
        }
    }
    Ok(width)
}
