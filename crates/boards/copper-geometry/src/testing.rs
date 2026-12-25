//! Boards that are drawn piece by piece, for the tests of everything that works with copper.

use std::sync::Arc;

use allsmith_electronics_model::{testing::chip, *};
use allsmith_electronics_state::{BoardItem, FootprintOwner, Outline, PlacedFootprint};

use crate::Copper;

pub const NET: &str = "SDA";

pub fn mm(x: f64, y: f64) -> Point {
    Point::try_from([x, y]).unwrap()
}

pub fn long(mm: f64) -> Length {
    Length::try_from(mm).unwrap()
}

pub fn size(width: f64, height: f64) -> Size {
    Size::new(long(width), long(height))
}

pub fn round(diameter: f64) -> PadShape {
    PadShape::Circle { diameter: long(diameter) }
}

pub fn layers(names: &[&str]) -> LayerSet {
    LayerSet::from_names(names.iter().copied()).unwrap()
}

pub fn points(corners: &[[f64; 2]]) -> Vec<Point> {
    corners.iter().map(|[x, y]| mm(*x, *y)).collect()
}

pub fn polygon(corners: &[[f64; 2]]) -> Shape {
    Shape::Polygon { points: points(corners) }
}

/// The corners of an upright one.
pub fn rectangle([left, bottom]: [f64; 2], [right, top]: [f64; 2]) -> [[f64; 2]; 4] {
    [[left, bottom], [right, bottom], [right, top], [left, top]]
}

pub fn pad(kind: PadKind, at: Point, shape: PadShape, names: &[&str]) -> Pad {
    Pad {
        number: "1".into(),
        kind,
        at,
        angle: Angle::ZERO,
        shape,
        offset: Point::ORIGIN,
        hole: matches!(kind, PadKind::Through | PadKind::Hole).then(|| size(1.0, 1.0)),
        layers: layers(names),
        rules: PadRules::default(),
    }
}

/// On the front.
pub fn surface_pad(shape: PadShape) -> Pad {
    pad(PadKind::Surface, Point::ORIGIN, shape, &["F.Cu", "F.Paste", "F.Mask"])
}

/// Its only copper are these pads.
pub fn footprint(pads: Vec<Pad>) -> Footprint {
    Footprint { pads, drawings: Vec::new(), ..chip("X") }
}

/// Every pad belongs to `NET`.
pub fn placed(footprint: Footprint, at: Point, angle: i32, side: Side) -> PlacedFootprint {
    let nets = vec![Some(NET.into()); footprint.pads.len()];
    PlacedFootprint {
        owner: FootprintOwner::Component(ComponentId::new()),
        reference: "X1".into(),
        value: String::new(),
        footprint: Arc::new(footprint),
        at,
        angle: Angle::from_degrees(angle),
        side,
        is_placed: true,
        is_locked: false,
        is_fitted: true,
        presence: Presence::default(),
        reference_place: None,
        value_place: None,
        nets,
        copper_layers: 2,
    }
}

/// A board without an edge. Everything on it belongs to `NET` unless it says otherwise.
pub struct Scene {
    pub board: Board,
    pub outline: Outline,
    pub footprints: Vec<Arc<PlacedFootprint>>,
}

impl Scene {
    pub fn new(copper_layers: u8) -> Self {
        let board = Board { copper_layers, ..Board::new(BoardId::new(), "Main", None) };
        Self { board, outline: Outline::Missing { reason: "None is drawn.".into() }, footprints: Vec::new() }
    }

    pub fn copper(&self) -> Copper {
        Copper::new(&self.board, &self.footprints)
    }

    /// 0.2 mm wide.
    pub fn track(&mut self, layer: &str, from: [f64; 2], to: [f64; 2]) -> BoardItem {
        self.track_of(NET, layer, mm(from[0], from[1]), mm(to[0], to[1]))
    }

