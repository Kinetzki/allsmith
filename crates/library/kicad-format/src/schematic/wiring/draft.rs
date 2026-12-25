//! A page that is being made. Everything on it is already seen from our origin.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    ops::Range,
    sync::Arc,
};

use allsmith_electronics_model::{
    Label, LabelId, NetName, Page, PinKind, Point, Supply, SupplyId, Turn, Wire, WireId, check,
};

use crate::schematic::{
    components::{Role, Standing},
    file::SheetFile,
    losses::{Losses, Origin},
    nets::{NetNames, PlacedPin, Web},
    places::on_page,
};

use super::spots::End;

/// `net` is always the first item of a net in `Web::joined`.
pub(in crate::schematic) struct Draft<'a> {
    pub file: &'a SheetFile,
    /// Leads from KiCad's origin to ours.
    pub shift: Point,
    pub(super) wires: Vec<DraftWire>,
    pub(super) labels: Vec<DraftLabel>,
    /// By the index of their symbol among all that stand on sheets.
    pub supplies: BTreeMap<usize, Supply>,
    /// Those that connect.
    pub(super) pins: Vec<DraftPin>,
    /// All that the sheet has, among the pins of all sheets.
    pub all_pins: Range<usize>,
    /// The nets of sheets on this one that are left open on purpose, by where they would leave the sheet. As seen from
    /// KiCad's origin.
    pub(super) open: HashMap<Point, usize>,
}

#[derive(Clone, Copy)]
pub(super) struct DraftWire {
    pub wire: Wire,
    pub net: usize,
    pub origin: Origin,
}

pub(super) struct DraftLabel {
    pub label: Label,
    pub net: usize,
    pub origin: Origin,
}

pub(super) struct DraftPin {
    /// Among the pins of all sheets.
    pub index: usize,
    pub at: Point,
    pub net: usize,
}

impl<'a> Draft<'a> {
    /// What cannot be on one of our pages is left out and listed.
    pub fn new(
        file: &'a SheetFile,
        web: &mut Web<'_>,
        sheet: usize,
        standing: &[Standing<'a>],
        names: &NetNames,
        losses: &mut Losses<'a>,
    ) -> Self {
        let shift = on_page(Point::ORIGIN, file.size);
        let Web { joined, sheets, pins } = web;
        let items = &sheets[sheet];
        let mut draft = Self {
            file,
            shift,
            wires: Vec::new(),
            labels: Vec::new(),
            supplies: BTreeMap::new(),
            pins: Vec::new(),
            all_pins: items.pins.clone(),
            open: HashMap::new(),
        };
        for (item, line) in (items.wires..).zip(&file.wires).filter(|(_, line)| line.from != line.to) {
            let wire = Wire { id: WireId::new(), from: line.from + shift, to: line.to + shift };
            match check::wire(&wire) {
                Ok(()) => draft.wires.push(DraftWire { wire, net: joined.first(item), origin: line.origin }),
                Err(reason) => losses.add(&file.name, &format!("wires: {reason}"), line.origin),
            }
        }
        for (item, label) in (items.labels..).zip(&file.labels) {
            draft.add_label(joined.first(item), label.at + shift, label.turn, label.origin, names, losses);
        }
        let marks = lonely_marks(file, &pins[items.pins.clone()]);
        for (first, symbol) in items.sheet_pins.iter().zip(&file.sheets) {
            for (item, pin) in (*first..).zip(&symbol.pins) {
                if marks.contains(&pin.at) {
                    draft.open.insert(pin.at, joined.first(item));
                    continue;
                }
                draft.add_label(joined.first(item), pin.at + shift, pin.turn, pin.origin, names, losses);
            }
        }
        // Only one of several names at a place could be read, and they all say the same.
        let mut known = BTreeSet::new();
        draft.labels.retain(|label| known.insert(label.label.at));
        let pins_here = &pins[items.pins.clone()];
        for (owner, symbol) in items.symbols.clone().zip(&standing[items.symbols.clone()]) {
            let Role::Supply(text) = &symbol.role else { continue };
            let naming = pins_here.get(pins_here.partition_point(|pin| pin.owner < owner));
            let naming = naming.filter(|pin| pin.owner == owner && symbol.part.naming_pin().is_some());
            let net = naming.and_then(|pin| names.get(joined.first(pin.item)));
            draft.add_supply(owner, symbol, net.map_or_else(|| NetName::new(text), |net| net.name.clone()), losses);
        }
        for (index, pin) in items.pins.clone().zip(pins_here) {
            let is_shown =
                matches!(standing[pin.owner].role, Role::Unit { .. }) || draft.supplies.contains_key(&pin.owner);
            if is_shown && pin.pin.kind != PinKind::NotConnected {
                draft.pins.push(DraftPin { index, at: pin.at + shift, net: joined.first(pin.item) });
            }
        }
        draft
    }

    pub(super) fn net(&self, end: End) -> usize {
        match end {
            End::Wire(wire) => self.wires[wire].net,
            End::Label(label) => self.labels[label].net,
            End::Pin(pin) => self.pins[pin].net,
        }
    }

    /// A net without a name, or a bus, gets no label.
    pub(super) fn add_label(
        &mut self,
        net: usize,
        at: Point,
        turn: Turn,
        origin: Origin,
        names: &NetNames,
        losses: &mut Losses<'a>,
    ) {
        let Some(chosen) = names.get(net) else { return };
        let label = Label { id: LabelId::new(), net: chosen.name.clone(), at, turn };
        match check::label(&label) {
            Ok(()) => self.labels.push(DraftLabel { label, net, origin }),
            Err(reason) => losses.add(&self.file.name, &format!("names of nets: {reason}"), origin),
        }
    }

    fn add_supply(&mut self, owner: usize, symbol: &Standing<'a>, net: NetName, losses: &mut Losses<'a>) {
        let placed = symbol.placed;
        let supply = Supply {
            id: SupplyId::new(),
            symbol: symbol.part.id,
            net,
            at: placed.at + self.shift,
            turn: placed.turn,
            mirrored: placed.is_mirrored,
        };
        match check::supply(&supply) {
            Ok(()) => {
                self.supplies.insert(owner, supply);
            }
            Err(reason) => losses.add(&self.file.name, &format!("supply symbols: {reason}"), placed.origin),
        }
    }

    pub fn fill(&mut self, page: &mut Page) {
        page.wires = self.wires.drain(..).map(|wire| Arc::new(wire.wire)).collect();
        page.labels = self.labels.drain(..).map(|label| Arc::new(label.label)).collect();
        page.supplies = std::mem::take(&mut self.supplies).into_values().map(Arc::new).collect();
    }
}

/// The marks for something unused at which no wire, name or symbol ends.
fn lonely_marks(file: &SheetFile, pins: &[PlacedPin<'_>]) -> HashSet<Point> {
    let mut marks: HashSet<Point> = file.unused.iter().map(|mark| mark.at).collect();
    if !marks.is_empty() && !file.sheets.is_empty() {
        let ends = file.wires.iter().flat_map(|wire| [wire.from, wire.to]);
        let names = file.labels.iter().map(|label| label.at);
        for at in ends.chain(names).chain(pins.iter().map(|pin| pin.at)) {
            marks.remove(&at);
        }
    }
    marks
}
