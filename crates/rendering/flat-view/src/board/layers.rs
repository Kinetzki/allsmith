//! Collects what lies on each layer, and draws it.

use std::{cmp::Reverse, collections::BTreeMap, fmt::Display, sync::Arc};

use allsmith_electronics_model::{CopperLayer, Layer, LayerSet, Patch};
use allsmith_electronics_state::BoardItem;
use allsmith_flat_scene::{Pen, Piece};

use super::{Job, order::Level};
use crate::{
    colors,
    surface::{cover, cover_once, hand_to},
};

/// From the bottom to the top of a layer. All of them lie on the copper of areas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    AreaOutlines,
    Keepouts,
    Outline,
    Drawings,
    Texts,
    Tracks,
    Pads,
    Vias,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::AreaOutlines => "area outlines",
            Self::Keepouts => "keep-outs",
            Self::Outline => "outline",
            Self::Drawings => "drawings",
            Self::Texts => "texts",
            Self::Tracks => "tracks",
            Self::Pads => "pads",
            Self::Vias => "vias",
        }
    }

    /// Whether it is there on the finished board. The others are lines that only stand for something.
    fn is_made(self) -> bool {
        !matches!(self, Self::AreaOutlines | Self::Keepouts | Self::Outline)
    }
}

/// What lies on the layers that are shown.
pub struct Layers {
    shown: LayerSet,
    copper_layers: u8,
    figures: BTreeMap<Layer, Vec<Figure>>,
}

struct Figure {
    kind: Kind,
    item: Option<BoardItem>,
    patches: Vec<Patch>,
}

impl Layers {
    /// Copper layers that the board lacks are not shown.
    pub fn new(wanted: LayerSet, copper_layers: u8) -> Self {
        let exists = |layer: &Layer| layer.copper().is_none_or(|copper| copper.is_on(copper_layers));
        Self { shown: wanted.iter().filter(exists).collect(), copper_layers, figures: BTreeMap::new() }
    }

    /// The same layers with nothing on them.
    pub fn blank(&self) -> Self {
        Self { figures: BTreeMap::new(), ..*self }
    }

    pub fn shows(&self, layer: Layer) -> bool {
        self.shown.contains(layer)
    }

    pub fn copper(&self) -> impl Iterator<Item = CopperLayer> + use<> {
        self.shown.copper(self.copper_layers)
    }

    /// What has no item cannot be pointed at.
    pub fn put(&mut self, layer: Layer, kind: Kind, item: Option<BoardItem>, patches: Vec<Patch>) {
        if self.shows(layer) && !patches.is_empty() {
            self.figures.entry(layer).or_default().push(Figure { kind, item, patches });
        }
    }

    /// Takes over what lies on other layers.
    pub fn add(&mut self, others: Self) {
        for (layer, figures) in others.figures {
            self.figures.entry(layer).or_default().extend(figures);
        }
    }

    /// What is there on the finished board, on each layer. `has` tells whether an item is.
    pub fn made(self, has: impl Fn(Layer, BoardItem) -> bool) -> BTreeMap<Layer, Vec<Patch>> {
        let made = |layer: Layer, figures: Vec<Figure>| {
            let is_made = |figure: &Figure| figure.kind.is_made() && figure.item.is_none_or(|item| has(layer, item));
            figures.into_iter().filter(is_made).flat_map(|figure| figure.patches).collect()
        };
        self.figures.into_iter().map(|(layer, figures)| (layer, made(layer, figures))).collect()
    }

    /// `name` tells what an item is called in the picture. One without a name cannot be pointed at.
    pub fn draw<'a, N: Display>(self, name: &'a (impl Fn(BoardItem) -> Option<N> + Sync)) -> Vec<Job<'a>> {
        let layers = self.figures.into_iter();
        layers.map(|(layer, figures)| -> Job { Box::new(move || draw(layer, figures, name)) }).collect()
    }
}

/// One piece for every kind. A translucent layer becomes a single piece, in which nothing may overlap.
fn draw<N: Display>(
    layer: Layer,
    mut figures: Vec<Figure>,
    name: impl Fn(BoardItem) -> Option<N>,
) -> Vec<(Level, Arc<Piece>)> {
    let color = colors::layer(layer);
    let [.., opacity] = color;
    if opacity < u8::MAX {
        // Where things overlap, the upper one can be pointed at.
        figures.sort_by_key(|figure| Reverse(figure.kind));
        let parts: Vec<_> = figures.into_iter().map(|figure| (figure.item.and_then(&name), figure.patches)).collect();
        let mut pen = Pen::new(format!("{layer}/openings"), color);
        cover_once(&mut pen, &parts);
        return on(layer, [pen]);
    }
    let mut pens = BTreeMap::new();
    for figure in figures {
        let new = || Pen::new(format!("{layer}/{}", figure.kind.name()), color);
        let pen = pens.entry(figure.kind).or_insert_with(new);
        cover(hand_to(pen, figure.item.and_then(&name).as_ref()), &figure.patches);
    }
    on(layer, pens.into_values())
}

fn on(layer: Layer, pens: impl IntoIterator<Item = Pen>) -> Vec<(Level, Arc<Piece>)> {
    pens.into_iter().filter_map(Pen::finish).map(|piece| (Level::Layer(layer), piece)).collect()
}
