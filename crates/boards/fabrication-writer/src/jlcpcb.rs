//! What JLCPCB asks for when it makes a board and solders its parts (D121, F111).

mod copper;
mod turns;

use std::collections::BTreeMap;

use allsmith_csv_table as csv;
use allsmith_electronics_model::{Angle, Bounds, CopperLayer, Layer, PadKind, Point, Side};
use allsmith_electronics_state::{BoardState, CircuitState, FootprintOwner, PlacedFootprint};

use crate::{
    FabricationError,
    holes::{self, Slots},
    layers,
    numbers::mm,
    package::{on_board, packed},
    references::reading_order,
};

pub use copper::{JlcpcbCopper, Weight};

/// JLCPCB takes no more references on one line.
const MOST_ON_A_LINE: usize = 200;
/// Without it, a spreadsheet shows `µ` and `Ω` as other letters.
const BYTE_ORDER_MARK: &str = "\u{FEFF}";
/// The field of a component that replaces the usual turn of its package (A534).
const TURN_FIELD: &str = "JLCPCB turn";

type Fields = BTreeMap<String, String>;

/// The files of one order, and the components whose part has to be chosen by hand.
#[derive(Debug, Clone, PartialEq)]
pub struct JlcpcbOrder {
    /// By name, for one folder.
    pub files: BTreeMap<String, Vec<u8>>,
    /// References in the order in which people read them.
    pub without_number: Vec<String>,
    pub copper: JlcpcbCopper,
}

/// A component that JLCPCB solders.
struct Part<'a> {
    placed: &'a PlacedFootprint,
    package: &'a str,
    /// Under which JLCPCB sells it.
    number: Option<&'a str>,
    /// Brings JLCPCB's drawing of the part onto the footprint.
    turn: Angle,
}

/// Pictures and holes are those of `package`, and the state has to be settled for the same reason.
pub fn jlcpcb(board: &BoardState, circuit: Option<&CircuitState>) -> Result<JlcpcbOrder, FabricationError> {
    let on_board = on_board(board);
    let mut bare = layers::files(board, &on_board, ending)?;
    bare.extend(holes::files(&board.board, &on_board, Slots::Drilled));
    let parts = parts(&on_board, circuit)?;
    let files = [
        ("gerbers.zip", packed(board, bare)?),
        ("bom.csv", parts_to_buy(&parts).into_bytes()),
        ("cpl.csv", places(&parts).into_bytes()),
    ];
    let without_number = parts.iter().filter(|part| part.number.is_none()).map(|part| part.placed.reference.clone());
    Ok(JlcpcbOrder {
        without_number: without_number.collect(),
        files: files.into_iter().map(|(name, content)| (name.to_owned(), content)).collect(),
        copper: JlcpcbCopper::of(&board.board),
    })
}

/// By which JLCPCB knows the layers, the usual ones of KiCad.
fn ending(layer: Layer) -> String {
    let ending = match layer {
        Layer::Copper(CopperLayer::FRONT) => "gtl",
        Layer::Copper(CopperLayer::BACK) => "gbl",
        Layer::Copper(inner) => return inner.to_string().replace("In", "g").replace(".Cu", ""),
        Layer::Mask(Side::Front) => "gts",
        Layer::Mask(Side::Back) => "gbs",
        Layer::Paste(Side::Front) => "gtp",
        Layer::Paste(Side::Back) => "gbp",
        Layer::Print(Side::Front) => "gto",
        Layer::Print(Side::Back) => "gbo",
        Layer::Edge => "gm1",
        _ => "gbr",
    };
    ending.to_owned()
}

/// Both lists name the same ones, so that none is in only one of them (A532).
fn parts<'a>(
    on_board: &[&'a PlacedFootprint],
    circuit: Option<&'a CircuitState>,
) -> Result<Vec<Part<'a>>, FabricationError> {
    let components = circuit.iter().flat_map(|circuit| &circuit.circuit.components);
    let fields: BTreeMap<_, &Fields> = components.map(|component| (component.id, &component.fields)).collect();
    let mut soldered: Vec<_> = on_board.iter().copied().filter(|placed| is_soldered(placed)).collect();
    soldered.sort_by_cached_key(|placed| reading_order(&placed.reference));
    let parts = soldered.into_iter().map(|placed| {
        let own = &placed.footprint;
        let package = own.source.as_ref().map_or(&own.name, |source| &source.name);
        let fields = match placed.owner {
            FootprintOwner::Component(id) => fields.get(&id).copied(),
            FootprintOwner::Loose(_) => None,
        };
        let turn = match fields.and_then(written_turn) {
            None => turns::usual(package),
            Some(written) => turns::read(written).ok_or_else(|| FabricationError::NotATurn {
                reference: placed.reference.clone(),
                written: written.to_owned(),
            })?,
        };
        Ok(Part { placed, package, number: fields.and_then(order_number), turn })
    });
    parts.collect()
}

/// KiCad calls `REF**` what nobody has given a name, such as a logo.
fn is_soldered(placed: &PlacedFootprint) -> bool {
    let has_name = !placed.reference.is_empty() && !placed.reference.contains("**");
    placed.is_fitted && placed.presence.in_bill && placed.presence.in_placement && has_name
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

fn parts_to_buy(parts: &[Part]) -> String {
    let mut kinds: BTreeMap<_, Vec<&str>> = BTreeMap::new();
    for Part { placed, package, number, .. } in parts {
        kinds.entry((placed.value.as_str(), *package, *number)).or_default().push(&placed.reference);
    }
    let mut lines: Vec<_> = kinds
        .iter()
        .flat_map(|(kind, references)| references.chunks(MOST_ON_A_LINE).map(move |some| (kind, some.join(","))))
        .collect();
    lines.sort_by_cached_key(|(_, references)| reading_order(references));
    let rows = lines.into_iter().map(|((value, package, number), references)| {
        csv::row(&[*value, &references, *package, number.unwrap_or_default()].map(csv::text))
    });
    table(["Comment", "Designator", "Footprint", "LCSC Part #"], rows)
}

fn places(parts: &[Part]) -> String {
    let rows = parts.iter().map(|Part { placed, turn, .. }| {
        let at = middle(placed);
        // From below, an angle runs the other way.
        let (layer, angle) = match placed.side {
            Side::Front => ("Top", placed.angle),
            Side::Back => ("Bottom", Angle::from_degrees(180) - placed.angle),
        };
        let angle = (angle + *turn).degrees();
        csv::row(&[csv::text(&placed.reference), mm(at.x), mm(at.y), layer.to_owned(), format!("{angle:.6}")])
    });
    table(["Designator", "Mid X", "Mid Y", "Layer", "Rotation"], rows)
}

/// JLCPCB puts the middle of the box around the pads there, wherever the origin of the footprint is (F111).
fn middle(placed: &PlacedFootprint) -> Point {
    let pads = placed.footprint.pads.iter().filter(|pad| pad.kind != PadKind::Hole);
    let around = pads.filter_map(|pad| Bounds::around(&pad.patches())).reduce(Bounds::and);
    placed.frame().point(around.map_or(Point::ORIGIN, |bounds| bounds.center()))
}

fn table<const N: usize>(head: [&str; N], rows: impl Iterator<Item = String>) -> String {
    let head = csv::row(&head.map(str::to_owned));
    [BYTE_ORDER_MARK.to_owned(), head].into_iter().chain(rows).collect()
}
