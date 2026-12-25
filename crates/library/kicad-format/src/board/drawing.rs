//! Lines and shapes that are drawn on a board.

use allsmith_electronics_model::{Layer, LayerDrawing, LayerSet, Length, NetName, Shape};

use super::{
    common::{Common, LOCKS},
    places::Places,
};
use crate::{
    KicadError,
    left_out::LeftOuts,
    measures::Editor,
    reader::{List, shortened},
    stroke,
};

/// What KiCad draws for a width of 0 when there is nothing else to see.
const USUAL_WIDTH: Length = Length::from_um(100);

/// The same shape on every layer it lies on.
#[derive(Default)]
pub struct Drawn {
    pub drawings: Vec<LayerDrawing>,
    pub net: Option<NetName>,
}

pub fn read(list: &mut List<'_, '_>, common: &mut Common) -> Result<Drawn, KicadError> {
    let left_out = &mut common.left_out;
    let mut places = Places::default();
    let mut width = Length::ZERO;
    let mut fill = None;
    let mut layers = LayerSet::default();
    let mut mask_margin = common.setup.openings.mask_margin;
    let mut net = None;
    while let Some(mut item) = list.next_list()? {
        if places.takes(&mut item)? {
            continue;
        }
        match item.name() {
            "width" => width = item.sheet_length()?,
            "stroke" => width = stroke::width(&mut item, Editor::Footprints, left_out)?.unwrap_or(width),
            "fill" => fill = Some(read_fill(&mut item, left_out)?),
            "layer" | "layers" => layers = item.layers(left_out)?,
            "solder_mask_margin" => mask_margin = item.sheet_length()?,
            "net" => net = common.nets.read(&mut item)?,
            "locked" => left_out.add_if_set(LOCKS, &mut item)?,
            "angle" | "status" | "tstamp" | "uuid" => {}
            _ => left_out.add_unknown(&item),
        }
    }
    let is_filled = fill.unwrap_or_else(|| match list.name() {
        "gr_poly" => !layers.contains(Layer::Edge),
        "gr_circle" | "gr_rect" => width == Length::ZERO,
        _ => false,
    });
    let Some(shape) = places.shape(list)? else { return Ok(Drawn::default()) };
    // KiCad fills nothing else on a board, whatever the file says.
    let filled = is_filled && shape.is_closed();
    let width = if width <= Length::ZERO && !filled { USUAL_WIDTH } else { width.max(Length::ZERO) };
    list.makes(layers.iter().count() * corners(&shape))?;
    let drawing = |layer| LayerDrawing { layer, shape: shape.clone(), width, filled };
    let mut drawings: Vec<LayerDrawing> = layers.iter().map(drawing).collect();
    open_mask(&mut drawings, mask_margin, list, left_out);
    Ok(Drawn { drawings, net })
}

/// Gives an opening in the solder mask over drawn copper its margin. The drawings are one shape on several layers.
pub fn open_mask(drawings: &mut [LayerDrawing], margin: Length, list: &List<'_, '_>, left_out: &mut LeftOuts) {
    let has_copper = drawings.iter().any(|drawing| drawing.layer.copper().is_some());
    for opening in drawings.iter_mut().filter(|drawing| has_copper && matches!(drawing.layer, Layer::Mask(_))) {
        let width = opening.width + margin + margin;
        if opening.filled && width < Length::ZERO {
            left_out.add("openings that are smaller than their copper", list);
        }
        opening.width = width.max(Length::ZERO);
    }
}

fn corners(shape: &Shape) -> usize {
    match shape {
        Shape::Lines { points } | Shape::Polygon { points } => points.len(),
        _ => 1,
    }
}

fn read_fill(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<bool, KicadError> {
    let Some(word) = list.next_word()? else { return Ok(false) };
    match word.raw() {
        "yes" | "solid" => Ok(true),
        "no" | "none" => Ok(false),
        "hatch" | "reverse_hatch" | "cross_hatch" => {
            left_out.add("hatched areas", list);
            Ok(false)
        }
        other => Err(list.error_at(word, format!("`{}` is no filling", shortened(other)))),
    }
}
