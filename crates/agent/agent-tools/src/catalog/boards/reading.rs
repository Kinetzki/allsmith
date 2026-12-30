//! What an agent sees of a board.

use std::collections::BTreeMap;

use allsmith_doc_model::BoardId;
use allsmith_electronics_model::{
    Area, AreaKind, BoardOutline, Caption, LayerText, NetName, Point, Region, Rules, same_reference,
};
use allsmith_electronics_state::{BoardItem, BoardState, FootprintOwner, Outline, PlacedFootprint};
use allsmith_session::{BoardFigures, Channels, ProjectView};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::{
    catalog::circuits::{show_absence, shown_name},
    changes::to_json,
    errors::invalid,
    pages,
    tool::Outcome,
    workspace,
};

#[derive(Clone, Copy, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum List {
    #[default]
    Components,
    Pads,
    Nets,
    Open,
    Tracks,
    Vias,
    Areas,
    Texts,
    Drawings,
    Outline,
    Figures,
    Channels,
}

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GetBoard {
    board: BoardId,
    #[serde(default)]
    list: List,
    /// Such as `R1` for components, pads and texts, or `GND` for all others.
    of: Option<String>,
    /// For `channels` only: the components of one of them by reference.
    #[serde(default)]
    components: Vec<String>,
    #[serde(default)]
    start: usize,
}

pub fn get_board(view: &ProjectView<'_>, arguments: GetBoard) -> Outcome {
    let state = workspace::board(view, arguments.board)?;
    let of = arguments.of.as_deref();
    if !arguments.components.is_empty() && !matches!(arguments.list, List::Channels) {
        return Err(invalid("components goes with the list of channels, other lists are narrowed by of"));
    }
    let mut reply = overview(&state);
    reply["revision"] = json!(view.revision());
    let (name, items) = match arguments.list {
        List::Components => ("components", footprints(&state, of).map(component).collect()),
        List::Pads => ("pads", footprints(&state, of).flat_map(pads).collect()),
        List::Nets => ("nets", nets(&state, &view.board_figures(arguments.board)?, of)),
        List::Open => ("open", open_connections(&state, of)),
        List::Tracks => ("tracks", tracks(&state, of)?),
        List::Vias => ("vias", vias(&state, of)?),
        List::Areas => ("areas", areas(&state, of)?),
        List::Texts => ("texts", texts(&state, of)),
        List::Drawings => ("drawings", drawings(&state, of)?),
        List::Outline => ("outline", outline(&state)),
        List::Figures => {
            reply["figures"] = figures(&view.board_figures(arguments.board)?)?;
            return Ok(reply);
        }
        List::Channels => {
            let found = view.channels(arguments.board, &arguments.components)?;
            ("channels", channels(&state, &found, &mut reply)?)
        }
    };
    pages::add(&mut reply, name, items, arguments.start);
    Ok(reply)
}

fn overview(state: &BoardState) -> Value {
    let board = &state.board;
    let mut shown = json!({
        "id": board.id,
        "name": board.name,
        "circuit": board.circuit,
        "thickness": board.thickness,
        "copper_layers": board.copper_layers,
        "outer_copper": board.copper_thickness.outer,
        "rules": rules(&board.rules),
        "openings": board.openings,
        "open_connections": state.open_connections.len(),
    });
    if board.copper_layers > 2 {
        shown["inner_copper"] = json!(board.copper_thickness.inner);
    }
    if board.left_out_of_export {
        shown["left_out_of_export"] = json!(true);
    }
    match &state.outline {
        Outline::Missing { reason } => shown["no_outline"] = json!(reason),
        Outline::Closed { edge, .. } => {
            shown["bounds"] = json!({ "min": corner(edge, i64::min), "max": corner(edge, i64::max) })
        }
    }
    shown
}

/// Without the nets of each class. There can be thousands, and the list of nets names the class of each.
fn rules(rules: &Rules) -> Value {
    let classes = rules.classes.iter().map(|named| json!({ "name": named.name, "class": named.class }));
    json!({
        "minimum": rules.minimum,
        "default": rules.default,
        "classes": classes.collect::<Vec<_>>(),
        "warmer_by": rules.warmer_by,
    })
}

fn corner(points: &[Point], choose: fn(i64, i64) -> i64) -> Option<Point> {
    points.iter().copied().reduce(|a, b| Point::nm(choose(a.x, b.x), choose(a.y, b.y)))
}

fn footprints<'a>(state: &'a BoardState, of: Option<&'a str>) -> impl Iterator<Item = &'a PlacedFootprint> {
    let all = state.footprints.iter().map(|footprint| &**footprint);
    all.filter(move |footprint| of.is_none_or(|of| same_reference(of, &footprint.reference)))
}

