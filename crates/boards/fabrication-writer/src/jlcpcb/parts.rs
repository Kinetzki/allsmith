//! Which parts JLCPCB can solder, and what it has to know about each of them.

use std::collections::BTreeMap;

use allsmith_electronics_model::Angle;
use allsmith_electronics_state::{BoardState, CircuitState, FootprintOwner, PlacedFootprint};
use serde::Serialize;
use ts_rs::TS;

use super::turns;
use crate::{FabricationError, package::on_board, references::reading_order};

/// The field of a component that replaces the usual turn of its package (A534).
const TURN_FIELD: &str = "JLCPCB turn";

type Fields = BTreeMap<String, String>;

/// Parts that JLCPCB buys as the same thing (A545).
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct JlcpcbKind {
    pub value: String,
    /// The name of the footprint.
    pub package: String,
    /// JLCPCB's order number, if the components name one.
    pub number: Option<String>,
    /// In the order in which people read their references.
    pub parts: Vec<JlcpcbPart>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct JlcpcbPart {
    /// As in a scene, such as `component:<uuid>`.
    pub item: String,
    pub reference: String,
    /// Whether JLCPCB does it, because it is in the placement list. The others are for the user.
    pub is_soldered: bool,
}

/// A part that JLCPCB can solder.
pub struct Part<'a> {
    pub placed: &'a PlacedFootprint,
    /// The name of its footprint.
    package: &'a str,
    fields: Option<&'a Fields>,
}

/// Value, footprint and order number.
type Kind<'a> = (&'a str, &'a str, Option<&'a str>);

impl<'a> Part<'a> {
    pub fn is_soldered(&self) -> bool {
        self.placed.presence.in_placement
    }

    /// Under which JLCPCB sells it.
    pub fn number(&self) -> Option<&'a str> {
        self.fields.and_then(order_number)
    }

    /// Brings JLCPCB's drawing of the part onto the footprint.
    pub fn turn(&self) -> Result<Angle, FabricationError> {
        let Some(written) = self.fields.and_then(written_turn) else {
            return Ok(turns::usual(self.package));
        };
        turns::read(written).ok_or_else(|| FabricationError::NotATurn {
            reference: self.placed.reference.clone(),
            written: written.to_owned(),
        })
    }

    fn kind(&self) -> Kind<'a> {
        (&self.placed.value, self.package, self.number())
    }
}

/// All that JLCPCB can solder on a board, whether it does or not, by kind as in `bom.csv`.
pub fn jlcpcb_kinds(board: &BoardState, circuit: Option<&CircuitState>) -> Vec<JlcpcbKind> {
    let parts = parts(&on_board(board), circuit);
    let kinds = by_kind(&parts, usize::MAX).into_iter().map(|((value, package, number), parts)| JlcpcbKind {
        value: value.to_owned(),
        package: package.to_owned(),
        number: number.map(str::to_owned),
        parts: parts.into_iter().map(described).collect(),
    });
    kinds.collect()
}

fn described(part: &Part) -> JlcpcbPart {
    JlcpcbPart {
        item: part.placed.owner.to_string(),
        reference: part.placed.reference.clone(),
        is_soldered: part.is_soldered(),
    }
}

/// In the order in which people read their references.
pub fn parts<'a>(on_board: &[&'a PlacedFootprint], circuit: Option<&'a CircuitState>) -> Vec<Part<'a>> {
    let components = circuit.iter().flat_map(|circuit| &circuit.circuit.components);
    let fields: BTreeMap<_, &Fields> = components.map(|component| (component.id, &component.fields)).collect();
    let mut found: Vec<_> = on_board.iter().copied().filter(|placed| can_be_soldered(placed)).collect();
    found.sort_by_cached_key(|placed| reading_order(&placed.reference));
    let parts = found.into_iter().map(|placed| {
        let own = &placed.footprint;
        let fields = match placed.owner {
            FootprintOwner::Component(id) => fields.get(&id).copied(),
            FootprintOwner::Loose(_) => None,
        };
        Part { placed, package: own.source.as_ref().map_or(&own.name, |source| &source.name), fields }
    });
    parts.collect()
}

/// KiCad calls `REF**` what nobody has given a name, such as a logo.
fn can_be_soldered(placed: &PlacedFootprint) -> bool {
    let has_name = !placed.reference.is_empty() && !placed.reference.contains("**");
    placed.is_fitted && placed.presence.in_bill && has_name
}

/// Those of one kind together, but not more than `most`, in the order of their first references.
pub fn by_kind<'p, 'a>(parts: &'p [Part<'a>], most: usize) -> Vec<(Kind<'a>, Vec<&'p Part<'a>>)> {
    let mut kinds: BTreeMap<Kind, Vec<&Part>> = BTreeMap::new();
    for part in parts {
        kinds.entry(part.kind()).or_default().push(part);
    }
    let mut lines = Vec::new();
    for (kind, parts) in kinds {
        lines.extend(parts.chunks(most).map(|some| (kind, some.to_vec())));
    }
    lines.sort_by_cached_key(|(_, parts)| reading_order(&parts[0].placed.reference));
    lines
}

/// JLCPCB sells the parts of LCSC, so people write the number under either name.
fn order_number(fields: &Fields) -> Option<&str> {
    let is_number = |text: &&str| {
        let digits = text.strip_prefix('C').unwrap_or_default();
        !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit())
    };
    ["lcsc", "jlc"].into_iter().find_map(|shop| {
        let named = fields.iter().filter(|(name, _)| name.trim().to_lowercase().starts_with(shop));
        named.map(|(_, value)| value.trim()).find(is_number)
    })
}

/// An empty field says nothing.
fn written_turn(fields: &Fields) -> Option<&str> {
    let (_, written) = fields.iter().find(|(name, _)| name.trim().eq_ignore_ascii_case(TURN_FIELD))?;
    Some(written.trim()).filter(|written| !written.is_empty())
}
