use std::collections::BTreeSet;

use allsmith_doc_checks::{Check, Within, ensure, invalid, name, optional_name, text, unique_ids};

use super::{
    accepted::accepted_problems,
    parts::{layer_drawing, layer_text},
    values::{at_most, has_surface, length, margin, net, place, polygon, rule, rule_size, shape, text_place},
};
use crate::{
    Area, AreaKind, Board, BoardDrawing, BoardOutline, BoardText, CopperLayer, CopperThickness, Layer, Length,
    LooseFootprint, NamedClass, NetClass, NetName, Openings, Placement, Quantity, Rules, Shape, TextPlace, Track, Via,
    limits::{
        MAX_AREAS, MAX_CLASSES, MAX_COMPONENTS, MAX_COPPER_THICKNESS, MAX_CURRENT, MAX_MARKS, MAX_SPOKES, MAX_TRACKS,
        MAX_VIAS, WARMING,
    },
};

pub fn board(board: &Board) -> Check {
    name("name", &board.name)?;
    layers(board.copper_layers, board.thickness)?;
    copper_thickness(board.copper_thickness).within("copper_thickness")?;
    outline(&board.outline).within("outline")?;
    rules(&board.rules).within("rules")?;
    openings(&board.openings).within("openings")?;
    counts_of_board(board)?;
    unique_ids_of_board(board)?;

    let mut placed = BTreeSet::new();
    for (index, item) in board.placements.iter().enumerate() {
        placement(item).within_item("placements", index)?;
        if !placed.insert(item.component) {
            return Err(invalid(format!("placements[{index}].component"), "has a place already"));
        }
    }
    for (index, item) in board.loose.iter().enumerate() {
        loose_footprint(item).within_item("loose", index)?;
    }
    for (index, item) in board.tracks.iter().enumerate() {
        track(item, board.copper_layers).within_item("tracks", index)?;
    }
    for (index, item) in board.vias.iter().enumerate() {
        via(item, board.copper_layers).within_item("vias", index)?;
    }
    for (index, item) in board.areas.iter().enumerate() {
        area(item).within_item("areas", index)?;
    }
    for (index, item) in board.texts.iter().enumerate() {
        board_text(item).within_item("texts", index)?;
    }
    for (index, item) in board.drawings.iter().enumerate() {
        board_drawing(item).within_item("drawings", index)?;
    }
    accepted_problems(&board.accepted)
}

pub(crate) fn layers(copper_layers: u8, thickness: Length) -> Check {
    length("thickness", thickness)?;
    let fits = (2..=CopperLayer::MAX_COUNT).contains(&copper_layers);
    ensure(copper_layers.is_multiple_of(2) && fits, "copper_layers", "must be an even number from 2 to 32")
}

pub(crate) fn copper_thickness(copper: CopperThickness) -> Check {
    let reason = format!("must be above 0 and at most {} mm", MAX_COPPER_THICKNESS.mm());
    let is_possible = |thickness| thickness > Length::ZERO && thickness <= MAX_COPPER_THICKNESS;
    ensure(is_possible(copper.outer), "outer", &reason)?;
    ensure(is_possible(copper.inner), "inner", &reason)
}

pub(crate) fn openings(openings: &Openings) -> Check {
    margin("mask_margin", openings.mask_margin)?;
    margin("paste_margin", openings.paste_margin)
}

pub(crate) fn counts_of_board(board: &Board) -> Check {
    at_most("components", board.placements.len() + board.loose.len(), MAX_COMPONENTS)?;
    at_most("track pieces", board.tracks.len(), MAX_TRACKS)?;
    at_most("vias", board.vias.len(), MAX_VIAS)?;
    at_most("areas", board.areas.len(), MAX_AREAS)?;
    at_most("texts on a board", board.texts.len(), MAX_MARKS)?;
    at_most("drawings on a board", board.drawings.len(), MAX_MARKS)
}

fn unique_ids_of_board(board: &Board) -> Check {
    unique_ids("loose", &board.loose)?;
    unique_ids("tracks", &board.tracks)?;
    unique_ids("vias", &board.vias)?;
    unique_ids("areas", &board.areas)?;
    unique_ids("texts", &board.texts)?;
    unique_ids("drawings", &board.drawings)
}

/// Whether the shapes can be an edge at all. Whether they make one is part of the board's state.
pub(crate) fn outline(outline: &BoardOutline) -> Check {
    match outline {
        BoardOutline::None | BoardOutline::Sketch { .. } => Ok(()),
        BoardOutline::Own { shapes } => {
            ensure(!shapes.is_empty(), "shapes", "must not be empty")?;
            at_most("shapes of an outline", shapes.len(), MAX_MARKS)?;
            shapes.iter().enumerate().try_for_each(|(index, item)| {
                shape(item)?;
                let is_flat =
                    matches!(item, Shape::Polygon { .. } | Shape::Rectangle { .. }) && !has_surface(&item.path());
                ensure(!is_flat, "type", "has no surface").within_item("shapes", index)
            })
        }
    }
}