fn component(placed: &PlacedFootprint) -> Value {
    let mut shown = json!({
        "reference": placed.reference,
        "value": placed.value,
        "footprint": shown_name(placed.footprint.source.as_ref(), &placed.footprint.name),
        "at": placed.at,
        "angle": placed.angle,
        "side": placed.side,
        "placed": placed.is_placed,
    });
    if matches!(placed.owner, FootprintOwner::Loose(_)) {
        shown["item"] = json!(placed.owner.to_string());
    }
    if let Some(height) = placed.footprint.height {
        shown["height"] = json!(height);
    }
    if placed.is_locked {
        shown["locked"] = json!(true);
    }
    show_absence(&mut shown, placed.is_fitted, placed.presence);
    shown
}

/// Something without a reference, such as a mounting hole, is called by its item.
pub(super) fn name(placed: &PlacedFootprint) -> String {
    if placed.reference.is_empty() { placed.owner.to_string() } else { placed.reference.clone() }
}

fn pad_name(placed: &PlacedFootprint, number: &str) -> String {
    format!("{}.{number}", name(placed))
}

fn pads(placed: &PlacedFootprint) -> impl Iterator<Item = Value> {
    placed.pads().map(|pad| {
        json!({
            "pad": pad_name(placed, &pad.pad.number),
            "net": pad.net,
            "at": pad.at,
            "size": pad.pad.shape.size(),
            "angle": pad.angle,
            "layers": pad.layers,
        })
    })
}

fn nets(state: &BoardState, figures: &BoardFigures, of: Option<&str>) -> Vec<Value> {
    let mut nets: BTreeMap<&NetName, Vec<String>> = BTreeMap::new();
    for footprint in &state.footprints {
        for (pad, net) in footprint.footprint.pads.iter().zip(&footprint.nets) {
            if let Some(net) = net {
                nets.entry(net).or_default().push(pad_name(footprint, &pad.number));
            }
        }
    }
    // The first class that claims a net has it, so it has to be put in last.
    let classes = state.board.rules.classes.iter().rev();
    let classes: BTreeMap<&NetName, &str> =
        classes.flat_map(|named| named.nets.iter().map(|net| (net, named.name.as_str()))).collect();
    let figures: BTreeMap<_, _> = figures.nets.iter().map(|figures| (&figures.net, figures)).collect();
    let show = |(net, pads): (&NetName, Vec<String>)| {
        let mut shown = json!({ "net": net, "pads": pads });
        if let Some(figures) = figures.get(net) {
            shown["length"] = json!(figures.length);
            shown["vias"] = json!(figures.vias);
            if figures.has_areas {
                shown["has_areas"] = json!(true);
            }
        }
        if let Some(class) = classes.get(net) {
            shown["class"] = json!(class);
        }
        shown
    };
    nets.into_iter().filter(|(net, _)| is_net(Some(net), of)).map(show).collect()
}

fn is_net(net: Option<&NetName>, of: Option<&str>) -> bool {
    of.is_none_or(|of| net.is_some_and(|net| net.as_str() == of))
}

fn tracks(state: &BoardState, of: Option<&str>) -> Outcome<Vec<Value>> {
    let tracks = state.board.tracks.iter().filter(|track| is_net(track.net.as_ref(), of));
    tracks.map(|track| named(BoardItem::Track(track.id), &**track)).collect()
}

fn vias(state: &BoardState, of: Option<&str>) -> Outcome<Vec<Value>> {
    let vias = state.board.vias.iter().filter(|via| is_net(via.net.as_ref(), of));
    vias.map(|via| named(BoardItem::Via(via.id), &**via)).collect()
}

/// Everything that can be pointed at is called by the name of its item, here as well as in problems.
fn named(item: BoardItem, value: &impl Serialize) -> Outcome {
    let mut shown = to_json(value)?;
    if let Value::Object(fields) = &mut shown {
        fields.remove("id");
        fields.insert("item".to_owned(), json!(item.to_string()));
    }
    Ok(shown)
}

/// In the words of `add_area` and `add_keepout`.
fn areas(state: &BoardState, of: Option<&str>) -> Outcome<Vec<Value>> {
    let areas = state.board.areas.iter().filter(|area| is_net(area.kind.net(), of));
    areas.map(|area| area_of(state, area)).collect()
}

fn area_of(state: &BoardState, area: &Area) -> Outcome {
    let mut shown = json!({ "layers": area.layers, "outline": area.outline });
    if !area.name.is_empty() {
        shown["name"] = json!(area.name);
    }
    if !area.cutouts.is_empty() {
        shown["cutouts"] = json!(area.cutouts);
    }
    match &area.kind {
        AreaKind::Keepout { forbids } => shown["forbids"] = json!(forbids),
        AreaKind::Copper { net, priority, fill } => {
            shown["net"] = json!(net);
            shown["priority"] = json!(priority);
            if let (Value::Object(shown), Value::Object(fill)) = (&mut shown, to_json(fill)?) {
                shown.extend(fill);
            }
            if state.is_settled {
                shown["filled"] = Value::Object(filled(state, area));
            }
        }
    }
    named(BoardItem::Area(area.id), &shown)
}

