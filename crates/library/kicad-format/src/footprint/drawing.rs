//! Lines and shapes of footprints and of pads.

use allsmith_electronics_model::{Layer, LayerDrawing, LayerSet, Length, PadDrawing, Shape};

use super::EDITOR;
use crate::{
    KicadError,
    geometry::Places,
    left_out::LeftOuts,
    reader::{List, shortened},
    stroke,
};

/// What KiCad draws for a width of 0 when there is nothing else to see.
pub(super) const USUAL_WIDTH: Length = Length::from_um(100);

pub(super) struct Drawn {
    shape: Shape,
    width: Length,
    is_filled: bool,
    layers: Option<LayerSet>,
    mask_margin: Length,
}

impl Drawn {
    /// None when there is nothing to see.
    pub fn read(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<Option<Self>, KicadError> {
        let mut places = Places::default();
        let mut width = Length::ZERO;
        let mut fill = None;
        let mut layers = None;
        let mut mask_margin = Length::ZERO;
        while let Some(mut item) = list.next_list()? {
            if places.takes(&mut item, EDITOR)? {
                continue;
            }
            match item.name() {
                "width" => width = item.length(EDITOR)?,
                "stroke" => width = stroke::width(&mut item, EDITOR, left_out)?.unwrap_or(width),
                "fill" => fill = Some(read_fill(&mut item, left_out)?),
                "layer" | "layers" => layers = Some(item.layers(left_out)?),
                "solder_mask_margin" => mask_margin = item.length(EDITOR)?,
                "angle" | "locked" | "net" | "status" | "tstamp" | "uuid" => {}
                _ => left_out.add_unknown(&item),
            }
        }
        let is_on_edge = layers.is_some_and(|layers: LayerSet| layers.contains(Layer::Edge));
        let is_filled = fill.unwrap_or_else(|| match list.name() {
            "fp_poly" | "gr_poly" => !is_on_edge,
            "fp_circle" | "gr_circle" | "fp_rect" | "gr_rect" => width == Length::ZERO,
            _ => false,
        });
        let Some(shape) = places.shape(list)? else { return Ok(None) };
        // KiCad fills nothing else on a board, whatever the file says.
        let is_filled = is_filled && shape.is_closed();
        let width = if width <= Length::ZERO && !is_filled { USUAL_WIDTH } else { width.max(Length::ZERO) };
        Ok(Some(Self { shape, width, is_filled, layers, mask_margin }))
    }

    pub fn on_pad(self) -> PadDrawing {
        PadDrawing { shape: self.shape, width: self.width, filled: self.is_filled }
    }

    /// The same on every layer it lies on. Openings in the solder mask are larger than the copper.
    pub fn on_layers(self, usual: Layer, list: &mut List<'_, '_>) -> Result<Vec<LayerDrawing>, KicadError> {
        let layers = self.layers.unwrap_or_else(|| LayerSet::from_iter([usual]));
        list.makes(layers.iter().count() * corners(&self.shape))?;
        let width = |layer: Layer| match layer {
            Layer::Mask(_) => (self.width + self.mask_margin + self.mask_margin).max(Length::ZERO),
            _ => self.width,
        };
        let drawing =
            |layer| LayerDrawing { layer, shape: self.shape.clone(), width: width(layer), filled: self.is_filled };
        Ok(layers.iter().map(drawing).collect())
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
