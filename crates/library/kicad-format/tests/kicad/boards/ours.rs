//! What allsmith finds on a board that it has read, measured as the script does it with KiCad.

use std::{collections::BTreeMap, fs, io, path::Path, sync::Arc};

use allsmith_doc_model::Project;
use allsmith_electronics_builder::{BoardVersion, ElectronicsState, SolveSketch, update};
use allsmith_electronics_model::{
    Angle, AreaKind, BoardOutline, Bounds, CopperLayer, Forbidden, Layer, LayerDrawing, LayerSet, Length, NetName,
    PadKind, PadShape, Patch, Point, Shape, Side, check,
};
use allsmith_electronics_state::{BoardState, Outline, PlacedFootprint, PlacedPad};
use allsmith_kicad_format::{KicadProject, Reading, read_project, testing::no_models};

use super::measured::{
    At, Count, Edges, MeasuredArea, MeasuredBoard, MeasuredFootprint, MeasuredPad, MeasuredStackup, MeasuredVia,
    TrackLength, surface,
};

/// The board alone, so that every footprint belongs to it and not to a component.
pub fn read(board: &Path) -> Reading<KicadProject> {
    let (folder, name) = (board.parent().unwrap(), board.file_stem().unwrap().to_str().unwrap());
    let file = |path: &str| match fs::read(folder.join(path)) {
        Ok(contents) => Ok(Some(contents)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    };
    let read = read_project(name, &file, &no_models).unwrap();
    assert_fits_the_model(&read.item);
    read
}

/// Whatever a file says, the model has nothing against what comes out of it.
pub fn assert_fits_the_model(read: &KicadProject) {
    check::board(read.board.as_ref().expect("the project has a board")).unwrap();
    read.footprints.iter().for_each(|footprint| check::footprint(footprint).unwrap());
}

pub fn state(read: KicadProject) -> Arc<BoardState> {
    Arc::clone(version(read).state())
}

/// Of parts that have none.
const NO_SKETCHES: SolveSketch<'static> = &|_, _| Err("there is none".to_owned());

/// With filled areas.
pub fn settled(read: KicadProject) -> Arc<BoardState> {
    Arc::clone(version(read).settle(&|| true).expect("the result is wanted"))
}

fn version(read: KicadProject) -> Arc<BoardVersion> {
    let board = Arc::new(read.board.expect("the project has a board"));
    let mut project = Project::new("Demo");
    project.footprints = read.footprints.into_iter().map(Arc::new).collect();
    project.boards.push(Arc::clone(&board));
    Arc::clone(&update(&project, &ElectronicsState::default(), NO_SKETCHES).boards[&board.id])
}

/// In KiCad's coordinates. The first footprint shows where our origin lies on its sheet.
pub fn measured(state: &BoardState, kicad: &MeasuredBoard) -> MeasuredBoard {
    let board = &state.board;
    let first = kicad.footprints.first().zip(state.footprints.first());
    let origin = first.map(|(kicad, ours)| [kicad.at[0] - ours.at.x, kicad.at[1] + ours.at.y]).or(kicad.origin);
    let sheet = Sheet { origin: origin.unwrap_or_default(), copper_layers: board.copper_layers };
    let mut tracks: BTreeMap<String, BTreeMap<String, TrackLength>> = BTreeMap::new();
    for track in &board.tracks {
        let by_layer = tracks.entry(net_name(track.net.as_ref())).or_default();
        by_layer.entry(track.layer.to_string()).or_default().0 += track.from.distance(track.to);
    }
    let mut drawings = Count::new();
    let edge = if let BoardOutline::Own { shapes } = &board.outline { shapes.as_slice() } else { &[] };
    edge.iter().for_each(|shape| count(&mut drawings, Layer::Edge, lines(shape)));
    for drawing in board.drawings.iter().map(|item| &item.drawing) {
        count(&mut drawings, drawing.layer, pieces(drawing));
    }
    let mut texts = Count::new();
    let shown = board.texts.iter().filter(|item| !item.text.place.hidden);
    shown.for_each(|item| count(&mut texts, item.text.layer, 1));
    MeasuredBoard {
        copper_layers: board.copper_layers,
        thickness: board.thickness.nm(),
        stackup: Some(MeasuredStackup {
            copper: CopperLayer::stack(board.copper_layers)
                .map(|layer| board.copper_thickness.on(layer).nm())
                .collect(),
            total: board.thickness.nm(),
        }),
        outline: match &state.outline {
            Outline::Closed { edge, cutouts } => {
                vec![std::iter::once(edge).chain(cutouts).map(|outline| surface(&sheet.all(outline))).collect()]
            }
            Outline::Missing { .. } => Vec::new(),
        },
        footprints: state.footprints.iter().map(|placed| sheet.footprint(placed)).collect(),
        vias: board
            .vias
            .iter()
            .map(|via| MeasuredVia {
                at: sheet.at(via.at),
                diameter: via.diameter.nm(),
                hole: via.hole.nm(),
                layers: vec![via.from.to_string(), via.to.to_string()],
                rings: CopperLayer::stack(board.copper_layers)
                    .filter(|layer| state.has_ring(via, *layer))
                    .map(|layer| layer.to_string())
                    .collect(),
                net: net_name(via.net.as_ref()),
            })
            .collect(),
        tracks,
        areas: sheet.areas(state),
        texts,
        drawings,
        origin,
    }
}

struct Sheet {
    origin: At,
    copper_layers: u8,
}

impl Sheet {
    fn at(&self, point: Point) -> At {
        [self.origin[0] + point.x, self.origin[1] - point.y]
    }

    /// Those that the board has. Footprints and areas often name all that a board could have.
    fn copper_of(&self, layers: LayerSet) -> impl Iterator<Item = String> {
        layers.copper(self.copper_layers).map(|layer| layer.to_string())
    }

    fn all(&self, points: &[Point]) -> Vec<At> {
        points.iter().map(|point| self.at(*point)).collect()
    }

    fn edges(&self, bounds: Bounds) -> Edges {
        let ([left, bottom], [right, top]) = (self.at(bounds.min), self.at(bounds.max));
        [left, top, right, bottom]
    }

    fn footprint(&self, placed: &PlacedFootprint) -> MeasuredFootprint {
        let reference = placed.reference_place.unwrap_or(placed.footprint.reference_text.place);
        let half_turn = Angle::from_degrees(180);
        let angle = match placed.side {
            Side::Front => placed.angle + reference.angle,
            Side::Back => placed.angle - reference.angle + half_turn,
        };
        let mut texts = Count::new();
        for (layer, patches) in placed.texts().filter(|(_, patches)| !patches.is_empty()) {
            drop(patches);
            count(&mut texts, layer, 1);
        }
        let mut drawings = Count::new();
        for drawing in &placed.footprint.drawings {
            count(&mut drawings, placed.layer(drawing.layer), pieces(drawing));
        }
        MeasuredFootprint {
            reference: placed.reference.clone(),
            at: self.at(placed.at),
            angle: placed.angle.degrees(),
            is_on_back: placed.side == Side::Back,
            reference_at: self.at(placed.frame().point(reference.at)),
            reference_angle: if angle.is_on_its_head() { angle + half_turn } else { angle }.degrees(),
            pads: placed.pads().map(|pad| self.pad(&pad)).collect(),
            texts,
            drawings,
        }
    }

    fn pad(&self, pad: &PlacedPad<'_>) -> MeasuredPad {
        let bounds = Bounds::around(&pad.copper).expect("a pad covers something");
        // A hole that is not smaller leaves nothing of a round pad.
        let is_round = matches!(pad.pad.shape, PadShape::Circle { .. } | PadShape::Oval { .. });
        let hole = pad.hole.as_ref().and_then(Patch::bounds).filter(|_| is_round && pad.pad.kind == PadKind::Hole);
        let is_only_hole = hole.is_some_and(|hole| hole.contains(bounds.min) && hole.contains(bounds.max));
        let layers = self.copper_of(pad.layers).filter(|_| !is_only_hole);
        MeasuredPad {
            number: pad.pad.number.clone(),
            net: net_name(pad.net),
            at: self.at(pad.at),
            angle: pad.angle.degrees(),
            hole: pad.hole.as_ref().map(|hole| {
                let ends = [hole.core.first(), hole.core.last()].map(|end| self.at(*end.expect("a hole has a middle")));
                [ends[0][0], ends[0][1], ends[1][0], ends[1][1], 2 * hole.radius]
            }),
            copper: layers.map(|layer| (layer, self.edges(bounds))).collect(),
        }
    }

    fn areas(&self, state: &BoardState) -> Vec<MeasuredArea> {
        let area = |layers: LayerSet, outlines: Vec<&Vec<Point>>, forbids: Forbidden| MeasuredArea {
            net: String::new(),
            layers: self.copper_of(layers).collect(),
            priority: 0,
            bans: bans(forbids),
            corners: outlines.iter().map(|points| self.all(points)).collect(),
            has_curves: false,
        };
        let mut areas = Vec::new();
        for item in &state.board.areas {
            let outlines = std::iter::once(&item.outline).chain(&item.cutouts).collect();
            areas.push(match &item.kind {
                AreaKind::Keepout { forbids } => area(item.layers, outlines, *forbids),
                AreaKind::Copper { net, priority, .. } => MeasuredArea {
                    net: net_name(net.as_ref()),
                    priority: *priority,
                    ..area(item.layers, outlines, Forbidden::default())
                },
            });
        }
        for placed in &state.footprints {
            let frame = placed.frame();
            for keepout in &placed.footprint.keepouts {
                let outline = keepout.outline.iter().map(|point| frame.point(*point)).collect();
                let layers = keepout.layers.iter().map(|layer| placed.layer(layer)).collect();
                areas.push(area(layers, vec![&outline], keepout.forbids));
            }
        }
        areas
    }
}

fn bans(forbids: Forbidden) -> Vec<String> {
    let bans = [
        ("tracks", forbids.tracks),
        ("vias", forbids.vias),
        ("pads", forbids.pads),
        ("areas", forbids.areas),
        ("footprints", forbids.components),
    ];
    bans.into_iter().filter(|(_, is_banned)| *is_banned).map(|(what, _)| what.to_owned()).collect()
}

fn net_name(net: Option<&NetName>) -> String {
    net.map(NetName::to_string).unwrap_or_default()
}

fn count(counts: &mut Count, layer: Layer, number: usize) {
    *counts.entry(layer.to_string()).or_default() += number;
}

/// KiCad fills only what is closed, so the filling of anything else is a piece of its own.
fn pieces(drawing: &LayerDrawing) -> usize {
    let LayerDrawing { shape, width, filled, .. } = drawing;
    if !filled || shape.is_closed() || shape.path().len() < 3 {
        return lines(shape);
    }
    1 + if *width == Length::ZERO { 0 } else { lines(shape) }
}

/// Strokes of a text hang together, while KiCad counts each piece of them.
fn lines(shape: &Shape) -> usize {
    match shape {
        Shape::Lines { points } => (points.len() - 1).max(1),
        _ => 1,
    }
}
