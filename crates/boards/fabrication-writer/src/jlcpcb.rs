//! What JLCPCB asks for when it makes a board and solders its parts (D121, F111).

mod copper;
mod parts;
mod turns;

use std::collections::BTreeMap;

use allsmith_csv_table as csv;
use allsmith_electronics_model::{Angle, Bounds, CopperLayer, Layer, PadKind, Point, Side};
use allsmith_electronics_state::{BoardState, CircuitState, PlacedFootprint};

use crate::{
    FabricationError,
    holes::{self, Slots},
    layers,
    numbers::mm,
    package::{on_board, packed},
};
use parts::{Part, by_kind};

pub use copper::{JlcpcbCopper, Weight};
pub use parts::{JlcpcbKind, JlcpcbPart, jlcpcb_kinds};

/// JLCPCB takes no more references on one line.
const MOST_ON_A_LINE: usize = 200;
/// Without it, a spreadsheet shows `µ` and `Ω` as other letters.
const BYTE_ORDER_MARK: &str = "\u{FEFF}";

/// The files of one order, and what is left for the user to do.
#[derive(Debug, Clone, PartialEq)]
pub struct JlcpcbOrder {
    /// By name, for one folder.
    pub files: BTreeMap<String, Vec<u8>>,
    /// References of the parts that have to be chosen on JLCPCB's page, in the order in which people read them.
    pub without_number: Vec<String>,
    /// Those that the user buys and solders, in the same order. They are in neither list.
    pub by_hand: Vec<String>,
    pub copper: JlcpcbCopper,
}

/// Pictures and holes are those of `package`, and the state has to be settled for the same reason.
pub fn jlcpcb(board: &BoardState, circuit: Option<&CircuitState>) -> Result<JlcpcbOrder, FabricationError> {
    let on_board = on_board(board);
    let mut bare = layers::files(board, &on_board, ending)?;
    bare.extend(holes::files(&board.board, &on_board, Slots::Drilled));
    // Both lists name the same ones, so that none is in only one of them (A532).
    let (soldered, by_hand): (Vec<_>, Vec<_>) =
        parts::parts(&on_board, circuit).into_iter().partition(Part::is_soldered);
    let files = [
        ("gerbers.zip", packed(board, bare)?),
        ("bom.csv", parts_to_buy(&soldered).into_bytes()),
        ("cpl.csv", places(&soldered)?.into_bytes()),
    ];
    Ok(JlcpcbOrder {
        without_number: names(soldered.iter().filter(|part| part.number().is_none())),
        by_hand: names(&by_hand),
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

fn names<'p, 'a: 'p>(parts: impl IntoIterator<Item = &'p Part<'a>>) -> Vec<String> {
    parts.into_iter().map(|part| part.placed.reference.clone()).collect()
}

fn parts_to_buy(parts: &[Part]) -> String {
    let rows = by_kind(parts, MOST_ON_A_LINE).into_iter().map(|((value, package, number), parts)| {
        let references = names(parts).join(",");
        csv::row(&[value, &references, package, number.unwrap_or_default()].map(csv::text))
    });
    table(["Comment", "Designator", "Footprint", "LCSC Part #"], rows)
}

fn places(parts: &[Part]) -> Result<String, FabricationError> {
    let rows = parts.iter().map(|part| {
        let placed = part.placed;
        let at = middle(placed);
        // From below, an angle runs the other way.
        let (layer, angle) = match placed.side {
            Side::Front => ("Top", placed.angle),
            Side::Back => ("Bottom", Angle::from_degrees(180) - placed.angle),
        };
        let angle = (angle + part.turn()?).degrees();
        Ok(csv::row(&[csv::text(&placed.reference), mm(at.x), mm(at.y), layer.to_owned(), format!("{angle:.6}")]))
    });
    let rows: Vec<_> = rows.collect::<Result<_, FabricationError>>()?;
    Ok(table(["Designator", "Mid X", "Mid Y", "Layer", "Rotation"], rows))
}

/// JLCPCB puts the middle of the box around the pads there, wherever the origin of the footprint is (F111).
fn middle(placed: &PlacedFootprint) -> Point {
    let pads = placed.footprint.pads.iter().filter(|pad| pad.kind != PadKind::Hole);
    let around = pads.filter_map(|pad| Bounds::around(&pad.patches())).reduce(Bounds::and);
    placed.frame().point(around.map_or(Point::ORIGIN, |bounds| bounds.center()))
}

fn table<const N: usize>(head: [&str; N], rows: impl IntoIterator<Item = String>) -> String {
    let head = csv::row(&head.map(str::to_owned));
    [BYTE_ORDER_MARK.to_owned(), head].into_iter().chain(rows).collect()
}
