//! Other properties for what is laid or drawn already. What an edit leaves out stays as it was.

use std::{collections::HashSet, sync::Arc};

use allsmith_electronics_model::{
    Angle, Area, AreaId, AreaJoin, AreaKind, BoardEdit, CopperLayer, Forbidden, Horizontal, Islands, Layer, LayerSet,
    Length, NetName, Point, Shape, Size, Vertical, ViaRings,
};
use allsmith_electronics_state::{BoardItem, UnknownItem};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::desk::Desk;
use crate::{errors, tool::Outcome};

/// Tracks with another net, layer or width. To lead one elsewhere, delete it and add another.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct ChangeTracks {
    /// Each by its `item` in get_board, such as `track:<uuid>`.
    items: Vec<String>,
    net: Option<NetName>,
    layer: Option<CopperLayer>,
    width: Option<Length>,
}

impl ChangeTracks {
    pub fn resolve(self, desk: &Desk) -> Outcome<BoardEdit> {
        let Self { items, net, layer, width } = self;
        check_net(desk, &net)?;
        let find = |item| match item {
            BoardItem::Track(id) => Some(desk.board().tracks.iter().find(|track| track.id == id)),
            _ => None,
        };
        let mut tracks = chosen(&items, "track", find)?;
        for track in &mut tracks {
            net.is_some().then(|| track.net.clone_from(&net));
            set(&mut track.layer, &layer);
            set(&mut track.width, &width);
        }
        Ok(BoardEdit::Lay { tracks, vias: Vec::new() })
    }
}

/// Vias with another net, size, layers or rings.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct ChangeVias {
    /// Each by its `item` in get_board, such as `via:<uuid>`.
    items: Vec<String>,
    net: Option<NetName>,
    diameter: Option<Length>,
    hole: Option<Length>,
    /// The outermost layers it joins.
    from: Option<CopperLayer>,
    to: Option<CopperLayer>,
    rings: Option<ViaRings>,
}

impl ChangeVias {
    pub fn resolve(self, desk: &Desk) -> Outcome<BoardEdit> {
        let Self { items, net, diameter, hole, from, to, rings } = self;
        check_net(desk, &net)?;
        let find = |item| match item {
            BoardItem::Via(id) => Some(desk.board().vias.iter().find(|via| via.id == id)),
            _ => None,
        };
        let mut vias = chosen(&items, "via", find)?;
        for via in &mut vias {
            net.is_some().then(|| via.net.clone_from(&net));
            set(&mut via.diameter, &diameter);
            set(&mut via.hole, &hole);
            set(&mut via.from, &from);
            set(&mut via.to, &to);
            set(&mut via.rings, &rings);
        }
        Ok(BoardEdit::Lay { tracks: Vec::new(), vias })
    }
}

/// Copper areas with another outline, net or way to be filled. The fields are those of `add_area`.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct ChangeAreas {
    /// Each by its `item` in get_board, such as `area:<uuid>`.
    items: Vec<String>,
    net: Option<NetName>,
    layers: Option<LayerSet>,
    outline: Option<Vec<Point>>,
    cutouts: Option<Vec<Vec<Point>>>,
    name: Option<String>,
    priority: Option<u32>,
    clearance: Option<Length>,
    min_width: Option<Length>,
    pads: Option<AreaJoin>,
    spoke_gap: Option<Length>,
    spoke_width: Option<Length>,
    islands: Option<Islands>,
}

impl ChangeAreas {
    pub fn resolve(self, desk: &Desk) -> Outcome<BoardEdit> {
        check_net(desk, &self.net)?;
        let mut areas = chosen(&self.items, "copper area", |item| area(desk, item, false))?;
        for area in &mut areas {
            set(&mut area.layers, &self.layers);
            set(&mut area.outline, &self.outline);
            set(&mut area.cutouts, &self.cutouts);
            set(&mut area.name, &self.name);
            if let AreaKind::Copper { net, priority, fill } = &mut area.kind {
                self.net.is_some().then(|| net.clone_from(&self.net));
                set(priority, &self.priority);
                set(&mut fill.clearance, &self.clearance);
                set(&mut fill.min_width, &self.min_width);
                set(&mut fill.pads, &self.pads);
                set(&mut fill.spoke_gap, &self.spoke_gap);
                set(&mut fill.spoke_width, &self.spoke_width);
                set(&mut fill.islands, &self.islands);
            }
        }
        Ok(BoardEdit::Draw { areas, texts: Vec::new(), drawings: Vec::new(), loose: Vec::new() })
    }
}

/// Keep-outs with another outline or for other things.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct ChangeKeepouts {
    /// Each by its `item` in get_board, such as `area:<uuid>`.
    items: Vec<String>,
    layers: Option<LayerSet>,
    outline: Option<Vec<Point>>,
    cutouts: Option<Vec<Vec<Point>>>,
    name: Option<String>,
    /// All that they forbid from now on.
    forbids: Option<Forbidden>,
}

