use std::sync::Arc;

use allsmith_doc_checks::{DocError, find, identified};
use allsmith_ids::*;

use crate::*;

identified! {
    Circuit, CircuitId, "circuit";
    Page, PageId, "page";
    Component, ComponentId, "component";
    Wire, WireId, "wire";
    Label, LabelId, "net name";
    Supply, SupplyId, "supply symbol";
    PageText, MarkId, "text";
    Symbol, SymbolId, "symbol";
    Board, BoardId, "board";
    Footprint, FootprintId, "footprint";
    LooseFootprint, LooseId, "footprint without a component";
    Track, TrackId, "track";
    Via, ViaId, "via";
    Area, AreaId, "area";
    BoardText, MarkId, "text";
    BoardDrawing, MarkId, "drawing";
}

/// The project's symbols and footprints, which circuits and boards refer to.
#[derive(Debug, Clone, Copy)]
pub struct Catalog<'a> {
    pub symbols: &'a [Arc<Symbol>],
    pub footprints: &'a [Arc<Footprint>],
}

impl<'a> Catalog<'a> {
    pub fn symbol(&self, id: SymbolId) -> Result<&'a Arc<Symbol>, DocError> {
        find(self.symbols, id)
    }

    pub fn footprint(&self, id: FootprintId) -> Result<&'a Arc<Footprint>, DocError> {
        find(self.footprints, id)
    }
}
