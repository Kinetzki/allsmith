use std::collections::{BTreeMap, BTreeSet};

use allsmith_csv_table as csv;
use allsmith_electronics_model::Footprint;
use allsmith_electronics_state::{BoardState, CircuitState, FootprintOwner, PlacedFootprint};

use crate::{package::File, references::reading_order};

struct Part<'a> {
    reference: &'a str,
    value: &'a str,
    footprint: String,
    fields: Option<&'a BTreeMap<String, String>>,
}

/// The bill of materials with KiCad's columns and one row for each part, followed by the further fields of the
/// components.
///
/// Its parts are the components of the circuit, wherever they are, and what lies on the board without one.
pub fn file(board: &BoardState, circuit: Option<&CircuitState>) -> File {
    let mut parts = parts(board, circuit);
    parts.sort_by_cached_key(|part| reading_order(part.reference));
    let fields: BTreeSet<_> = parts.iter().filter_map(|part| part.fields).flat_map(BTreeMap::keys).collect();
    let usual = ["Refs", "Value", "Footprint", "Qty", "DNP"];
    let head: Vec<_> = usual.into_iter().chain(fields.iter().map(|field| field.as_str())).map(csv::text).collect();
    let rows = parts.iter().map(|part| {
        // Parts that are not fitted have no row, so the last column stays empty.
        let own = [part.reference, part.value, &part.footprint, "1", ""];
        let further = fields.iter().map(|field| part.fields.and_then(|own| own.get(*field)).map_or("", String::as_str));
        csv::row(&own.into_iter().chain(further).map(csv::text).collect::<Vec<_>>())
    });
    File { name: "bom.csv".to_owned(), content: [csv::row(&head)].into_iter().chain(rows).collect(), shows: None }
}

/// Only those that are fitted and belong in the bill.
fn parts<'a>(board: &'a BoardState, circuit: Option<&'a CircuitState>) -> Vec<Part<'a>> {
    let known = circuit.and_then(|circuit| circuit.footprints.as_ref());
    let components = circuit.iter().flat_map(|circuit| &circuit.circuit.components);
    let components = components.filter(|component| component.fitted && component.presence.in_bill).map(|component| {
        // Those on the board have the same one, but not all of them have to be there.
        let footprint = component.footprint.and_then(|id| known?.get(&id));
        Part {
            reference: &component.reference,
            value: &component.value,
            footprint: footprint.map(|own| footprint_name(own)).unwrap_or_default(),
            fields: Some(&component.fields),
        }
    });
    let is_without_component =
        |footprint: &&PlacedFootprint| circuit.is_none() || matches!(footprint.owner, FootprintOwner::Loose(_));
    let others = board.footprints.iter().map(AsRef::as_ref).filter(is_without_component);
    let others = others.filter(|footprint| footprint.is_fitted && footprint.presence.in_bill).map(|footprint| Part {
        reference: &footprint.reference,
        value: &footprint.value,
        footprint: footprint_name(&footprint.footprint),
        fields: None,
    });
    components.chain(others).collect()
}

/// With its library, as KiCad writes it.
fn footprint_name(own: &Footprint) -> String {
    own.source.as_ref().map_or_else(|| own.name.clone(), |source| format!("{}:{}", source.library, source.name))
}
