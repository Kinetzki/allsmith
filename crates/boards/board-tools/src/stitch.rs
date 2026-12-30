//! Rows of vias that join the copper areas of a net (A786).

use std::sync::Arc;

use allsmith_copper_geometry::RegionMap;
use allsmith_electronics_model::{Bounds, Length, NetName, Point, Region, Via};
use allsmith_electronics_state::{BoardItem, BoardState, FilledArea};

use crate::{
    Outcome, ToolError,
    settled::Settled,
    vias::{Fault, MOST, Places, Tally, ViaSize},
};

/// 2 mm would be 250,000 holes on a square metre, and JLCPCB charges extra from 150,000 on.
const USUAL: Length = Length::from_um(3_000);
/// Half a metre by half a metre has as many, 2 mm apart.
const MOST_PLACES: i64 = 62_500;

/// `area` names the one that the vias are to stay in.
pub fn stitch(
    board: Settled,
    net: &NetName,
    area: Option<&str>,
    spacing: Option<Length>,
) -> Result<Outcome, ToolError> {
    let state = board.state;
    let rules = &state.board.rules;
    let size = ViaSize::from(rules.class_of(Some(net)));
    let places = Places::new(board, net, size)?;
    places.check_layers()?;
    let spacing = size.spacing(&rules.minimum, spacing, USUAL.max(size.diameter + size.diameter))?;
    let chosen = areas(state, net, area)?;
    let regions = || chosen.iter().flat_map(|filled| filled.pieces.iter().chain(&filled.islands));
    let Some(around) = Bounds::of(regions().flat_map(|region| region.outline.iter().copied())) else {
        return Err(ToolError::invalid("area", "has no copper"));
    };
    let maps: Vec<_> = regions().map(|region: &Region| RegionMap::new(std::slice::from_ref(region))).collect();
    let is_within = |at| area.is_none() || maps.iter().any(|map| map.at(at).is_some());

    let mut left_out = Tally::default();
    let mut wanted = Vec::new();
    for at in lattice(around, spacing)?.filter(|at| is_within(*at) && places.is_covered(*at)) {
        if places.holes_within(at, spacing).next().is_some() {
            left_out.add(Fault::HasOne, 1);
        } else if places.is_at_pad(at) {
            left_out.add(Fault::InPad, 1);
        } else {
            wanted.push(places.via(at));
        }
    }
    let vias = allowed(&places, &wanted, &mut left_out);
    let vias = places.harmless(vias, &mut left_out)?;
    Ok(places.laid(&vias, left_out))
}

/// As many of them as may be added at once.
fn allowed(places: &Places, wanted: &[Arc<Via>], left_out: &mut Tally) -> Vec<Arc<Via>> {
    let mut vias = Vec::new();
    for some in wanted.chunks(MOST) {
        if vias.len() == MOST {
            left_out.add(Fault::TooMany, some.len());
            continue;
        }
        for (via, fault) in some.iter().zip(places.faults(some)) {
            match fault {
                Some(fault) => left_out.add(fault, 1),
                None if vias.len() == MOST => left_out.add(Fault::TooMany, 1),
                None => vias.push(Arc::clone(via)),
            }
        }
    }
    vias
}

/// The filled areas of the net, or those of the area with this name.
fn areas<'a>(state: &'a BoardState, net: &NetName, name: Option<&str>) -> Result<Vec<&'a FilledArea>, ToolError> {
    let of_net = state.areas.iter().map(AsRef::as_ref).filter(|filled| filled.net.as_ref() == Some(net));
    let Some(name) = name else { return Ok(of_net.collect()) };
    let missing = || ToolError::NotThere { what: "area", name: name.to_owned() };
    let Ok(BoardItem::Area(id)) = name.parse() else { return Err(missing()) };
    if !state.board.areas.iter().any(|area| area.id == id) {
        return Err(missing());
    }
    let chosen: Vec<_> = of_net.filter(|filled| filled.area == id).collect();
    if chosen.is_empty() { Err(ToolError::invalid("area", format!("is no copper area of {net}"))) } else { Ok(chosen) }
}

/// Points in equal rows around the middle, from the top left on.
fn lattice(around: Bounds, spacing: i64) -> Result<impl Iterator<Item = Point>, ToolError> {
    let middle = around.center();
    let steps =
        |from: i64, to: i64, middle: i64| (from - middle).div_euclid(spacing)..=(to - middle).div_euclid(spacing);
    let across = steps(around.min.x, around.max.x, middle.x);
    let down = steps(around.min.y, around.max.y, middle.y);
    let count = |steps: &std::ops::RangeInclusive<i64>| steps.end() - steps.start() + 1;
    if count(&across).saturating_mul(count(&down)) > MOST_PLACES {
        let reason = "is too small for an area of this size: there would be more than 62,500 places";
        return Err(ToolError::invalid("spacing", reason));
    }
    let row = move |y: i64| across.clone().map(move |x| middle + Point::nm(x * spacing, y * spacing));
    Ok(down.rev().flat_map(row))
}
