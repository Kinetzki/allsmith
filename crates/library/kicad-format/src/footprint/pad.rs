//! Pads of footprints.

use allsmith_electronics_model::{
    Angle, Frame, LayerSet, Length, Pad, PadKind, PadRules, Point, Ratio, Size, limits::MAX_DISTANCE,
};

use super::{EDITOR, pad_rules, pad_shape::Outline};
use crate::{
    KicadError,
    kinds::Kind,
    left_out::LeftOuts,
    reader::{List, shortened},
};

/// What KiCad makes of a hole without a size.
const SMALLEST_HOLE: Size = Size::square(Length::from_nm(1));

/// `on_net` gets the net, which only a pad on a board has.
pub(super) fn read(
    list: &mut List<'_, '_>,
    format: u32,
    turned_by: Angle,
    left_out: &mut LeftOuts,
    on_net: &mut dyn FnMut(&mut List<'_, '_>) -> Result<(), KicadError>,
) -> Result<Pad, KicadError> {
    let number = list.text()?.into_owned();
    let kind = read_kind(list)?;
    let mut outline = Outline::read(list)?;
    let mut rules = PadRules::default();
    let mut layers = LayerSet::default();
    let (mut at, mut angle) = (Point::ORIGIN, Angle::ZERO);
    let (mut hole, mut offset) = (Size::default(), Point::ORIGIN);
    let mut spoke_angle = None;
    while let Some(mut item) = list.next_list()? {
        if outline.takes(&mut item, left_out)? || takes_rule(&mut rules, &mut item, format)? {
            continue;
        }
        match item.name() {
            "at" => (at, angle) = (item.point(EDITOR)?, item.angle()? - turned_by),
            "drill" => (hole, offset) = read_drill(&mut item, left_out)?,
            "layers" => layers = item.layers(left_out)?,
            "thermal_bridge_angle" => spoke_angle = Some(item.angle()?),
            "net" => on_net(&mut item)?,
            _ => note(&mut item, left_out)?,
        }
    }
    if spoke_angle.is_some_and(|angle| angle != outline.usual_spoke_angle()) {
        left_out.add("angles of thermal spokes", list);
    }
    let shape = outline.shape(list, left_out)?;
    let has_hole = matches!(kind, PadKind::Through | PadKind::Hole);
    if has_hole && hole.smaller() <= Length::ZERO {
        left_out.add("holes without a size", list);
        hole = SMALLEST_HOLE;
    }
    if !has_hole {
        at = Frame::new(at, angle).point(offset);
        offset = Point::ORIGIN;
    }
    if kind == PadKind::Through {
        // KiCad does the same when a footprint comes onto a board.
        layers = layers.and(LayerSet::ALL_COPPER);
    }
    let has_copper = layers.iter().any(|layer| layer.copper().is_some());
    if !has_copper {
        // Such a pad is an opening of exactly its own size. KiCad lets no rule change that.
        rules = PadRules {
            mask_margin: Some(Length::ZERO),
            paste_margin: Some(Length::ZERO),
            paste_ratio: Some(Ratio::ZERO),
            ..rules
        };
    }
    let can_have_number = has_copper && kind != PadKind::Hole;
    let number = if can_have_number { number } else { String::new() };
    Ok(Pad { number, kind, at, angle, shape, offset, hole: has_hole.then_some(hole), layers, rules })
}

/// Whether the list is one of the rules, which a pad or its footprint sets. KiCad closes openings with margins of any
/// length below zero. A metre, where ours end, closes every opening, too.
pub(super) fn takes_rule(rules: &mut PadRules, list: &mut List<'_, '_>, format: u32) -> Result<bool, KicadError> {
    pad_rules::takes(rules, list, format).or_else(|error| {
        let margin = match list.name() {
            "solder_mask_margin" => &mut rules.mask_margin,
            "solder_paste_margin" => &mut rules.paste_margin,
            _ => return Err(error),
        };
        let all = Length::ZERO - MAX_DISTANCE;
        let given = list.text_so_far().split_whitespace().last().and_then(|word| word.parse::<f64>().ok());
        if !given.is_some_and(|mm| mm.is_finite() && mm < all.mm()) {
            return Err(error);
        }
        *margin = Some(all);
        Ok(true)
    })
}

fn read_kind(list: &mut List<'_, '_>) -> Result<PadKind, KicadError> {
    let word = list.word()?;
    PadKind::called(word.raw())
        .ok_or_else(|| list.error_at(word, format!("`{}` is no kind of pad", shortened(word.raw()))))
}

/// `(drill 1 (offset 0.5 0))` or, for a slot, `(drill oval 1 2)`.
fn read_drill(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<(Size, Point), KicadError> {
    let mut is_slot = false;
    let (mut width, mut height) = (None, None);
    while let Some(word) = list.next_word()? {
        match width {
            _ if word.is("oval") => is_slot = true,
            None => width = Some(list.as_length(word, EDITOR)?),
            Some(_) => height = Some(list.as_length(word, EDITOR)?),
        }
    }
    let width = width.unwrap_or_default();
    let mut offset = Point::ORIGIN;
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "offset" => offset = item.point(EDITOR)?,
            _ => left_out.add_unknown(&item),
        }
    }
    Ok((Size::new(width, height.filter(|_| is_slot).unwrap_or(width)), offset))
}

/// What a pad says beyond that.
fn note(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<(), KicadError> {
    let what = match list.name() {
        "locked" | "uuid" | "tstamp" | "pinfunction" | "pintype" | "keep_end_layers" => return Ok(()),
        "remove_unused_layers" => return left_out.add_if_set("pad rings left out on unused layers", list),
        "teardrops" => return note_teardrops(list, left_out),
        "property" => {
            if list.next_word()?.is_none_or(|word| word.is("none")) {
                return Ok(());
            }
            "uses of pads, such as heat sinks"
        }
        "die_length" | "die_delay" => {
            if list.number()? == 0.0 {
                return Ok(());
            }
            "lengths of wires inside a part"
        }
        "tenting" => "tenting of pads",
        "padstack" => "pads that differ from layer to layer",
        "backdrill" | "tertiary_drill" => "holes drilled a second time",
        "front_post_machining" | "back_post_machining" => "countersunk holes",
        "zone_layer_connections" => "layers on which areas join a pad",
        _ => {
            left_out.add_unknown(list);
            return Ok(());
        }
    };
    left_out.add(what, list);
    Ok(())
}

pub(crate) fn note_teardrops(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<(), KicadError> {
    while let Some(mut item) = list.next_list()? {
        if item.name() == "enabled" && item.yes()? {
            left_out.add("teardrops", &item);
        }
    }
    Ok(())
}
