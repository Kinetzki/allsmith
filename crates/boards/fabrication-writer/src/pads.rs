use allsmith_electronics_model::{CopperLayer, Frame, Layer, NetName, Opening, Openings, PadKind, Patch, Point};
use allsmith_electronics_state::{PlacedFootprint, PlacedPad};

use crate::{
    attributes::{Function, Owner},
    contours::shrunk,
};

/// A pad with what the files of the layers say about it.
pub struct BoardPad<'a> {
    placed: PlacedPad<'a>,
    /// Of the footprint. Can be empty.
    reference: &'a str,
    /// Of the copper. The hole can be elsewhere.
    pub middle: Point,
    /// Turned and flipped like the pad, but around the origin.
    around_middle: Frame,
}

impl<'a> BoardPad<'a> {
    pub fn all_of(footprint: &'a PlacedFootprint) -> impl Iterator<Item = Self> {
        footprint.pads().map(|placed| {
            let own = placed.pad;
            let turned = Frame::on_board(Point::ORIGIN, footprint.angle, footprint.side);
            Self {
                reference: &footprint.reference,
                middle: footprint.frame().then(&Frame::new(own.at, own.angle)).point(own.offset),
                around_middle: turned.then(&Frame::new(Point::ORIGIN, own.angle)),
                placed,
            }
        })
    }

    /// Lies around the pad's middle. Empty when the pad leaves nothing on this layer.
    pub fn surface_on(&self, layer: Layer, board: &Openings) -> Vec<Patch> {
        let own = self.placed.pad;
        let surface = match layer {
            _ if !self.placed.layers.contains(layer) => return Vec::new(),
            Layer::Copper(_) if own.is_only_a_hole() => return Vec::new(),
            Layer::Mask(_) => left_open(own.mask_opening(board)),
            Layer::Paste(_) => left_open(own.paste_opening(board)),
            _ => own.shape.patches(),
        };
        surface.iter().map(|patch| patch.placed(&self.around_middle)).collect()
    }

    /// Only outer layers have pads that something is soldered to.
    pub fn function_on(&self, layer: CopperLayer) -> Function {
        match self.placed.pad.kind {
            PadKind::Hole => Function::WasherPad,
            PadKind::Through => Function::ComponentPad,
            PadKind::Contact if layer.side().is_some() => Function::ConnectorPad,
            PadKind::Surface if layer.side().is_some() => Function::SurfacePad,
            PadKind::Contact | PadKind::Surface => Function::Conductor,
        }
    }

    pub fn owner_on(&self, layer: CopperLayer) -> Owner<'a> {
        let number = self.placed.pad.number.as_str();
        let can_have_net = !number.is_empty() && self.placed.pad.kind != PadKind::Hole;
        let without_net = if can_have_net { "N/C" } else { "" };
        let owner = self.component();
        Owner {
            pin: owner.component.filter(|_| layer.side().is_some()).map(|reference| (reference, number)),
            net: Some(self.placed.net.map_or(without_net, NetName::as_str)),
            ..owner
        }
    }

    /// For layers without nets.
    pub fn component(&self) -> Owner<'a> {
        Owner::component(self.reference)
    }
}

fn left_open(Opening { patches, narrowed }: Opening) -> Vec<Patch> {
    let narrowed = narrowed.iter().flat_map(|(surface, by)| shrunk(surface, by.nm())).map(Patch::polygon);
    narrowed.chain(patches).collect()
}
