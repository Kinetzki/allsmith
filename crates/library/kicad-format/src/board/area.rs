//! Areas of copper, and areas in which something is forbidden.

use std::collections::HashSet;

use allsmith_electronics_model::{
    Area, AreaFill, AreaId, AreaJoin, AreaKind, Forbidden, Islands, Layer, LayerDrawing, LayerSet, Length, NetName,
    Point, Shape,
};

use super::{
    common::{Common, LOCKS},
    places::read_outline,
};
use crate::{
    KicadError,
    footprint::keepout::{is_enabled, read_forbidden},
    geometry::closed,
    left_out::LeftOuts,
    reader::{List, shortened},
};

/// What becomes of one of KiCad's zones. On layers without copper it is only something drawn, as KiCad filled it last.
#[derive(Default)]
pub struct Zone {
    pub area: Option<Area>,
    pub drawings: Vec<LayerDrawing>,
}

#[derive(Default)]
struct Contents {
    /// Decides which of two areas with the same priority gets the space where they overlap, so it has to stay.
    id: Option<AreaId>,
    name: String,
    layers: LayerSet,
    /// The outline, then what is cut out of it.
    polygons: Vec<Vec<Point>>,
    net: Option<NetName>,
    priority: u32,
    fill: AreaFill,
    forbids: Option<Forbidden>,
    is_teardrop: bool,
    places_components: bool,
    drawings: Vec<LayerDrawing>,
}

pub fn read(list: &mut List<'_, '_>, common: &mut Common) -> Result<Zone, KicadError> {
    let mut contents = Contents::default();
    while let Some(mut item) = list.next_list()? {
        contents.read(&mut item, common)?;
    }
    Ok(contents.complete(list, &mut common.left_out))
}

impl Contents {
    fn read(&mut self, list: &mut List<'_, '_>, common: &mut Common) -> Result<(), KicadError> {
        let left_out = &mut common.left_out;
        match list.name() {
            "net" => self.net = common.nets.read(list)?,
            "layer" | "layers" => self.layers = list.layers(left_out)?,
            "uuid" | "tstamp" => self.id = list.text()?.parse().ok(),
            "name" => self.name = list.text()?.into_owned(),
            "priority" => self.priority = read_priority(list)?,
            "connect_pads" => read_joining(&mut self.fill, list, left_out)?,
            "min_thickness" => self.fill.min_width = list.sheet_length()?,
            "fill" => read_fill(&mut self.fill, list, left_out)?,
            "keepout" => self.forbids = Some(read_forbidden(list, left_out)?),
            "placement" => self.places_components = is_enabled(list)?,
            "attr" => self.is_teardrop = list.next_list()?.is_some_and(|kind| kind.name() == "teardrop"),
            "polygon" => self.polygons.push(read_polygon(list, left_out)?.1),
            "filled_polygon" if !self.has_copper() => {
                let (layer, corners) = read_polygon(list, left_out)?;
                let shape = closed(corners).filter(Shape::is_closed);
                let drawing = layer.zip(shape);
                self.drawings.extend(drawing.map(|(layer, shape)| LayerDrawing {
                    layer,
                    shape,
                    width: Length::ZERO,
                    filled: true,
                }));
            }
            "property" => left_out.add("areas that differ from layer to layer", list),
            "locked" => left_out.add_if_set(LOCKS, list)?,
            "net_name" | "hatch" | "filled_areas_thickness" | "filled_polygon" => {}
            _ => left_out.add_unknown(list),
        }
        Ok(())
    }

    fn has_copper(&self) -> bool {
        self.layers.iter().any(|layer| layer.copper().is_some())
    }

