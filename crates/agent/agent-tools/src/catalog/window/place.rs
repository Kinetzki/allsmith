//! Finds things on pages and boards, so that the window can turn to them.

use std::collections::BTreeSet;

use allsmith_doc_model::{BoardId, CircuitId, PageId};
use allsmith_electronics_model::{CopperLayer, Layer, LayerSet, Point, Side, same_reference};
use allsmith_electronics_state::{BoardItem, BoardState, CircuitState, FootprintOwner, PageItem};
use allsmith_flat_scene::{FlatScene, View};
use allsmith_session::{BoardView, ProjectView, SceneRequest};

use crate::{ShownPlace, errors, tool::Outcome};

/// In millimetres around whatever is shown, so that its surroundings can be told as well.
const LEAST_REACH: f64 = 6.0;
const MARGIN: f64 = 1.5;

#[derive(Default)]
pub struct OnCircuit {
    pub page: Option<PageId>,
    pub items: Vec<String>,
    pub place: Option<ShownPlace>,
}

#[derive(Default)]
pub struct OnBoard {
    pub items: Vec<String>,
    /// The only one that all of them lie on.
    pub layer: Option<Layer>,
    pub place: Option<ShownPlace>,
}

pub fn on_circuit(
    project: &ProjectView<'_>,
    circuit: CircuitId,
    page: Option<PageId>,
    names: &[String],
    at: Option<Point>,
) -> Outcome<OnCircuit> {
    let state = project.circuit(circuit)?;
    let pages: Vec<PageId> = state.circuit.pages.iter().map(|page| page.id).collect();
    if page.is_some_and(|page| !pages.contains(&page)) {
        return Err(errors::error("NOT_FOUND", "the circuit has no such page"));
    }
    if names.is_empty() {
        let page = match (page, at, &*pages) {
            (None, Some(_), [only]) => Some(*only),
            (None, Some(_), _) => return Err(errors::invalid("page: say which page `at` belongs to")),
            _ => page,
        };
        return Ok(OnCircuit { page, items: Vec::new(), place: at.map(around_point) });
    }
    let wanted: Vec<Vec<PageItem>> = names.iter().map(|name| on_page(&state, name)).collect::<Outcome<_>>()?;
    let mut missing: BTreeSet<&str> = names.iter().map(String::as_str).collect();
    for page in page.map_or(pages, |page| vec![page]) {
        let scene = project.scene(&SceneRequest::Page { circuit, page })?;
        let (mut items, mut extent) = (Vec::new(), None);
        let mut found = 0;
        for (name, wanted) in names.iter().zip(&wanted) {
            let drawn: Vec<(String, View)> = wanted
                .iter()
                .filter_map(|item| Some((item.to_string(), extent_of(&scene, |drawn| drawn == item.to_string())?)))
                .collect();
            if drawn.is_empty() {
                continue;
            }
            found += 1;
            missing.remove(name.as_str());
            for (item, place) in drawn {
                items.push(item);
                extent = Some(both(extent, place));
            }
        }
        if let Some(extent) = extent.filter(|_| found == names.len()) {
            let place = Some(at.map_or_else(|| around(extent), around_point));
            return Ok(OnCircuit { page: Some(page), items, place });
        }
    }
    Err(match missing.first() {
        Some(name) => not_drawn(name, if page.is_some() { "on this page" } else { "in this circuit" }),
        None => errors::invalid("items: they are on different pages. Name those of one page at a time"),
    })
}

pub fn on_board(project: &ProjectView<'_>, board: BoardId, names: &[String], at: Option<Point>) -> Outcome<OnBoard> {
    let state = project.board(board)?;
    let mut found = OnBoard { items: Vec::new(), layer: None, place: at.map(around_point) };
    if names.is_empty() {
        return Ok(found);
    }
    let view = BoardView { layers: LayerSet::ALL, top: None, open_connections: false };
    let scene = project.scene(&SceneRequest::Board { board, view })?;
    let (mut extent, mut layers) = (None, BTreeSet::new());
    for name in names {
        for item in called(&state, name)? {
            let is_wanted = |drawn: &str| drawn.parse().is_ok_and(|drawn| is_part(&drawn, &item));
            let place = extent_of(&scene, is_wanted).ok_or_else(|| not_drawn(name, "on this board"))?;
            extent = Some(both(extent, place));
            layers.insert(layer_of(&state, &item));
            found.items.push(item.to_string());
        }
    }
    found.place = found.place.or(extent.map(around));
    found.layer = layers.pop_first().flatten().filter(|_| layers.is_empty());
    Ok(found)
}

/// In 3D there are only components to select, and no place to turn to (A529).
pub fn in_space(project: &ProjectView<'_>, board: BoardId, names: &[String], at: Option<Point>) -> Outcome<OnBoard> {
    let state = project.board(board)?;
    if at.is_some() {
        return Err(errors::invalid("at: in 3d the view cannot turn to a place. Name components in `items` instead"));
    }
    let is_there = |owner| state.footprints.iter().any(|footprint| footprint.owner == owner && footprint.is_placed);
    let mut found = OnBoard::default();
    for name in names {
        for item in called(&state, name)? {
            let BoardItem::Footprint(owner) = item else {
                return Err(errors::invalid(format!(
                    "items: only components can be selected in 3d, and {name} is none"
                )));
            };
            if !is_there(owner) {
                return Err(not_drawn(name, "on this board"));
            }
            found.items.push(item.to_string());
        }
    }
    Ok(found)
}

