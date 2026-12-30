use std::{collections::BTreeMap, sync::Arc};

use allsmith_electronics_model::{Board, Bounds, CopperLayer, Layer, LayerSet, Minimums, NetName, Patch, Point, ViaId};
use allsmith_electronics_state::{BoardItem, FilledArea, PlacedFootprint};
use rstar::{
    AABB, RTree,
    primitives::{GeomWithData, Rectangle},
};

use crate::{
    Clearance, Hole, areas::AreaCopper, clearance::ClassClearances, collect::shapes_on, holes::holes_on,
    rings::bare_vias,
};

/// Everything on a board that conducts, and the holes in it.
#[derive(Debug, Clone)]
pub struct Copper {
    laid: Arc<Laid>,
    areas: Vec<Arc<AreaCopper>>,
}

/// All but the filled areas, which can only be worked out from it.
#[derive(Debug)]
struct Laid {
    shapes: Vec<CopperShape>,
    /// Of pads. Connections to other shapes are drawn to one of their corners.
    middles: Vec<Option<Point>>,
    places: Places,
    /// The shapes of each net by position, in ascending order.
    nets: BTreeMap<NetName, Vec<usize>>,
    holes: Vec<Hole>,
    hole_places: Places,
    bare_vias: BTreeMap<ViaId, LayerSet>,
    classes: ClassClearances,
    minimum: Minimums,
}

/// The copper of one item. An item that lies on several layers without joining them has a shape for each.
#[derive(Debug, Clone, PartialEq)]
pub struct CopperShape {
    pub item: BoardItem,
    pub net: Option<NetName>,
    /// Only copper layers. Of a via those with a ring.
    pub layers: LayerSet,
    /// The same on each of the layers.
    pub patches: Vec<Patch>,
    /// The corners of the box around a text, which is turned with it. Areas stay out of all of it, as in KiCad.
    pub text_box: Option<[Point; 4]>,
    pub bounds: Bounds,
    pub clearance: Clearance,
    /// Nets that a footprint joins on purpose, here or at the pads that this touches (A176).
    pub tied: Vec<NetName>,
}

impl Copper {
    /// Without filled areas.
    pub fn new(board: &Board, footprints: &[Arc<PlacedFootprint>]) -> Self {
        let classes = ClassClearances::new(&board.rules);
        let (mut shapes, middles): (Vec<CopperShape>, Vec<_>) =
            shapes_on(board, footprints, &classes).into_iter().unzip();
        let mut nets: BTreeMap<NetName, Vec<usize>> = BTreeMap::new();
        for (index, shape) in shapes.iter().enumerate() {
            if let Some(net) = &shape.net {
                nets.entry(net.clone()).or_default().push(index);
            }
        }
        let places = Places::new(shapes.iter().map(|shape| Some(shape.bounds)));
        let bare_vias = bare_vias(board, &shapes, |bounds| places.within(bounds));
        for shape in &mut shapes {
            shape.layers = shape.layers.without(bare_layers(&bare_vias, shape.item));
        }
        let holes = holes_on(board, footprints, &classes);
        let hole_places = Places::new(holes.iter().map(|hole| hole.patch.bounds()));
        let minimum = board.rules.minimum;
        let laid = Laid { shapes, middles, places, nets, holes, hole_places, bare_vias, classes, minimum };
        Self { laid: Arc::new(laid), areas: Vec::new() }
    }

    /// The same with these areas instead of those it had. One that it had already costs nothing.
    pub fn with_areas(&self, areas: &[Arc<FilledArea>]) -> Self {
        let known = |area| self.areas.iter().find(|known| Arc::ptr_eq(&known.filled, area)).cloned();
        let prepared = |area| known(area).unwrap_or_else(|| Arc::new(AreaCopper::new(area)));
        Self { laid: Arc::clone(&self.laid), areas: areas.iter().map(prepared).collect() }
    }

    /// The same with the areas of other copper instead of those it had.
    pub fn with_areas_of(&self, other: &Self) -> Self {
        Self { laid: Arc::clone(&self.laid), areas: other.areas.clone() }
    }

    /// The filled area whose copper lies here.
    pub fn area_at(&self, layer: CopperLayer, point: Point) -> Option<&Arc<FilledArea>> {
        let mut around = self.areas().filter(|area| area.filled.layer == layer);
        around.find(|area| area.contains(point)).map(|area| &area.filled)
    }

    /// Everything but the filled areas.
    pub fn shapes(&self) -> &[CopperShape] {
        &self.laid.shapes
    }

