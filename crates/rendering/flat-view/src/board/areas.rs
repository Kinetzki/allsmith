//! Draws copper areas.

use std::sync::Arc;

use allsmith_electronics_model::{Area, AreaKind, Layer};
use allsmith_electronics_state::{BoardItem, FilledArea};
use allsmith_flat_scene::{Pen, Piece};

use super::{
    HAIRLINE, Job, along,
    layers::{Kind, Layers},
    order::Level,
};
use crate::{colors, surface::cover_region};

/// The outlines are drawn even where there is no copper, so that every area can be seen and pointed at.
pub fn put_outlines(layers: &mut Layers, areas: &[Arc<Area>]) {
    for area in areas.iter().filter(|area| matches!(area.kind, AreaKind::Copper { .. })) {
        let lines = along([&area.outline].into_iter().chain(&area.cutouts), HAIRLINE);
        for layer in area.layers.iter() {
            layers.put(layer, Kind::AreaOutlines, Some(BoardItem::Area(area.id)), lines.clone());
        }
    }
}

/// The copper on each layer that is shown. That of every area is a piece of its own, which stays as it is when others
/// change.
pub fn fill<'a>(areas: &'a [Arc<FilledArea>], layers: &Layers) -> Vec<Job<'a>> {
    let shown = areas.iter().filter(|area| layers.shows(Layer::Copper(area.layer)));
    shown.map(|area| -> Job { Box::new(move || draw(area).into_iter().collect()) }).collect()
}

fn draw(filled: &FilledArea) -> Option<(Level, Arc<Piece>)> {
    let level = Level::Layer(Layer::Copper(filled.layer));
    let item = BoardItem::Area(filled.area);
    let mut pen = Pen::new(format!("{level}/{item}"), colors::area(filled.layer));
    pen.item(item);
    filled.pieces.iter().for_each(|region| cover_region(&mut pen, region));
    Some((level, pen.finish()?))
}
