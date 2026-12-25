//! Tracks, straight and curved.

use allsmith_electronics_model::{Layer, LayerDrawing, LayerSet, Length, Point, Shape, Track, TrackId};

use super::{
    common::{Common, LOCKS},
    places::Places,
};
use crate::{KicadError, reader::List};

/// How far the pieces may stray from the curve. By less than the 1 µm that a distance may be too short (A126), so
/// that a curve with just the wanted distance stays without a mistake.
const DEVIATION: f64 = 900.0;

/// A track in straight pieces, which stay near enough to its curve (A127), and its opening in the solder mask.
#[derive(Default)]
pub struct Pieces {
    pub tracks: Vec<Track>,
    pub opening: Option<LayerDrawing>,
}

pub fn read(list: &mut List<'_, '_>, common: &mut Common) -> Result<Pieces, KicadError> {
    let left_out = &mut common.left_out;
    let mut places = Places::default();
    let mut width = Length::ZERO;
    let mut layers = LayerSet::default();
    let mut mask_margin = common.setup.openings.mask_margin;
    let mut net = None;
    while let Some(mut item) = list.next_list()? {
        if places.takes(&mut item)? {
            continue;
        }
        match item.name() {
            "width" => width = item.sheet_length()?,
            "layer" | "layers" => layers = item.layers(left_out)?,
            "net" => net = common.nets.read(&mut item)?,
            "solder_mask_margin" => mask_margin = item.sheet_length()?,
            "locked" => left_out.add_if_set(LOCKS, &mut item)?,
            "uuid" | "tstamp" | "status" => {}
            _ => left_out.add_unknown(&item),
        }
    }
    let shape = match list.name() {
        "arc" => places.arc(list)?,
        _ => places.line(list)?,
    };
    let Some(layer) = layers.iter().find_map(Layer::copper) else {
        left_out.add("tracks on layers without copper", list);
        return Ok(Pieces::default());
    };
    let path = path(&shape);
    list.makes(path.len())?;
    let piece = |(from, to): (&Point, &Point)| Track {
        id: TrackId::new(),
        net: net.clone(),
        layer,
        width,
        from: *from,
        to: *to,
    };
    let tracks = path.iter().zip(path.iter().skip(1)).map(piece).collect();
    let mask = layers.iter().find(|layer| matches!(layer, Layer::Mask(_)));
    if mask.is_some() {
        left_out.add("openings in the solder mask along tracks", list);
    }
    let width = (width + mask_margin + mask_margin).max(Length::ZERO);
    let opening = mask.map(|layer| LayerDrawing { layer, shape, width, filled: false });
    Ok(Pieces { tracks, opening })
}

/// From one end to the other, which for a full circle is the same place.
fn path(shape: &Shape) -> Vec<Point> {
    let mut path = shape.path_within(DEVIATION);
    if shape.is_closed() {
        path.extend(path.first().copied());
    }
    path
}