    /// Those whose bounds overlap or touch this rectangle, in the order of the board.
    pub fn near(&self, layer: CopperLayer, bounds: Bounds) -> impl Iterator<Item = &CopperShape> {
        let found = self.within(bounds).into_iter().map(|index| &self.laid.shapes[index]);
        found.filter(move |shape| shape.layers.contains(Layer::Copper(layer)))
    }

    /// The same on any layer, by their position in `shapes`.
    pub fn within(&self, bounds: Bounds) -> Vec<usize> {
        self.laid.places.within(bounds)
    }

    pub fn holes(&self) -> &[Hole] {
        &self.laid.holes
    }

    /// Those whose bounds overlap or touch this rectangle, in the order of the board.
    pub fn holes_near(&self, bounds: Bounds) -> impl Iterator<Item = &Hole> {
        self.laid.hole_places.within(bounds).into_iter().map(|index| &self.laid.holes[index])
    }

    /// The copper layers that vias go through without a ring. Only of those that leave some out (A254).
    pub fn bare_vias(&self) -> &BTreeMap<ViaId, LayerSet> {
        &self.laid.bare_vias
    }

    /// Those that the item goes through without a ring. Only a via can have any.
    pub fn bare_layers(&self, item: BoardItem) -> LayerSet {
        bare_layers(&self.laid.bare_vias, item)
    }

    /// Every net that something other than an area belongs to.
    pub fn nets(&self) -> impl Iterator<Item = &NetName> {
        self.laid.nets.keys()
    }

    /// What the net class asks for.
    pub fn clearance_of(&self, net: Option<&NetName>) -> Clearance {
        self.laid.classes.of(net)
    }

    /// How far copper of different nets must stay apart.
    pub fn needed(&self, a: Clearance, b: Clearance) -> i64 {
        a.between(b, self.laid.minimum.clearance.nm())
    }

    /// How far copper must stay away from a hole that does not belong to it.
    pub fn needed_to_hole(&self, copper: Clearance, hole: &Hole) -> i64 {
        let minimum = &self.laid.minimum;
        let to_hole = copper.own.max(hole.clearance.own).unwrap_or(0).max(minimum.copper_to_hole.nm());
        if hole.is_plated {
            return to_hole.max(self.needed(copper, hole.clearance));
        }
        // A milled slot counts as a part of the board's edge.
        if hole.is_slot() { to_hole.max(minimum.copper_to_edge.nm()) } else { to_hole }
    }

    /// No two things on the board have to stay further apart than this, unless an area asks for more.
    pub fn reach(&self) -> i64 {
        let of_shapes = self.laid.shapes.iter().map(|shape| shape.clearance);
        let asked = of_shapes.chain(self.laid.holes.iter().map(|hole| hole.clearance));
        let asked = asked.map(|clearance| clearance.usual.max(clearance.own.unwrap_or(0)));
        let Minimums { clearance, copper_to_hole, copper_to_edge, .. } = self.laid.minimum;
        asked.chain([clearance, copper_to_hole, copper_to_edge].map(|length| length.nm())).fold(0, i64::max)
    }

    pub(crate) fn areas(&self) -> impl Iterator<Item = &AreaCopper> {
        self.areas.iter().map(Arc::as_ref)
    }

    pub(crate) fn shapes_of(&self, net: &NetName) -> &[usize] {
        self.laid.nets.get(net).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn middle_of(&self, shape: usize) -> Option<Point> {
        self.laid.middles[shape]
    }
}

fn bare_layers(vias: &BTreeMap<ViaId, LayerSet>, item: BoardItem) -> LayerSet {
    match item {
        BoardItem::Via(id) => vias.get(&id).copied().unwrap_or_default(),
        _ => LayerSet::default(),
    }
}

/// Rectangles, known by their position in a list.
#[derive(Debug)]
struct Places(RTree<GeomWithData<Rectangle<[i64; 2]>, usize>>);

impl Places {
    fn new(bounds: impl Iterator<Item = Option<Bounds>>) -> Self {
        let places = bounds.enumerate().filter_map(|(index, bounds)| {
            let Bounds { min, max } = bounds?;
            Some(GeomWithData::new(Rectangle::from_corners([min.x, min.y], [max.x, max.y]), index))
        });
        Self(RTree::bulk_load(places.collect()))
    }

    /// In ascending order. That of the tree would change with things far away.
    fn within(&self, Bounds { min, max }: Bounds) -> Vec<usize> {
        let envelope = AABB::from_corners([min.x, min.y], [max.x, max.y]);
        let mut found: Vec<_> = self.0.locate_in_envelope_intersecting(envelope).map(|place| place.data).collect();
        found.sort_unstable();
        found
    }
}
