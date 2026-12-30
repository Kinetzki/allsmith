//! Vias under a pad, which lead its heat to the other layers (A788).

use allsmith_electronics_model::{Layer, Length, Minimums, Point};
use allsmith_electronics_state::{BoardItem, BoardState, PlacedPad};

use crate::{
    Outcome, Remark, ToolError,
    geometry::is_disc_on,
    part::called,
    settled::Settled,
    vias::{Places, Tally, ViaSize},
};

const USUAL: Length = Length::from_um(1_000);
const HOLE: Length = Length::from_um(300);
const DIAMETER: Length = Length::from_um(500);

pub fn heat_vias(board: Settled, name: &str, spacing: Option<Length>) -> Result<Outcome, ToolError> {
    let state = board.state;
    let pad = pad_called(state, name)?;
    let Some(net) = pad.net else { return Err(ToolError::invalid("pad", "has no net")) };
    let layers: Vec<_> = pad.layers.iter().filter_map(Layer::copper).collect();
    if layers.is_empty() || pad.copper.is_empty() {
        return Err(ToolError::invalid("pad", "has no copper"));
    }
    let minimum = &state.board.rules.minimum;
    let size = size(minimum);
    let places = Places::new(board, net, size)?;
    let spacing = size.spacing(minimum, spacing, USUAL)?;
    let points = points(&pad, size.diameter.nm() / 2, spacing);
    if points.is_empty() {
        let reason = format!("is too small for a via of {} mm", size.diameter.mm());
        return Err(ToolError::invalid("pad", reason));
    }
    let wanted: Vec<_> = points.into_iter().map(|at| places.via(at)).collect();
    let (mut vias, mut left_out) = (Vec::new(), Tally::default());
    for (via, fault) in wanted.iter().zip(places.faults(&wanted)) {
        match fault {
            Some(fault) => left_out.add(fault, 1),
            None => vias.push(via.clone()),
        }
    }
    let vias = places.harmless(vias, &mut left_out)?;
    let mut outcome = places.laid(&vias, left_out);
    if !vias.is_empty() {
        let label = label(state, &pad);
        let reason = format!("draw solder away from {label}, unless the manufacturer fills them");
        outcome.to_check.push(Remark::on(&[pad.item], "vias in a pad", reason));
        if !vias.iter().any(|via| places.is_covered_beyond(&layers, via.at)) {
            let reason = format!("has no copper area of {net} on another layer, so the vias lead its heat nowhere");
            outcome.to_check.push(Remark::on(&[pad.item], label, reason));
        }
    }
    Ok(outcome)
}

fn size(minimum: &Minimums) -> ViaSize {
    let hole = HOLE.max(minimum.hole);
    let diameter = DIAMETER.max(minimum.via_diameter).max(hole + minimum.ring + minimum.ring);
    ViaSize { diameter, hole }
}

/// By the name of its item or, such as `U1.9`, by component and number. Of several with one number it is the largest.
fn pad_called<'a>(state: &'a BoardState, name: &str) -> Result<PlacedPad<'a>, ToolError> {
    let missing = || ToolError::NotThere { what: "pad", name: name.to_owned() };
    let (placed, pad) = if let Ok(BoardItem::Pad { owner, index }) = name.parse() {
        let placed = state.footprint(owner).ok_or_else(missing)?;
        (&**placed, placed.pad(index).ok_or_else(missing)?)
    } else {
        let unnamed = || ToolError::invalid("pad", "has to be named by its component and number, such as U1.9");
        let (reference, number) = name.rsplit_once('.').ok_or_else(unnamed)?;
        let placed = called(state, reference)?;
        let pads = placed.pads().filter(|pad| pad.pad.number == number);
        (placed, pads.max_by_key(surface).ok_or_else(missing)?)
    };
    if placed.is_placed { Ok(pad) } else { Err(ToolError::invalid("pad", "belongs to a component without a place")) }
}

/// In square micrometres, of the box around it.
fn surface(pad: &PlacedPad) -> i64 {
    let size = pad.pad.shape.size();
    (size.width.nm() / 1000) * (size.height.nm() / 1000)
}

fn label(state: &BoardState, pad: &PlacedPad) -> String {
    let placed = pad.item.owner().and_then(|owner| state.footprint(owner));
    let reference = placed.map(|placed| placed.reference.as_str()).filter(|reference| !reference.is_empty());
    match (reference, pad.pad.number.as_str()) {
        (Some(reference), "") => format!("a pad of {reference}"),
        (Some(reference), number) => format!("{reference}.{number}"),
        (None, _) => "the pad".to_owned(),
    }
}

/// Equal rows that are turned with the pad and lie in its middle, with as many vias as fit wholly on it.
fn points(pad: &PlacedPad, radius: i64, spacing: i64) -> Vec<Point> {
    let along = pad.angle.direction();
    let axes = [along, [-along[1], along[0]]];
    let on = |axis: [f64; 2], point: Point| point.x as f64 * axis[0] + point.y as f64 * axis[1];
    let [across, up] = axes.map(|axis| {
        let ends = pad.copper.iter().flat_map(|patch| {
            let (middles, radius) = (patch.core.iter().map(|point| on(axis, *point)), patch.radius as f64);
            middles.flat_map(move |middle| [middle - radius, middle + radius]).collect::<Vec<_>>()
        });
        ends.fold([f64::INFINITY, f64::NEG_INFINITY], |[least, most], end| [least.min(end), most.max(end)])
    });
    let spacing = spacing as f64;
    // With a via in the middle, or with the middle between two of them.
    let shifts = [[0.0, 0.0], [0.5, 0.0], [0.0, 0.5], [0.5, 0.5]];
    let laid = shifts.map(|[x, y]| {
        let rows = steps(up, radius as f64, spacing, y);
        let place = |up: f64, across: f64| {
            let [x, y] = [0, 1].map(|index| (axes[0][index] * across + axes[1][index] * up).round() as i64);
            Point::nm(x, y)
        };
        let points = rows
            .into_iter()
            .rev()
            .flat_map(|row| steps(across, radius as f64, spacing, x).into_iter().map(move |column| place(row, column)));
        points.filter(|at| is_disc_on(&pad.copper, *at, radius)).collect::<Vec<_>>()
    });
    let most = laid.iter().map(Vec::len).max().unwrap_or(0);
    laid.into_iter().find(|points| points.len() == most).unwrap_or_default()
}

/// Places between two ends, as far from the middle as `shift` of a step and any number of whole ones.
fn steps([from, to]: [f64; 2], radius: f64, spacing: f64, shift: f64) -> Vec<f64> {
    let (middle, half) = (f64::midpoint(from, to), (to - from) / 2.0 - radius);
    // Half a step less than nothing still fits when the via is exactly as wide as the pad.
    let most = ((half + 1.0) / spacing - shift).floor() as i64;
    let first = -((half + 1.0) / spacing + shift).floor() as i64;
    (first..=most).map(|step| middle + (step as f64 + shift) * spacing).collect()
}