    fn complete(self, list: &List<'_, '_>, left_out: &mut LeftOuts) -> Zone {
        let has_copper = self.has_copper();
        if self.is_teardrop {
            left_out.add("teardrops", list);
            return Zone::default();
        }
        if self.places_components {
            left_out.add("placement areas", list);
        }
        let kind = match self.forbids {
            None if self.places_components => return Zone::default(),
            None => AreaKind::Copper { net: self.net, priority: self.priority, fill: self.fill },
            Some(forbids) if forbids == Forbidden::default() => {
                if !self.places_components {
                    left_out.add("rule areas without a ban", list);
                }
                return Zone::default();
            }
            Some(forbids) => AreaKind::Keepout { forbids },
        };
        if !has_copper {
            left_out.add("areas on layers without copper", list);
            return Zone { area: None, drawings: self.drawings };
        }
        let mut polygons = self.polygons.into_iter().map(corners);
        let outline = polygons.next().unwrap_or_default();
        let cutouts = polygons.filter(|cutout| cutout.len() > 2).collect();
        let id = self.id.unwrap_or_else(AreaId::new);
        let area = Area { id, name: self.name, layers: self.layers, outline, cutouts, kind };
        Zone { area: Some(area), drawings: Vec::new() }
    }
}

/// Gives a new id to each area that has the one of another.
pub fn tell_apart(areas: &mut [Area]) {
    let mut known = HashSet::new();
    for area in areas {
        if !known.insert(area.id) {
            area.id = AreaId::new();
        }
    }
}

fn read_priority(list: &mut List<'_, '_>) -> Result<u32, KicadError> {
    let word = list.word()?;
    let priority = word.raw().parse();
    priority.map_err(|_| list.error_at(word, format!("`{}` is no priority", shortened(word.raw()))))
}

/// `(connect_pads thru_hole_only (clearance 0.2))`
fn read_joining(fill: &mut AreaFill, list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<(), KicadError> {
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "yes" => fill.pads = AreaJoin::Solid,
            "no" => fill.pads = AreaJoin::None,
            "thru_hole_only" => fill.pads = AreaJoin::SpokesForHoles,
            "clearance" => fill.clearance = item.sheet_length()?,
            _ => left_out.add_unknown(&item),
        }
    }
    Ok(())
}

fn read_fill(fill: &mut AreaFill, list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<(), KicadError> {
    let (mut is_smoothed, mut smoothing) = (false, Length::ZERO);
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "thermal_gap" => fill.spoke_gap = item.sheet_length()?,
            "thermal_bridge_width" => fill.spoke_width = item.sheet_length()?,
            "mode" => {
                if item.word()?.is("hatch") {
                    left_out.add("hatched areas", &item);
                }
            }
            "smoothing" => is_smoothed = !item.word()?.is("none"),
            "radius" => smoothing = item.sheet_length()?,
            "island_removal_mode" => {
                let mode = item.word()?;
                fill.islands = if mode.is("1") { Islands::Keep } else { Islands::Remove };
                if mode.is("2") {
                    left_out.add("sizes from which islands in areas stay", &item);
                }
            }
            "yes"
            | "no"
            | "arc_segments"
            | "island_area_min"
            | "hatch_thickness"
            | "hatch_gap"
            | "hatch_orientation"
            | "hatch_smoothing_level"
            | "hatch_smoothing_value"
            | "hatch_border_algorithm"
            | "hatch_min_hole_area" => {}
            _ => left_out.add_unknown(&item),
        }
    }
    if is_smoothed && smoothing > Length::ZERO {
        left_out.add("smoothed corners of areas", list);
    }
    Ok(())
}

/// `(polygon (pts ...))`, or `(filled_polygon (layer "F.SilkS") (pts ...))`
fn read_polygon(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<(Option<Layer>, Vec<Point>), KicadError> {
    let (mut layer, mut points) = (None, Vec::new());
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "layer" => layer = item.layers(left_out)?.iter().next(),
            "pts" => points = read_outline(&mut item)?,
            "island" => {}
            _ => left_out.add_unknown(&item),
        }
    }
    Ok((layer, points))
}

/// Without those that repeat the one before, or the first at the end.
fn corners(points: Vec<Point>) -> Vec<Point> {
    match closed(points) {
        Some(Shape::Polygon { points } | Shape::Lines { points }) => points,
        _ => Vec::new(),
    }
}
