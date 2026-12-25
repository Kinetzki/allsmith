//! Areas of a footprint where something must not lie.

use allsmith_electronics_model::{Forbidden, Keepout, LayerSet, Shape};

use super::EDITOR;
use crate::{
    KicadError,
    geometry::{Places, closed},
    kinds::{ALLOWED, NOT_ALLOWED, bans},
    left_out::LeftOuts,
    reader::{List, shortened},
};

/// None for every other kind of area, which is noted, and for one that forbids nothing.
pub(super) fn read(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<Option<Keepout>, KicadError> {
    let mut layers = LayerSet::default();
    let mut forbids = None;
    let mut outline = None;
    let mut other_kind = "copper areas";
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "layer" | "layers" => layers = item.layers(left_out)?,
            "keepout" => forbids = Some(read_forbidden(&mut item, left_out)?),
            "polygon" if outline.is_some() => left_out.add("holes in areas", &item),
            "polygon" => outline = Some(read_outline(&mut item, left_out)?),
            "placement" => {
                if is_enabled(&mut item)? {
                    other_kind = "placement areas";
                }
            }
            "attr" => {
                if item.next_list()?.is_some_and(|kind| kind.name() == "teardrop") {
                    other_kind = "teardrops";
                }
            }
            "name" => {
                if !item.text()?.is_empty() {
                    left_out.add("names of areas", &item);
                }
            }
            "net"
            | "net_name"
            | "uuid"
            | "tstamp"
            | "locked"
            | "hatch"
            | "priority"
            | "connect_pads"
            | "min_thickness"
            | "filled_areas_thickness"
            | "fill"
            | "filled_polygon"
            | "fill_segments"
            | "property" => {}
            _ => left_out.add_unknown(&item),
        }
    }
    let Some(forbids) = forbids.filter(|_| other_kind != "placement areas") else {
        left_out.add(other_kind, list);
        return Ok(None);
    };
    match outline.flatten() {
        Some(Shape::Polygon { points }) if forbids != Forbidden::default() => {
            Ok(Some(Keepout { layers, outline: points, forbids }))
        }
        _ => Ok(None),
    }
}

fn read_outline(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<Option<Shape>, KicadError> {
    let mut places = Places::default();
    while let Some(mut item) = list.next_list()? {
        if !places.takes(&mut item, EDITOR)? {
            left_out.add_unknown(&item);
        }
    }
    Ok(closed(places.into_points()))
}

pub(crate) fn read_forbidden(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<Forbidden, KicadError> {
    let mut forbids = Forbidden::default();
    while let Some(mut item) = list.next_list()? {
        let Some((_, is_forbidden)) = bans(&mut forbids).into_iter().find(|(name, _)| *name == item.name()) else {
            left_out.add_unknown(&item);
            continue;
        };
        let word = item.word()?;
        *is_forbidden = match word.raw() {
            NOT_ALLOWED => true,
            ALLOWED => false,
            other => return Err(item.error_at(word, format!("`{}` is neither allowed nor not", shortened(other)))),
        };
    }
    Ok(forbids)
}

pub(crate) fn is_enabled(list: &mut List<'_, '_>) -> Result<bool, KicadError> {
    while let Some(mut item) = list.next_list()? {
        if item.name() == "enabled" {
            return item.yes();
        }
    }
    Ok(false)
}
