//! Collects what is drawn on a page, and draws it.

use std::{collections::BTreeMap, fmt::Display, sync::Arc};

use allsmith_electronics_model::{Angle, Patch, TextPlace};
use allsmith_electronics_state::PageItem;
use allsmith_flat_scene::{Color, Pen, Piece};

use crate::{
    colors, parallel,
    surface::{cover, hand_to},
};

/// From the bottom to the top as in KiCad. Each becomes a piece of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Paper,
    Bodies,
    Lines,
    SymbolTexts,
    Pins,
    UnfittedMarks,
    Wires,
    PinWires,
    Texts,
    Labels,
    PinNets,
    UnusedPins,
    Dots,
    PinNames,
    PinNumbers,
    Values,
    References,
}

impl Kind {
    fn name_and_color(self) -> (&'static str, Color) {
        match self {
            Self::Paper => ("paper", colors::PAPER_EDGE),
            Self::Bodies => ("symbols/bodies", colors::SYMBOL_BODY),
            Self::Lines => ("symbols/lines", colors::SYMBOL),
            Self::SymbolTexts => ("symbols/texts", colors::SYMBOL),
            Self::Pins => ("pins/lines", colors::PIN),
            Self::UnfittedMarks => ("symbols/not fitted", colors::UNFITTED_MARK),
            Self::Wires => ("wires", colors::WIRE),
            Self::PinWires => ("pins/wires", colors::WIRE),
            Self::Texts => ("texts", colors::TEXT),
            Self::Labels => ("labels", colors::NET_NAME),
            Self::PinNets => ("pins/nets", colors::NET_NAME),
            Self::UnusedPins => ("pins/unused", colors::UNUSED_PIN),
            Self::Dots => ("dots", colors::DOT),
            Self::PinNames => ("pins/names", colors::PIN_NAME),
            Self::PinNumbers => ("pins/numbers", colors::PIN_NUMBER),
            Self::Values => ("symbols/values", colors::VALUE),
            Self::References => ("symbols/references", colors::REFERENCE),
        }
    }
}

/// What lies on the page, by its kind and whether it is pale because its component is not fitted.
#[derive(Default)]
pub struct Sheet(BTreeMap<(Kind, bool), Vec<Figure>>);

/// What is drawn in one go.
pub struct Figure {
    pub item: Option<PageItem>,
    pub patches: Vec<Patch>,
    /// What it says and at which angle, if it is a text.
    pub words: Option<(String, Angle)>,
}

impl Figure {
    pub fn drawn(item: &PageItem, patches: Vec<Patch>) -> Self {
        Self { item: Some(item.clone()), patches, words: None }
    }

    pub fn written(item: &PageItem, place: &TextPlace, text: &str) -> Self {
        Self { words: Some((text.to_owned(), place.angle)), ..Self::drawn(item, place.patches(text)) }
    }
}

impl Sheet {
    /// What has no item cannot be pointed at.
    pub fn put(&mut self, kind: Kind, item: Option<&PageItem>, patches: Vec<Patch>) {
        self.put_for(true, kind, Figure { item: item.cloned(), patches, words: None });
    }

    pub fn write(&mut self, kind: Kind, item: &PageItem, place: &TextPlace, text: &str) {
        self.put_for(true, kind, Figure::written(item, place, text));
    }

    /// What belongs to a component that is not fitted is drawn paler.
    pub fn put_for(&mut self, is_fitted: bool, kind: Kind, figure: Figure) {
        if !figure.patches.is_empty() {
            self.0.entry((kind, !is_fitted)).or_default().push(figure);
        }
    }

    /// Takes over what lies on another one.
    pub fn add(&mut self, other: Self) {
        for (kind, figures) in other.0 {
            self.0.entry(kind).or_default().extend(figures);
        }
    }

    /// From the bottom to the top, those of one colour together.
    pub fn figures(&self) -> impl Iterator<Item = (Color, &[Figure])> {
        self.0.iter().map(|((kind, is_pale), figures)| (color(*kind, *is_pale), figures.as_slice()))
    }

    /// `name` tells what an item is called in the picture. One without a name cannot be pointed at.
    pub fn draw<N: Display>(self, name: impl Fn(PageItem) -> Option<N> + Sync) -> Vec<Arc<Piece>> {
        let kinds = self.0.into_iter().collect();
        let draw = |((kind, is_pale), figures)| draw(kind, is_pale, figures, &name);
        parallel::map(kinds, draw).into_iter().flatten().collect()
    }
}

fn draw<N: Display>(
    kind: Kind,
    is_pale: bool,
    figures: Vec<Figure>,
    name_of: impl Fn(PageItem) -> Option<N>,
) -> Option<Arc<Piece>> {
    let (name, _) = kind.name_and_color();
    let name = if is_pale { format!("{name} (not fitted)") } else { name.to_owned() };
    let mut pen = Pen::new(name, color(kind, is_pale));
    for figure in figures {
        cover(hand_to(&mut pen, figure.item.and_then(&name_of).as_ref()), &figure.patches);
    }
    pen.finish()
}

fn color(kind: Kind, is_pale: bool) -> Color {
    let (_, color) = kind.name_and_color();
    if is_pale { colors::unfitted(color) } else { color }
}
