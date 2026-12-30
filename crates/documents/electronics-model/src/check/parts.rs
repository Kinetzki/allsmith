use allsmith_doc_checks::{Check, Within, ensure, invalid, name, optional_name, text};

use super::{
    tangle::not_tangled,
    values::{at_most, length, margin, place, placed_text, polygon, rule, shape, size, text_place, width},
};
use crate::{
    ComponentModel, Footprint, LayerDrawing, LayerText, Length, LibraryRef, Pad, PadKind, PadRules, PadShape, Ratio,
    Shape, ShapeOrigin, ShapePlace, Symbol, SymbolUnit,
    limits::{MAX_MARKS, MAX_ORIGIN_CHARS, MAX_PINS, MAX_UNITS},
};

pub fn symbol(symbol: &Symbol) -> Check {
    name("name", &symbol.name)?;
    name("prefix", &symbol.prefix)?;
    source("source", symbol.source.as_ref())?;
    source("footprint", symbol.footprint.as_ref())?;
    text("value", &symbol.value)?;
    text("description", &symbol.description)?;
    text("datasheet", &symbol.datasheet)?;
    width("name_offset", symbol.pin_labels.name_offset).within("pin_labels")?;
    text_place(&symbol.reference_text).within("reference_text")?;
    text_place(&symbol.value_text).within("value_text")?;
    ensure(!symbol.units.is_empty(), "units", "must hold at least one unit")?;
    at_most("units of a symbol", symbol.units.len(), MAX_UNITS)?;
    at_most("pins of a symbol", symbol.pins().count(), MAX_PINS)?;
    symbol.units.iter().enumerate().try_for_each(|(index, item)| unit(item).within_item("units", index))
}

fn source(field: &str, source: Option<&LibraryRef>) -> Check {
    let Some(source) = source else { return Ok(()) };
    name(field, &source.library)?;
    name(field, &source.name)
}

fn unit(unit: &SymbolUnit) -> Check {
    optional_name("name", &unit.name)?;
    at_most("drawings of a unit", unit.drawings.len(), MAX_MARKS)?;
    at_most("texts of a unit", unit.texts.len(), MAX_MARKS)?;
    for (index, pin) in unit.pins.iter().enumerate() {
        let check = || {
            name("number", &pin.number)?;
            text("name", &pin.name)?;
            place("at", pin.at)?;
            width("length", pin.length)
        };
        check().within_item("pins", index)?;
    }
    for (index, drawing) in unit.drawings.iter().enumerate() {
        shape(&drawing.shape)
            .within("shape")
            .and_then(|()| width("width", drawing.width))
            .within_item("drawings", index)?;
    }
    for (index, note) in unit.texts.iter().enumerate() {
        placed_text(&note.text, &note.place).within_item("texts", index)?;
    }
    Ok(())
}

pub fn footprint(footprint: &Footprint) -> Check {
    name("name", &footprint.name)?;
    source("source", footprint.source.as_ref())?;
    text("description", &footprint.description)?;
    footprint.height.map_or(Ok(()), |height| width("height", height))?;
    layer_text(&footprint.reference_text).within("reference_text")?;
    layer_text(&footprint.value_text).within("value_text")?;
    at_most("pads of a footprint", footprint.pads.len(), MAX_PINS)?;
    at_most("drawings of a footprint", footprint.drawings.len(), MAX_MARKS)?;
    at_most("texts of a footprint", footprint.texts.len(), MAX_MARKS)?;
    at_most("keep-out areas of a footprint", footprint.keepouts.len(), MAX_MARKS)?;
    for (index, item) in footprint.models.iter().enumerate() {
        model(item).within_item("models", index)?;
    }
    for (index, item) in footprint.pads.iter().enumerate() {
        pad(item).within_item("pads", index)?;
    }
    for (index, item) in footprint.drawings.iter().enumerate() {
        layer_drawing(item).within_item("drawings", index)?;
    }
    for (index, item) in footprint.texts.iter().enumerate() {
        layer_text(item).within_item("texts", index)?;
    }
    for (index, item) in footprint.keepouts.iter().enumerate() {
        polygon("outline", &item.outline).within_item("keepouts", index)?;
    }
    Ok(())
}