/// By layer. An area without any copper on one of its layers has a zero there.
fn filled(state: &BoardState, area: &Area) -> Map<String, Value> {
    let layers = state.areas.iter().filter(|filled| filled.area == area.id);
    let surface = |pieces: &[Region]| (pieces.iter().map(Region::area).sum::<f64>() * 100.0).round() / 100.0;
    layers.map(|filled| (filled.layer.to_string(), json!(surface(&filled.pieces)))).collect()
}

/// Those that stand for themselves, and then what components show.
fn texts(state: &BoardState, of: Option<&str>) -> Vec<Value> {
    let alone = state.board.texts.iter().filter(|_| of.is_none());
    let alone = alone.map(|text| written(BoardItem::Text(text.id), &text.text, &text.text.text));
    let placed = footprints(state, of).filter(|footprint| footprint.is_placed);
    let captions = placed.flat_map(|footprint| Caption::ALL.map(|caption| captioned(footprint, caption)));
    alone.chain(captions).collect()
}

/// In the words of `place_text`.
fn captioned(placed: &PlacedFootprint, caption: Caption) -> Value {
    let text = placed.caption(caption);
    let words = text.words(&placed.reference, &placed.value);
    let mut shown = written(BoardItem::Caption { caption, owner: placed.owner }, &text, &words);
    shown["component"] = json!(name(placed));
    shown["which"] = json!(caption);
    shown
}

/// In the words of `add_text`.
fn written(item: BoardItem, text: &LayerText, words: &str) -> Value {
    let style = &text.place.style;
    let mut shown = json!({
        "item": item.to_string(),
        "text": words,
        "layer": text.layer,
        "at": text.place.at,
        "angle": text.place.angle,
        "size": style.size.height,
        "pen": style.pen,
        "horizontal": style.horizontal,
        "vertical": style.vertical,
    });
    if text.place.hidden {
        shown["hidden"] = json!(true);
    }
    shown
}

/// In the words of `add_drawing`.
fn drawings(state: &BoardState, of: Option<&str>) -> Outcome<Vec<Value>> {
    let drawings = state.board.drawings.iter().filter(|drawing| is_net(drawing.net.as_ref(), of));
    let shown = drawings.map(|drawing| {
        let mut shown = to_json(&drawing.drawing)?;
        if let Some(net) = &drawing.net {
            shown["net"] = json!(net);
        }
        named(BoardItem::Drawing(drawing.id), &shown)
    });
    shown.collect()
}

fn open_connections(state: &BoardState, of: Option<&str>) -> Vec<Value> {
    let end = |at: Point, item: &BoardItem| match item {
        BoardItem::Pad { owner, index } => {
            let footprint = state.footprint(*owner);
            let pad = footprint
                .and_then(|footprint| Some(pad_name(footprint, &footprint.footprint.pads.get(*index)?.number)));
            json!({ "at": at, "pad": pad })
        }
        _ => json!({ "at": at }),
    };
    let wanted = state.open_connections.iter().filter(|open| is_net(Some(&open.net), of));
    let shown = wanted.map(
        |open| json!({ "net": open.net, "from": end(open.from, &open.items[0]), "to": end(open.to, &open.items[1]) }),
    );
    shown.collect()
}

/// Without the nets, which have a list of their own.
fn figures(figures: &BoardFigures) -> Outcome {
    let mut shown = to_json(figures)?;
    if let Value::Object(fields) = &mut shown {
        fields.remove("nets");
    }
    Ok(shown)
}

/// Each with the component that `to` of `repeat_channel` takes for it.
fn channels(state: &BoardState, found: &Channels, reply: &mut Value) -> Outcome<Vec<Value>> {
    let names: BTreeMap<_, _> =
        state.footprints.iter().map(|placed| (placed.owner.to_string(), name(placed))).collect();
    reply["main"] = json!(names.get(&found.main));
    reply["unlike"] = pages::first_if_any(&found.unlike)?;
    reply["not_chosen"] = pages::first_if_any(&found.not_chosen)?;
    let groups = found.groups.iter().map(|group| {
        let like_main = group.pairs.iter().find(|[own, _]| *own == found.main).and_then(|[_, like]| names.get(like));
        let pairs: Vec<_> = group.pairs.iter().map(|pair| pair.each_ref().map(|item| names.get(item))).collect();
        json!({ "to": like_main, "pairs": pairs, "differences": group.differences })
    });
    Ok(groups.collect())
}

fn outline(state: &BoardState) -> Vec<Value> {
    match &state.board.outline {
        BoardOutline::None => Vec::new(),
        BoardOutline::Own { shapes } => shapes.iter().map(|shape| json!(shape)).collect(),
        sketch @ BoardOutline::Sketch { .. } => vec![json!(sketch)],
    }
}
