//! The layers of a board, and those that something lies on.

use allsmith_electronics_model::{CopperLayer, Layer, LayerSet, Side};

use super::list::Lists;
use crate::layers::in_windows;

const SIDED: [fn(Side) -> Layer; 6] =
    [Layer::Adhesive, Layer::Paste, Layer::Print, Layer::Mask, Layer::Courtyard, Layer::Body];
/// Where the layers with only one of their kind stand among them in KiCad's list.
const AFTER_MASK: usize = 4;
const SINGLE: [Layer; 6] = [Layer::Drawings, Layer::Comments, Layer::Eco(1), Layer::Eco(2), Layer::Edge, Layer::Margin];
/// How many layers for anything a new board of KiCad has.
const USUAL_USER_LAYERS: u8 = 4;

impl Lists {
    pub fn layer(&mut self, layer: Layer) {
        self.named("layer", &layer.to_string());
    }

    pub fn layers(&mut self, layers: LayerSet) {
        let names = layers.names();
        let mut single: Vec<Layer> = layers.iter().filter(|layer| names.contains(&layer.to_string())).collect();
        single.sort_by_key(|layer| number(*layer));
        self.list("layers", |lists| {
            names.iter().filter(|name| name.starts_with("*.")).for_each(|name| lists.text(name));
            single.iter().for_each(|layer| lists.text(&layer.to_string()));
        });
    }

    pub fn layers_of_area(&mut self, layers: LayerSet) {
        let mut some = layers.iter();
        match (some.next(), some.next()) {
            (Some(only), None) => self.layer(only),
            _ => self.layers(layers),
        }
    }

    /// Every layer that the board has. KiCad drops what lies on any other one.
    pub fn layer_table(&mut self, copper_layers: u8, used: LayerSet) {
        let copper = CopperLayer::stack(copper_layers).map(Layer::Copper);
        let sided = |kinds: &[fn(Side) -> Layer]| -> Vec<Layer> {
            kinds.iter().flat_map(|kind| [kind(Side::Front), kind(Side::Back)]).collect()
        };
        let is_wanted = |layer: &Layer| match layer {
            Layer::User(number) => *number > USUAL_USER_LAYERS,
            _ => false,
        };
        let user = (1..=USUAL_USER_LAYERS).map(Layer::User).chain(used.iter().filter(is_wanted));
        let (before, after) = SIDED.split_at(AFTER_MASK);
        let others = sided(before).into_iter().chain(SINGLE).chain(sided(after)).chain(user);
        self.list("layers", |lists| {
            copper.for_each(|layer| lists.table_entry(layer, "signal"));
            others.for_each(|layer| lists.table_entry(layer, "user"));
        });
    }

    fn table_entry(&mut self, layer: Layer, kind: &'static str) {
        let name = layer.to_string();
        let shown = in_windows(&name);
        self.numbered(number(layer), |lists| {
            lists.text(&name);
            lists.word(kind);
            if *shown != name {
                lists.text(&shown);
            }
        });
    }
}

/// KiCad's own number, `PCB_LAYER_ID`: even ones for copper, odd ones for all others.
fn number(layer: Layer) -> u32 {
    let of = |side: Side, front: u32, back: u32| match side {
        Side::Front => front,
        Side::Back => back,
    };
    match layer {
        Layer::Copper(CopperLayer::FRONT) => 0,
        Layer::Copper(CopperLayer::BACK) => 2,
        Layer::Copper(inner) => {
            let before = CopperLayer::stack(CopperLayer::MAX_COUNT).take_while(|layer| *layer != inner).count();
            2 * before as u32 + 2
        }
        Layer::Mask(side) => of(side, 1, 3),
        Layer::Print(side) => of(side, 5, 7),
        Layer::Adhesive(side) => of(side, 9, 11),
        Layer::Paste(side) => of(side, 13, 15),
        Layer::Drawings => 17,
        Layer::Comments => 19,
        Layer::Eco(1) => 21,
        Layer::Eco(_) => 23,
        Layer::Edge => 25,
        Layer::Margin => 27,
        Layer::Courtyard(side) => of(side, 31, 29),
        Layer::Body(side) => of(side, 35, 33),
        Layer::User(number) => 37 + 2 * u32::from(number),
    }
}
