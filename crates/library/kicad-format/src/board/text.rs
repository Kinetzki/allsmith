//! Texts that stand on a board.

use allsmith_electronics_model::{Layer, LayerDrawing, LayerText, Side};

use super::{common::LOCKS, places::Places, variables::Variables};
use crate::{
    KicadError,
    effects::Effects,
    escapes::unguarded,
    footprint::text::{Standing, TextBox, read_layer, read_words},
    left_out::LeftOuts,
    measures::Editor,
    reader::List,
};

/// What becomes of a text: itself, and the lines around it or the strokes of one that ours cannot be.
#[derive(Default)]
pub struct Written {
    pub text: Option<LayerText>,
    pub drawings: Vec<LayerDrawing>,
}

pub fn read(
    list: &mut List<'_, '_>,
    variables: &Variables<'_>,
    left_out: &mut LeftOuts,
) -> Result<Written, KicadError> {
    let text = read_shown(list, variables, left_out)?;
    let mut standing = Standing::on(Layer::Print(Side::Front));
    let mut layer = None;
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "at" => (standing.at, standing.angle) = (item.sheet_point()?, item.angle()?),
            "layer" => layer = read_layer(&mut item, left_out)?,
            "effects" => standing.effects = Effects::read(&mut item, Editor::Footprints, left_out)?,
            "locked" => left_out.add_if_set(LOCKS, &mut item)?,
            "uuid" | "tstamp" | "render_cache" => {}
            _ => left_out.add_unknown(&item),
        }
    }
    let mut written = Written::default();
    if let Some(layer) = layer {
        written.write(Standing { layer, ..standing }, text, list, left_out)?;
    }
    Ok(written)
}

/// A box becomes the lines around it and a text that is broken into lines where KiCad breaks it.
pub fn read_box(
    list: &mut List<'_, '_>,
    variables: &Variables<'_>,
    left_out: &mut LeftOuts,
) -> Result<Written, KicadError> {
    let text = read_shown(list, variables, left_out)?;
    let mut places = Places::default();
    let text_box = TextBox::read(list, left_out, &mut |item| places.takes(item))?;
    let corners = places.into_corners(list)?;
    let laid_out = text_box.lay_out(&text, &corners, list)?;
    let mut written = Written { text: None, drawings: text_box.border(corners).into_iter().collect() };
    if let Some((standing, text)) = laid_out {
        written.write(standing, text, list, left_out)?;
    }
    Ok(written)
}

/// The words of a text as KiCad shows them.
fn read_shown(
    list: &mut List<'_, '_>,
    variables: &Variables<'_>,
    left_out: &mut LeftOuts,
) -> Result<String, KicadError> {
    let text = variables.fill_in(&read_words(list)?);
    left_out.add_variables(&text, &[], list);
    Ok(unguarded(&text))
}

impl Written {
    fn write(
        &mut self,
        mut standing: Standing,
        text: String,
        list: &mut List<'_, '_>,
        left_out: &mut LeftOuts,
    ) -> Result<(), KicadError> {
        // KiCad hides only texts of footprints.
        standing.effects.is_hidden = false;
        if !standing.reads_right() {
            // Lines on the edge would cut the board.
            if standing.layer != Layer::Edge {
                self.drawings.extend(standing.strokes(&text, list)?);
                return Ok(());
            }
            left_out.add("mirrored texts", list);
        }
        self.text = Some(standing.with(text)).filter(|text| !text.text.is_empty());
        Ok(())
    }
}
