use std::sync::Arc;

use allsmith_electronics_model::{
    Angle, Caption, Footprint, Frame, Layer, LayerSet, LayerText, NetName, Pad, Patch, Placement, Point, Presence,
    Side, TextPlace,
};

use crate::{BoardItem, FootprintOwner};

/// A footprint as it lies on a board. A component without a place lies beside it until it gets one (A129).
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedFootprint {
    pub owner: FootprintOwner,
    pub reference: String,
    pub value: String,
    pub footprint: Arc<Footprint>,
    pub at: Point,
    pub angle: Angle,
    pub side: Side,
    pub is_placed: bool,
    pub is_locked: bool,
    /// Whether it is assembled. If not, only its pads are on the board.
    pub is_fitted: bool,
    pub presence: Presence,
    /// Where they were moved to, seen from the footprint.
    pub reference_place: Option<TextPlace>,
    pub value_place: Option<TextPlace>,
    /// The net of each pad, in the order of the footprint's pads.
    pub nets: Vec<Option<NetName>>,
    /// Of the board, which decides where inner layers come to lie on the back.
    pub copper_layers: u8,
}

/// A pad as it lies on a board, seen from the front.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedPad<'a> {
    pub item: BoardItem,
    pub pad: &'a Pad,
    pub net: Option<&'a NetName>,
    pub layers: LayerSet,
    /// The middle of its hole, or of its copper when it has none.
    pub at: Point,
    /// Where the pad's own x axis points.
    pub angle: Angle,
    /// Moves what is drawn around the middle of the pad's copper to the board.
    pub frame: Frame,
    pub copper: Vec<Patch>,
    pub hole: Option<Patch>,
}

impl PlacedFootprint {
    pub fn frame(&self) -> Frame {
        Frame::on_board(self.at, self.angle, self.side)
    }

    /// How it stands, if it belongs to a component. One without a place would stand where it is shown beside the board.
    pub fn placement(&self) -> Option<Placement> {
        let FootprintOwner::Component(component) = self.owner else { return None };
        Some(Placement {
            component,
            at: self.at,
            angle: self.angle,
            side: self.side,
            locked: self.is_locked,
            reference_text: self.reference_place,
            value_text: self.value_place,
        })
    }

    /// Where something on this layer of the footprint comes to lie.
    pub fn layer(&self, layer: Layer) -> Layer {
        match self.side {
            Side::Front => layer,
            Side::Back => layer.flipped(self.copper_layers),
        }
    }

    /// The same for several layers.
    pub fn layers(&self, layers: LayerSet) -> LayerSet {
        match self.side {
            Side::Front => layers,
            Side::Back => layers.flipped(self.copper_layers),
        }
    }

    pub fn pads(&self) -> impl Iterator<Item = PlacedPad<'_>> {
        (0..self.footprint.pads.len()).filter_map(|index| self.pad(index))
    }

    /// Counted from 0, as in `BoardItem::Pad`.
    pub fn pad(&self, index: usize) -> Option<PlacedPad<'_>> {
        let frame = self.frame();
        let pad = self.footprint.pads.get(index)?;
        Some(PlacedPad {
            item: BoardItem::Pad { owner: self.owner, index },
            pad,
            net: self.nets.get(index).and_then(Option::as_ref),
            layers: self.layers(pad.layers),
            at: frame.point(pad.at),
            angle: match self.side {
                Side::Front => self.angle + pad.angle,
                Side::Back => self.angle - pad.angle,
            },
            frame: frame.then(&Frame::new(pad.at, pad.angle)).then(&Frame::new(pad.offset, Angle::ZERO)),
            copper: pad.patches().iter().map(|patch| patch.placed(&frame)).collect(),
            hole: pad.hole_patch().map(|patch| patch.placed(&frame)),
        })
    }

    /// The graphics that belong to the footprint itself.
    pub fn drawings(&self) -> impl Iterator<Item = (Layer, Vec<Patch>)> {
        let drawings = self.footprint.drawings.iter();
        drawings.map(|drawing| (self.layer(drawing.layer), self.placed(&drawing.patches())))
    }

    /// Reference, value and further texts, without the hidden ones.
    pub fn texts(&self) -> impl Iterator<Item = (Layer, Vec<Patch>)> {
        self.written().map(|(_, text)| (text.layer, text.patches(&self.reference, &self.value)))
    }

    /// The same as they stand on the board, each with what it can be pointed at by.
    pub fn written(&self) -> impl Iterator<Item = (BoardItem, LayerText)> {
        let captions = Caption::ALL.into_iter().map(|caption| (self.caption_item(caption), self.caption(caption)));
        let others = self.footprint.texts.iter().map(|text| (BoardItem::Footprint(self.owner), self.on_board(text)));
        captions.chain(others).filter(|(_, text)| !text.place.hidden)
    }

    /// The reference or the value as it stands on the board, or would stand there if it were not hidden.
    pub fn caption(&self, caption: Caption) -> LayerText {
        let text = caption.of(&self.footprint.reference_text, &self.footprint.value_text);
        self.on_board(&LayerText { place: self.caption_place(caption), ..text.clone() })
    }

    /// The same as seen from the footprint.
    pub fn caption_place(&self, caption: Caption) -> TextPlace {
        let own = caption.of(&self.footprint.reference_text, &self.footprint.value_text).place;
        caption.of(self.reference_place, self.value_place).unwrap_or(own)
    }

    /// As long as the footprint has no place, its texts only move with it.
    fn caption_item(&self, caption: Caption) -> BoardItem {
        let owner = self.owner;
        if self.is_placed { BoardItem::Caption { caption, owner } } else { BoardItem::Footprint(owner) }
    }

    /// Texts are not simply placed as all else is: like in KiCad, none of them stands on its head, however the
    /// footprint is turned.
    fn on_board(&self, text: &LayerText) -> LayerText {
        let place = text.place.on_board(&self.frame(), self.angle).upright();
        LayerText { layer: self.layer(text.layer), place, ..text.clone() }
    }

    fn placed(&self, patches: &[Patch]) -> Vec<Patch> {
        let frame = self.frame();
        patches.iter().map(|patch| patch.placed(&frame)).collect()
    }
}
