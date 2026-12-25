//! Everything found on a board, as long as the rest of the file is not read.

use allsmith_electronics_model::{
    Area, AreaKind, BoardDrawing, BoardText, Footprint, LayerDrawing, LayerText, LooseFootprint, MarkId, NetName,
    Shape, Track, Via,
};

use super::{Link, nets::NewNames};

/// With the line it stands on, because the model can still refuse it once the origin is known.
pub struct Found<T> {
    pub item: T,
    pub line: u32,
}

/// A footprint as seen from the front, and where it stands. That both belong together is known only here, until equal
/// footprints have become one.
pub struct Placed {
    pub loose: LooseFootprint,
    pub footprint: Footprint,
    pub link: Link,
}

#[derive(Default)]
pub struct Items {
    pub edge: Vec<Found<Shape>>,
    pub footprints: Vec<Found<Placed>>,
    pub tracks: Vec<Found<Track>>,
    pub vias: Vec<Found<Via>>,
    pub areas: Vec<Found<Area>>,
    pub texts: Vec<Found<BoardText>>,
    pub drawings: Vec<Found<BoardDrawing>>,
}

impl Items {
    pub fn add_drawing(&mut self, drawing: LayerDrawing, net: Option<NetName>, line: u32) {
        let item = BoardDrawing { id: MarkId::new(), drawing, net };
        self.drawings.push(Found { item, line });
    }

    pub fn add_text(&mut self, text: LayerText, line: u32) {
        let item = BoardText { id: MarkId::new(), text };
        self.texts.push(Found { item, line });
    }

    /// That of every pad, once for each number in each footprint.
    pub fn nets_at_pads(&self) -> impl Iterator<Item = &NetName> {
        self.footprints.iter().flat_map(|found| found.item.loose.pads.values())
    }

    pub fn rename_nets(&mut self, names: &NewNames) {
        let tracks = self.tracks.iter_mut().map(|found| &mut found.item.net);
        let vias = self.vias.iter_mut().map(|found| &mut found.item.net);
        let drawings = self.drawings.iter_mut().map(|found| &mut found.item.net);
        let areas = self.areas.iter_mut().filter_map(|found| match &mut found.item.kind {
            AreaKind::Copper { net, .. } => Some(net),
            AreaKind::Keepout { .. } => None,
        });
        for net in tracks.chain(vias).chain(drawings).chain(areas) {
            *net = net.take().and_then(|net| names.of(&net));
        }
        for found in &mut self.footprints {
            found.item.loose.pads.retain(|_, net| {
                let Some(name) = names.of(net) else { return false };
                *net = name;
                true
            });
        }
    }
}