impl ChangeKeepouts {
    pub fn resolve(self, desk: &Desk) -> Outcome<BoardEdit> {
        let mut areas = chosen(&self.items, "keep-out", |item| area(desk, item, true))?;
        for area in &mut areas {
            set(&mut area.layers, &self.layers);
            set(&mut area.outline, &self.outline);
            set(&mut area.cutouts, &self.cutouts);
            set(&mut area.name, &self.name);
            if let Some(forbids) = self.forbids {
                area.kind = AreaKind::Keepout { forbids };
            }
        }
        Ok(BoardEdit::Draw { areas, texts: Vec::new(), drawings: Vec::new(), loose: Vec::new() })
    }
}

/// Texts that belong to no component, with other words, another place or another look. The fields are those of
/// `add_text`.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct ChangeTexts {
    /// Each by its `item` in get_board, such as `text:<uuid>`.
    items: Vec<String>,
    text: Option<String>,
    at: Option<Point>,
    angle: Option<Angle>,
    layer: Option<Layer>,
    size: Option<Length>,
    pen: Option<Length>,
    horizontal: Option<Horizontal>,
    vertical: Option<Vertical>,
}

impl ChangeTexts {
    pub fn resolve(self, desk: &Desk) -> Outcome<BoardEdit> {
        let find = |item| match item {
            BoardItem::Text(id) => Some(desk.board().texts.iter().find(|text| text.id == id)),
            _ => None,
        };
        let mut texts = chosen(&self.items, "text of its own", find)?;
        for text in &mut texts {
            let text = &mut text.text;
            set(&mut text.text, &self.text);
            set(&mut text.layer, &self.layer);
            set(&mut text.place.at, &self.at);
            set(&mut text.place.angle, &self.angle);
            set(&mut text.place.style.size, &self.size.map(Size::square));
            set(&mut text.place.style.pen, &self.pen);
            set(&mut text.place.style.horizontal, &self.horizontal);
            set(&mut text.place.style.vertical, &self.vertical);
        }
        Ok(BoardEdit::Draw { areas: Vec::new(), texts, drawings: Vec::new(), loose: Vec::new() })
    }
}

/// Drawn lines and shapes with another form, layer or width.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct ChangeDrawings {
    /// Each by its `item` in get_board, such as `drawing:<uuid>`.
    items: Vec<String>,
    layer: Option<Layer>,
    shape: Option<Shape>,
    width: Option<Length>,
    filled: Option<bool>,
    /// For copper.
    net: Option<NetName>,
}

impl ChangeDrawings {
    pub fn resolve(self, desk: &Desk) -> Outcome<BoardEdit> {
        check_net(desk, &self.net)?;
        let find = |item| match item {
            BoardItem::Drawing(id) => Some(desk.board().drawings.iter().find(|drawn| drawn.id == id)),
            _ => None,
        };
        let mut drawings = chosen(&self.items, "drawing", find)?;
        for drawn in &mut drawings {
            self.net.is_some().then(|| drawn.net.clone_from(&self.net));
            set(&mut drawn.drawing.layer, &self.layer);
            set(&mut drawn.drawing.shape, &self.shape);
            set(&mut drawn.drawing.width, &self.width);
            set(&mut drawn.drawing.filled, &self.filled);
        }
        Ok(BoardEdit::Draw { areas: Vec::new(), texts: Vec::new(), drawings, loose: Vec::new() })
    }
}

fn check_net(desk: &Desk, net: &Option<NetName>) -> Outcome<()> {
    net.iter().try_for_each(|net| desk.check_net(net))
}

fn set<T: Clone>(place: &mut T, new: &Option<T>) {
    if let Some(new) = new {
        place.clone_from(new);
    }
}

fn area<'a>(desk: &'a Desk, item: BoardItem, is_keepout: bool) -> Option<Option<&'a Arc<Area>>> {
    let of = |id: AreaId| desk.board().areas.iter().find(|area| area.id == id);
    match item {
        BoardItem::Area(id) => match of(id) {
            Some(area) if matches!(area.kind, AreaKind::Keepout { .. }) != is_keepout => None,
            found => Some(found),
        },
        _ => None,
    }
}

/// Each of them once, as it is now. `find` gives nothing at all for an item of another kind.
fn chosen<'a, T: Clone + 'a>(
    names: &[String],
    kind: &str,
    find: impl Fn(BoardItem) -> Option<Option<&'a Arc<T>>>,
) -> Outcome<Vec<T>> {
    if names.is_empty() {
        return Err(errors::invalid(format!("items: name at least one {kind}")));
    }
    let mut known = HashSet::new();
    let mut chosen = Vec::new();
    for name in names {
        let item: BoardItem =
            name.parse().map_err(|unknown: UnknownItem| errors::invalid(format!("items: {unknown}")))?;
        let other_kind = || errors::invalid(format!("items: {name} is no {kind}"));
        let missing = || errors::error("NOT_FOUND", format!("{name} is not on this board"));
        let found = find(item).ok_or_else(other_kind)?.ok_or_else(missing)?;
        if known.insert(item) {
            chosen.push(T::clone(found));
        }
    }
    Ok(chosen)
}
