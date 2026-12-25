//! Vias.

use allsmith_electronics_model::{CopperLayer, Layer, LayerSet, Length, Point, Via, ViaId};

use super::common::{Common, LOCKS};
use crate::{KicadError, footprint::pad, left_out::LeftOuts, reader::List};

/// On which of its layers a via has no ring because nothing is joined to it there.
#[derive(Default)]
struct Rings {
    is_unused_removed: bool,
    is_end_kept: bool,
}

pub fn read(list: &mut List<'_, '_>, common: &mut Common) -> Result<Via, KicadError> {
    let Common { setup, copper_layers, nets, left_out, .. } = common;
    let mut via = Via {
        id: ViaId::new(),
        net: None,
        at: Point::ORIGIN,
        diameter: Length::ZERO,
        hole: Length::ZERO,
        from: CopperLayer::FRONT,
        to: CopperLayer::BACK,
    };
    let mut is_through = true;
    let mut layers = LayerSet::default();
    let mut rings = Rings::default();
    let mut closing = setup.closing;
    while let Some(mut item) = list.next_list()? {
        if closing.takes(&mut item, &setup.closing)? {
            continue;
        }
        match item.name() {
            "at" => via.at = item.sheet_point()?,
            "size" => via.diameter = via.diameter.max(item.sheet_length()?),
            "drill" => via.hole = item.sheet_length()?,
            "layers" => layers = item.layers(left_out)?,
            "net" => via.net = nets.read(&mut item)?,
            "blind" | "buried" => is_through = false,
            "micro" => {
                is_through = false;
                left_out.add("marks for microvias", &item);
            }
            "padstack" => {
                via.diameter = via.diameter.max(largest(&mut item, left_out)?);
                left_out.add("vias that differ from layer to layer", &item);
            }
            "remove_unused_layers" => rings.is_unused_removed |= item.yes()?,
            "keep_end_layers" => rings.is_end_kept |= item.yes()?,
            "start_end_only" => {
                if item.yes()? {
                    rings = Rings { is_unused_removed: true, is_end_kept: true };
                }
            }
            "teardrops" => pad::note_teardrops(&mut item, left_out)?,
            "backdrill" | "tertiary_drill" => left_out.add("holes drilled a second time", &item),
            "front_post_machining" | "back_post_machining" => left_out.add("countersunk holes", &item),
            "free" => left_out.add_if_set("marks for vias that keep their net", &mut item)?,
            "locked" => left_out.add_if_set(LOCKS, &mut item)?,
            "uuid" | "tstamp" | "status" | "zone_layer_connections" => {}
            _ => left_out.add_unknown(&item),
        }
    }
    if !is_through {
        // They come in the order through the board, however the file names them.
        let mut copper = layers.iter().filter_map(Layer::copper);
        via.from = copper.next().unwrap_or(via.from);
        via.to = copper.last().unwrap_or(via.from);
    }
    let has_inner_rings = CopperLayer::stack(*copper_layers).filter(|layer| via.reaches(*layer)).count() > 2;
    if rings.is_unused_removed && (has_inner_rings || !rings.is_end_kept) {
        left_out.add("via rings left out on unused layers", list);
    }
    closing.note(&setup.closing, "single vias", list, left_out);
    Ok(via)
}

/// `(mode custom) (layer "In1.Cu" (size 0.4)) ...`
fn largest(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<Length, KicadError> {
    let mut largest = Length::ZERO;
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "mode" => {}
            "layer" => {
                item.word()?;
                while let Some(mut property) = item.next_list()? {
                    match property.name() {
                        "size" => largest = largest.max(property.sheet_length()?),
                        _ => left_out.add_unknown(&property),
                    }
                }
            }
            _ => left_out.add_unknown(&item),
        }
    }
    Ok(largest)
}
