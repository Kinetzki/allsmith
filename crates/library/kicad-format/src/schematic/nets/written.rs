//! The names that stand on the sheets.

use std::rc::Rc;

use allsmith_electronics_model::PinKind;

use super::{
    members::Members,
    web::{PlacedPin, Web},
};
use crate::{
    net_names,
    schematic::{
        components::{Role, Standing},
        label::Reach,
        losses::{Losses, Origin},
        tree::{Tree, UNKNOWN_VARIABLES},
    },
};

/// What can give a net its name, the strongest last (`CONNECTION_SUBGRAPH::PRIORITY`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Strength {
    /// One that holds everywhere but not at this net, because another such name won there.
    Beaten,
    Plain(Kind),
    /// A supply symbol whose name holds on its sheet alone.
    LocalSupply,
    /// One of the nets of a bus gets its name from there, unless it has one that holds everywhere.
    OfBus(Kind),
    /// The same with a bus whose name holds everywhere.
    OfGlobalBus,
    /// A hidden supply pin of an ordinary symbol, which belongs to the net of its name.
    HiddenPin,
    Supply,
    Global,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    SheetPin,
    OutputSheetPin,
    Hierarchical,
    Local,
}

impl Strength {
    pub fn holds_everywhere(self) -> bool {
        self >= Self::OfGlobalBus
    }

    /// The name of a hierarchical label, which is meant for the sheet above.
    pub fn leads_upwards(self) -> bool {
        matches!(self, Self::Plain(Kind::Hierarchical) | Self::OfBus(Kind::Hierarchical))
    }

    /// The name at the pin of a sheet is meant for what is in that sheet.
    pub fn is_of_sheet_pin(self) -> bool {
        matches!(self, Self::Plain(kind) | Self::OfBus(kind) if kind <= Kind::OutputSheetPin)
    }
}

/// A name that stands at a net.
#[derive(Debug, Clone)]
pub(super) struct Name {
    /// Of what it stands at, in `Web::joined`.
    pub item: usize,
    pub sheet: usize,
    pub strength: Strength,
    pub text: Rc<str>,
    pub origin: Origin,
    /// Whether it can be read there. That of a single net of a bus cannot.
    pub is_shown: bool,
}

impl Name {
    /// Whether KiCad takes it for one that was made up after a pad, and prefers any other.
    pub fn is_like_a_pad(&self) -> bool {
        self.text.contains("-Pad")
    }
}

/// A name as it stands in the file. It can be that of a bus.
pub(super) struct Written {
    pub name: Name,
    pub bus: Option<Rc<Members>>,
    /// For a pin of a sheet, and for the labels that it leads to: the sheet that the labels stand on.
    pub way: Option<usize>,
    /// The first of everything that touches it.
    pub piece: usize,
}

/// All names on all sheets.
pub(super) fn written<'a>(
    web: &Web<'_>,
    tree: &Tree<'a>,
    standing: &[Standing<'a>],
    losses: &mut Losses<'a>,
) -> Vec<Written> {
    let mut written = Vec::new();
    for (index, (sheet, items)) in tree.sheets.iter().zip(&web.sheets).enumerate() {
        let mut add = |item: usize, strength: Strength, text: &str, origin: Origin, way: Option<usize>| {
            let text = net_name(text)?;
            let name = Name { item, sheet: index, strength, text, origin, is_shown: strength != Strength::HiddenPin };
            written.push(Written { name, bus: None, way, piece: 0 });
            Some(())
        };
        // Its variables are those of the sheet `on`.
        let mut add_label = |item: usize, strength: Strength, (on, text): (usize, &str), origin: Origin, way| {
            let shown = tree.expanded(on, text);
            if shown.is_open {
                losses.add(&sheet.file.name, UNKNOWN_VARIABLES, origin);
            }
            if add(item, strength, &shown.text, origin, way).is_none() {
                losses.add(&sheet.file.name, "names of nets without a letter", origin);
            }
        };
        for (item, label) in (items.labels..).zip(&sheet.file.labels) {
            let (strength, way) = match label.reach {
                Reach::Local => (Strength::Plain(Kind::Local), None),
                Reach::Hierarchical => (Strength::Plain(Kind::Hierarchical), Some(index)),
                Reach::Global => (Strength::Global, None),
            };
            add_label(item, strength, (index, &label.name), label.origin, way);
        }
        for ((symbol, first), child) in sheet.file.sheets.iter().zip(&items.sheet_pins).zip(&sheet.children) {
            for (item, pin) in (*first..).zip(&symbol.pins) {
                let kind = if pin.is_output { Kind::OutputSheetPin } else { Kind::SheetPin };
                let text = (child.unwrap_or(index), pin.name.as_str());
                add_label(item, Strength::Plain(kind), text, pin.origin, *child);
            }
        }
        for pin in &web.pins[items.pins.clone()] {
            let Some(symbol) = standing.get(pin.owner) else { continue };
            if let Some((strength, text)) = supply(pin, symbol) {
                add(pin.item, strength, text, symbol.placed.origin, None);
            }
        }
    }
    written
}

/// The net that a pin belongs to because of what it is, as `SCH_PIN::GetDefaultNetName` has it (A121).
fn supply<'p>(pin: &PlacedPin<'p>, symbol: &'p Standing<'_>) -> Option<(Strength, &'p str)> {
    if pin.pin.kind != PinKind::PowerInput {
        return None;
    }
    match &symbol.role {
        Role::Supply(text) if symbol.copy.is_local_supply => Some((Strength::LocalSupply, text)),
        Role::Supply(text) => Some((Strength::Supply, text)),
        Role::Unit { .. } => pin.pin.hidden.then_some((Strength::HiddenPin, &pin.pin.name)),
    }
}

/// None when nothing is left that can be read. KiCad passes over line breaks in names.
fn net_name(text: &str) -> Option<Rc<str>> {
    let name: String = net_names::shown(text).chars().filter(|letter| !letter.is_control()).collect();
    (!name.trim().is_empty()).then(|| name.into())
}