fn model(model: &ComponentModel) -> Check {
    shape_file("file", &model.file)?;
    model.copy.as_ref().map_or(Ok(()), |copy| name("copy", copy))?;
    model.origin.as_ref().map_or(Ok(()), shape_origin).within("origin")?;
    offset(model.offset)
}

fn shape_file(field: &str, file: &str) -> Check {
    ensure(!file.trim().is_empty(), field, "must not be empty")?;
    text(field, file)
}

pub fn shape_origin(origin: &ShapeOrigin) -> Check {
    let words = |field: &str, words: &str| {
        let fits = words.chars().count() <= MAX_ORIGIN_CHARS;
        if fits { Ok(()) } else { Err(invalid(field, format!("must be at most {MAX_ORIGIN_CHARS} characters"))) }
    };
    match origin {
        ShapeOrigin::Similar { instead_of } => shape_file("instead_of", instead_of),
        ShapeOrigin::File { source, license } => words("source", source).and_then(|()| words("license", license)),
    }
}

fn offset(offset: [Length; 3]) -> Check {
    offset.into_iter().try_for_each(|along| margin("offset", along))
}

/// Documents can hold a shape without a size, as other programs may have written it, but nobody puts one there.
pub(crate) fn shape_place(place: &ShapePlace) -> Check {
    offset(place.offset)?;
    ensure(!place.scale.contains(&Ratio::ZERO), "scale", "must not be 0")
}

pub(super) fn layer_drawing(drawing: &LayerDrawing) -> Check {
    on_board(&drawing.shape, drawing.width, drawing.filled)
}

/// Whoever makes a board has to work out the inside of everything that is filled, also when its line has two open ends.
fn on_board(drawn: &Shape, pen: Length, is_filled: bool) -> Check {
    let is_in_order = || match drawn {
        Shape::Lines { points } if is_filled => not_tangled("points", points),
        _ => Ok(()),
    };
    shape(drawn).and_then(|()| is_in_order()).within("shape")?;
    width("width", pen)
}

pub(super) fn layer_text(layer_text: &LayerText) -> Check {
    placed_text(&layer_text.text, &layer_text.place)
}

fn pad(pad: &Pad) -> Check {
    optional_name("number", &pad.number)?;
    place("at", pad.at)?;
    place("offset", pad.offset)?;
    pad_shape(&pad.shape).within("shape")?;
    let has_hole = matches!(pad.kind, PadKind::Through | PadKind::Hole);
    ensure(pad.hole.is_some() == has_hole, "hole", "belongs to pads that go through the board, and only to those")?;
    pad.hole.map_or(Ok(()), |hole| size("hole", hole))?;
    pad_rules(&pad.rules).within("rules")
}

fn pad_shape(pad: &PadShape) -> Check {
    match pad {
        PadShape::Circle { diameter } => length("diameter", *diameter),
        PadShape::Oval { size: outer } | PadShape::Rectangle { size: outer } => size("size", *outer),
        PadShape::Rounded { size: outer, radius } => {
            size("size", *outer)?;
            width("radius", *radius)?;
            let fits = radius.nm() <= outer.smaller().nm() / 2 + 1;
            ensure(fits, "radius", "must be at most half of the pad's smaller side")
        }
        PadShape::Custom { base: _, size: outer, drawings } => {
            size("size", *outer)?;
            at_most("drawings of a pad", drawings.len(), MAX_MARKS)?;
            drawings.iter().enumerate().try_for_each(|(index, drawing)| {
                on_board(&drawing.shape, drawing.width, drawing.filled).within_item("drawings", index)
            })
        }
    }
}

fn pad_rules(rules: &PadRules) -> Check {
    let optional = |field: &str, value: Option<Length>, check: fn(&str, Length) -> Check| {
        value.map_or(Ok(()), |value| check(field, value))
    };
    optional("clearance", rules.clearance, rule)?;
    optional("mask_margin", rules.mask_margin, margin)?;
    optional("paste_margin", rules.paste_margin, margin)?;
    optional("spoke_width", rules.spoke_width, rule)?;
    optional("spoke_gap", rules.spoke_gap, rule)
}