pub(crate) fn rules(rules: &Rules) -> Check {
    let minimum = &rules.minimum;
    let all = [
        ("clearance", minimum.clearance),
        ("track_width", minimum.track_width),
        ("via_diameter", minimum.via_diameter),
        ("hole", minimum.hole),
        ("ring", minimum.ring),
        ("copper_to_edge", minimum.copper_to_edge),
        ("copper_to_hole", minimum.copper_to_hole),
        ("hole_to_hole", minimum.hole_to_hole),
    ];
    all.iter().try_for_each(|(field, value)| rule(field, *value)).within("minimum")?;
    ensure(minimum.spokes <= MAX_SPOKES, "minimum.spokes", "must be at most 99")?;
    ensure(WARMING.contains(&rules.warmer_by), "warmer_by", "must be from 10 to 100 K")?;
    net_class(&rules.default).within("default")?;
    at_most("net classes", rules.classes.len(), MAX_CLASSES)?;
    let mut names = BTreeSet::new();
    let mut claimed = BTreeSet::new();
    for (index, named) in rules.classes.iter().enumerate() {
        let NamedClass { name: class_name, class, nets } = named;
        name("name", class_name)
            .and_then(|()| net_class(class).within("class"))
            .and_then(|()| nets.iter().try_for_each(|name| net("nets", name)))
            .within_item("classes", index)?;
        if class_name.trim() == Rules::DEFAULT {
            return Err(invalid(format!("classes[{index}].name"), "is the class of all nets that are in no other one"));
        }
        if !names.insert(class_name.trim()) {
            return Err(invalid(format!("classes[{index}].name"), "is already the name of a class"));
        }
        if let Some(repeated) = nets.iter().find(|name| !claimed.insert(*name)) {
            return Err(invalid(format!("classes[{index}].nets"), format!("{repeated} is already in a class")));
        }
    }
    Ok(())
}

pub fn net_class(class: &NetClass) -> Check {
    rule("clearance", class.clearance)?;
    rule_size("track_width", class.track_width)?;
    rule_size("via_diameter", class.via_diameter)?;
    length("via_hole", class.via_hole)?;
    ensure(class.via_hole < class.via_diameter, "via_hole", "must be smaller than the via")?;
    let is_possible = |current: Quantity| current > Quantity::ZERO && current.get() <= MAX_CURRENT;
    ensure(class.current.is_none_or(is_possible), "current", "must be above 0 and at most 100 A")
}

fn optional_net(name: Option<&NetName>) -> Check {
    name.map_or(Ok(()), |name| net("net", name))
}

fn moved_texts(reference: Option<&TextPlace>, value: Option<&TextPlace>) -> Check {
    reference.map_or(Ok(()), text_place).within("reference_text")?;
    value.map_or(Ok(()), text_place).within("value_text")
}

pub(crate) fn placement(placement: &Placement) -> Check {
    place("at", placement.at)?;
    moved_texts(placement.reference_text.as_ref(), placement.value_text.as_ref())
}

pub fn loose_footprint(loose: &LooseFootprint) -> Check {
    optional_name("reference", &loose.reference)?;
    text("value", &loose.value)?;
    place("at", loose.at)?;
    for (number, name) in &loose.pads {
        net(&format!("pads.{number}"), name)?;
    }
    moved_texts(loose.reference_text.as_ref(), loose.value_text.as_ref())
}

fn copper_layer(field: &str, layer: CopperLayer, copper_layers: u8) -> Check {
    if layer.is_on(copper_layers) {
        return Ok(());
    }
    Err(invalid(field, format!("{layer} does not exist on a board with {copper_layers} copper layers")))
}

pub fn track(track: &Track, copper_layers: u8) -> Check {
    optional_net(track.net.as_ref())?;
    copper_layer("layer", track.layer, copper_layers)?;
    length("width", track.width)?;
    place("from", track.from)?;
    place("to", track.to)
}

pub fn via(via: &Via, copper_layers: u8) -> Check {
    optional_net(via.net.as_ref())?;
    place("at", via.at)?;
    length("diameter", via.diameter)?;
    length("hole", via.hole)?;
    ensure(via.hole < via.diameter, "hole", "must be smaller than the via")?;
    copper_layer("from", via.from, copper_layers)?;
    copper_layer("to", via.to, copper_layers)?;
    ensure(via.from < via.to, "to", "must lie behind the layer it starts from")
}

pub fn board_text(text: &BoardText) -> Check {
    layer_text(&text.text).within("text")
}

pub fn board_drawing(drawing: &BoardDrawing) -> Check {
    let is_edge = drawing.drawing.layer == Layer::Edge;
    ensure(!is_edge, "drawing.layer", "belongs to the outline of the board")?;
    layer_drawing(&drawing.drawing).within("drawing")?;
    optional_net(drawing.net.as_ref())
}

pub fn area(area: &Area) -> Check {
    optional_name("name", &area.name)?;
    polygon("outline", &area.outline)?;
    area.cutouts.iter().try_for_each(|cutout| polygon("cutouts", cutout))?;
    ensure(area.layers.iter().any(|layer| layer.copper().is_some()), "layers", "must name a copper layer")?;
    let AreaKind::Copper { net: name, priority: _, fill } = &area.kind else { return Ok(()) };
    let fill_check = || {
        rule("clearance", fill.clearance)?;
        rule("min_width", fill.min_width)?;
        rule("spoke_gap", fill.spoke_gap)?;
        rule("spoke_width", fill.spoke_width)
    };
    optional_net(name.as_ref()).and_then(|()| fill_check().within("fill")).within("kind")
}
