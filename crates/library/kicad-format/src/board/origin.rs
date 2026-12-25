//! Moves everything from KiCad's sheet to our own origin (A188).

use allsmith_electronics_model::{Bounds, Layer, Point, Shape};

use super::{
    items::{Found, Items, Placed},
    shapes::{bounds, moved},
};

impl Items {
    /// `chosen` is the place that someone has given the origin in KiCad.
    pub fn move_to_origin(&mut self, chosen: Option<Point>) {
        let corner = || self.edge().or_else(|| self.everything()).map(|bounds| bounds.min);
        self.move_by(-chosen.or_else(corner).unwrap_or(Point::ORIGIN));
    }

    /// Also the pieces of the edge that are part of footprints.
    fn edge(&self) -> Option<Bounds> {
        let own = self.edge.iter().filter_map(|found| bounds(&found.item));
        let in_footprints = self.footprints.iter().flat_map(|found| {
            let Placed { loose, footprint, .. } = &found.item;
            let frame = loose.frame();
            let pieces = footprint.drawings.iter().filter(|drawing| drawing.layer == Layer::Edge);
            pieces.filter_map(move |drawing| bounds(&moved(&drawing.shape, |point| frame.point(point))))
        });
        own.chain(in_footprints).reduce(Bounds::and)
    }

    fn everything(&self) -> Option<Bounds> {
        let tracks = self.tracks.iter().flat_map(|found| [found.item.from, found.item.to]);
        let vias = self.vias.iter().map(|found| found.item.at);
        let areas = self.areas.iter().flat_map(|found| found.item.outline.iter().copied());
        let texts = self.texts.iter().map(|found| found.item.text.place.at);
        let footprints = self.footprints.iter().flat_map(|found| {
            let Placed { loose, footprint, .. } = &found.item;
            let frame = loose.frame();
            footprint.pads.iter().map(move |pad| frame.point(pad.at)).chain([loose.at])
        });
        let points = Bounds::of(tracks.chain(vias).chain(areas).chain(texts).chain(footprints));
        let drawings = self.drawings.iter().filter_map(|found| bounds(&found.item.drawing.shape));
        drawings.chain(points).reduce(Bounds::and)
    }

    fn move_by(&mut self, by: Point) {
        let move_shape = |shape: &mut Shape| *shape = moved(shape, |point| point + by);
        self.edge.iter_mut().for_each(|found| move_shape(&mut found.item));
        self.drawings.iter_mut().for_each(|found| move_shape(&mut found.item.drawing.shape));
        self.footprints.iter_mut().for_each(|found| found.item.loose.at += by);
        self.vias.iter_mut().for_each(|found| found.item.at += by);
        self.texts.iter_mut().for_each(|found| found.item.text.place.at += by);
        for Found { item: track, .. } in &mut self.tracks {
            track.from += by;
            track.to += by;
        }
        for Found { item: area, .. } in &mut self.areas {
            area.outline.iter_mut().chain(area.cutouts.iter_mut().flatten()).for_each(|point| *point += by);
        }
    }
}