/// Every unit of the component with this reference, or what has this name.
fn on_page(state: &CircuitState, name: &str) -> Outcome<Vec<PageItem>> {
    if let Ok(item) = name.parse() {
        return Ok(vec![item]);
    }
    let component = state.circuit.by_reference(name).ok_or_else(|| not_drawn(name, "in this circuit"))?;
    let units = component.units.iter().map(|place| PageItem::Unit { component: component.id, unit: place.unit });
    Ok(units.collect())
}

/// Footprints without a component can share a reference. Then all of them are meant.
fn called(state: &BoardState, name: &str) -> Outcome<Vec<BoardItem>> {
    if let Ok(item) = name.parse() {
        return Ok(vec![item]);
    }
    let footprints = state.footprints.iter().filter(|footprint| same_reference(&footprint.reference, name));
    let items: Vec<_> = footprints.map(|footprint| BoardItem::Footprint(footprint.owner)).collect();
    if items.is_empty() { Err(not_drawn(name, "on this board")) } else { Ok(items) }
}

fn not_drawn(name: &str, place: &str) -> crate::ToolError {
    errors::error("NOT_FOUND", format!("nothing {place} is called {name}, or it is hidden there"))
}

/// The texts of a footprint do not count, because they can lie far away from it.
fn is_part(drawn: &BoardItem, item: &BoardItem) -> bool {
    match (drawn, item) {
        (BoardItem::Pad { owner: of, .. }, BoardItem::Footprint(owner)) => of == owner,
        _ => drawn == item,
    }
}

fn layer_of(state: &BoardState, item: &BoardItem) -> Option<Layer> {
    let board = &state.board;
    let of_side = |owner: FootprintOwner| {
        let footprint = state.footprints.iter().find(|footprint| footprint.owner == owner && footprint.is_placed)?;
        Some(Layer::Copper(if footprint.side == Side::Front { CopperLayer::FRONT } else { CopperLayer::BACK }))
    };
    match item {
        BoardItem::Footprint(owner) | BoardItem::Caption { owner, .. } | BoardItem::Pad { owner, .. } => {
            of_side(*owner)
        }
        BoardItem::Track(id) => {
            board.tracks.iter().find(|track| track.id == *id).map(|track| Layer::Copper(track.layer))
        }
        BoardItem::Via(_) => None,
        BoardItem::Area(id) => only(board.areas.iter().find(|area| area.id == *id)?.layers),
        BoardItem::Text(id) => board.texts.iter().find(|text| text.id == *id).map(|text| text.text.layer),
        BoardItem::Drawing(id) => board.drawings.iter().find(|one| one.id == *id).map(|one| one.drawing.layer),
    }
}

fn only(layers: LayerSet) -> Option<Layer> {
    let mut layers = layers.iter();
    layers.next().filter(|_| layers.next().is_none())
}

/// How far everything reaches that has a wanted name.
fn extent_of(scene: &FlatScene, is_wanted: impl Fn(&str) -> bool) -> Option<View> {
    let mut extent = None;
    let mut reach = |[x, y]: [f32; 2]| {
        let at = [f64::from(x), f64::from(y)];
        extent = Some(both(extent, View { min: at, max: at }));
    };
    for piece in &scene.pieces {
        let wanted: Vec<bool> = piece.items.iter().map(|item| is_wanted(item)).collect();
        // `NO_ITEM` is beyond every list.
        let is_wanted = |[item]: [u32; 1]| wanted.get(item as usize).is_some_and(|is_wanted| *is_wanted);
        for ([x1, y1, x2, y2, _], item) in piece.strokes.iter().zip(&piece.stroke_items) {
            if is_wanted(*item) {
                reach([*x1, *y1]);
                reach([*x2, *y2]);
            }
        }
        for (triangle, item) in piece.triangles.iter().zip(&piece.triangle_items) {
            if is_wanted(*item) {
                triangle.iter().for_each(|corner| reach(piece.corners[*corner as usize]));
            }
        }
    }
    extent
}

fn both(one: Option<View>, other: View) -> View {
    let one = one.unwrap_or(other);
    View {
        min: [one.min[0].min(other.min[0]), one.min[1].min(other.min[1])],
        max: [one.max[0].max(other.max[0]), one.max[1].max(other.max[1])],
    }
}

fn around(View { min, max }: View) -> ShownPlace {
    let reach = (max[0] - min[0]).hypot(max[1] - min[1]) / 2.0 * MARGIN;
    let at = [f64::midpoint(min[0], max[0]), f64::midpoint(min[1], max[1])];
    ShownPlace { at, radius: reach.max(LEAST_REACH), is_close: true }
}

fn around_point(at: Point) -> ShownPlace {
    ShownPlace { at: at.mm(), radius: LEAST_REACH, is_close: true }
}