    pub fn track_of(&mut self, net: &str, layer: &str, from: Point, to: Point) -> BoardItem {
        let id = TrackId::new();
        let (net, layer) = (Some(net.into()), layer.parse().unwrap());
        self.board.tracks.push(Arc::new(Track { id, net, layer, width: long(0.2), from, to }));
        BoardItem::Track(id)
    }

    /// 0.6 mm wide.
    pub fn via(&mut self, at: [f64; 2], from: &str, to: &str) -> BoardItem {
        self.via_of(NET, at, from, to)
    }

    pub fn via_of(&mut self, net: &str, at: [f64; 2], from: &str, to: &str) -> BoardItem {
        let id = ViaId::new();
        self.board.vias.push(Arc::new(Via {
            id,
            net: Some(net.into()),
            at: mm(at[0], at[1]),
            diameter: long(0.6),
            hole: long(0.3),
            from: from.parse().unwrap(),
            to: to.parse().unwrap(),
            rings: ViaRings::All,
        }));
        BoardItem::Via(id)
    }

    /// Of the via that was laid last.
    pub fn with_rings(&mut self, rings: ViaRings) {
        Arc::make_mut(self.board.vias.last_mut().unwrap()).rings = rings;
    }

    pub fn drawing(&mut self, layer: &str, shape: Shape, width: f64, filled: bool) -> BoardItem {
        let id = MarkId::new();
        let drawing = LayerDrawing { layer: layer.parse().unwrap(), shape, width: long(width), filled };
        self.board.drawings.push(Arc::new(BoardDrawing { id, drawing, net: Some(NET.into()) }));
        BoardItem::Drawing(id)
    }

    /// The items of its pads.
    pub fn footprint(&mut self, mut footprint: PlacedFootprint) -> Vec<BoardItem> {
        footprint.copper_layers = self.board.copper_layers;
        let owner = footprint.owner;
        let pads = (0..footprint.footprint.pads.len()).map(|index| BoardItem::Pad { owner, index }).collect();
        self.footprints.push(Arc::new(footprint));
        pads
    }

    /// A component with this pad as its middle.
    pub fn pad(&mut self, pad: Pad, at: [f64; 2], side: Side) -> BoardItem {
        self.pad_of(NET, pad, at, side)
    }

    pub fn pad_of(&mut self, net: &str, pad: Pad, at: [f64; 2], side: Side) -> BoardItem {
        let placed = placed(footprint(vec![pad]), mm(at[0], at[1]), 0, side);
        self.footprint(PlacedFootprint { nets: vec![Some(net.into())], ..placed })[0]
    }

    /// With KiCad's usual values.
    pub fn area(&mut self, names: &[&str], outline: &[[f64; 2]]) -> &mut Area {
        self.area_of(NET, names, outline)
    }

    pub fn area_of(&mut self, net: &str, names: &[&str], outline: &[[f64; 2]]) -> &mut Area {
        self.board.areas.push(Arc::new(Area {
            id: AreaId::new(),
            name: String::new(),
            layers: layers(names),
            outline: points(outline),
            cutouts: Vec::new(),
            kind: AreaKind::Copper { net: Some(net.into()), priority: 0, fill: AreaFill::default() },
        }));
        self.board.areas.last_mut().map(Arc::make_mut).expect("one was just added")
    }

    pub fn edge(&mut self, corners: &[[f64; 2]], cutouts: &[&[[f64; 2]]]) {
        let cutouts = cutouts.iter().map(|corners| points(corners)).collect();
        self.outline = Outline::Closed { edge: points(corners), cutouts };
    }

    /// The nets get a class of their own with this distance.
    pub fn class(&mut self, clearance: f64, nets: &[&str]) {
        let class = NetClass { clearance: long(clearance), ..self.board.rules.default };
        let name = format!("Class {}", self.board.rules.classes.len() + 1);
        let nets = nets.iter().map(|net| (*net).into()).collect();
        self.board.rules.classes.push(NamedClass { name, class, nets });
    }
}
