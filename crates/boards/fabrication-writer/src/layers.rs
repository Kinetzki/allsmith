//! A Gerber file for each layer that something is made from.

use allsmith_electronics_model::{Board, CopperLayer, Layer, Patch, Point, Side};
use allsmith_electronics_state::{BoardState, FilledArea, Outline, PlacedFootprint};

use crate::{
    FabricationError,
    attributes::{Function, Owner},
    contours::edges,
    cuts::without_holes,
    gerber::Gerber,
    package::File,
    pads::BoardPad,
};

/// Of the pen that draws the edge, whose middle is what counts.
const EDGE_WIDTH: i64 = 50_000;

/// Copper, solder mask, solder paste, print and edge. `ending` gives each file that of its name.
pub fn files(
    state: &BoardState,
    footprints: &[&PlacedFootprint],
    ending: fn(Layer) -> String,
) -> Result<Vec<File>, FabricationError> {
    let edge = match &state.outline {
        Outline::Missing { reason } => return Err(FabricationError::NoOutline { reason: reason.clone() }),
        Outline::Closed { edge, cutouts } => profile(edge, cutouts),
    };
    let file = |layer: Layer, gerber: Gerber| {
        // KiCad calls the print by another name in files than on the board.
        let name = layer.to_string().replace("SilkS", "Silkscreen").replace('.', "_");
        File { name: format!("{name}.{}", ending(layer)), content: gerber.finish() }
    };
    let board = &*state.board;
    let pads: Vec<_> = footprints.iter().copied().flat_map(BoardPad::all_of).collect();
    let graphics = graphics(board, footprints);
    let copper = CopperLayer::stack(board.copper_layers).zip(1..).map(|(layer, position)| {
        let place = layer.side().map_or("Inr", outer_place);
        let mut gerber = Gerber::new(&format!("Copper,L{position},{place}"), "Positive");
        draw_copper(&mut gerber, layer, state, &pads);
        state.areas.iter().filter(|area| area.layer == layer).for_each(|area| draw_area(&mut gerber, area));
        for graphic in graphics.iter().filter(|graphic| graphic.layer == Layer::Copper(layer)) {
            gerber.drawing(&graphic.surface, graphic.function, graphic.owner);
        }
        file(Layer::Copper(layer), gerber)
    });
    let others = [Side::Front, Side::Back].into_iter().flat_map(|side| {
        let kinds = [
            (Layer::Mask(side), "Soldermask", "Negative"),
            (Layer::Paste(side), "Paste", "Positive"),
            (Layer::Print(side), "Legend", "Positive"),
        ];
        kinds.map(|(layer, content, polarity)| {
            let mut gerber = Gerber::new(&format!("{content},{}", outer_place(side)), polarity);
            draw_openings(&mut gerber, layer, board, &pads);
            for graphic in graphics.iter().filter(|graphic| graphic.layer == layer) {
                let owner = Owner { net: None, ..graphic.owner };
                gerber.drawing(&graphic.surface, Function::Material, owner);
            }
            file(layer, gerber)
        })
    });
    Ok(copper.chain(others).chain([file(Layer::Edge, edge)]).collect())
}

/// The edge of the board and of everything that is cut out of it.
fn profile(edge: &[Point], cutouts: &[Vec<Point>]) -> Gerber {
    let mut gerber = Gerber::new("Profile,NP", "Positive");
    for corners in [edge].into_iter().chain(cutouts.iter().map(Vec::as_slice)) {
        let lines: Vec<_> = edges(corners).map(|(from, to)| Patch::line(from, to, EDGE_WIDTH)).collect();
        gerber.drawing(&lines, Function::Profile, Owner::default());
    }
    gerber
}

fn outer_place(side: Side) -> &'static str {
    match side {
        Side::Front => "Top",
        Side::Back => "Bot",
    }
}

/// Pads, vias and tracks.
fn draw_copper(gerber: &mut Gerber, layer: CopperLayer, state: &BoardState, pads: &[BoardPad]) {
    let board = &state.board;
    for pad in pads {
        let surface = pad.surface_on(Layer::Copper(layer), &board.openings);
        gerber.pad(pad.middle, &surface, pad.function_on(layer), pad.owner_on(layer));
    }
    for via in board.vias.iter().filter(|via| state.has_ring(via, layer)) {
        let disc = Patch::disc(Point::ORIGIN, via.diameter.nm() / 2);
        gerber.pad(via.at, &[disc], Function::ViaPad, Owner::net(via.net.as_ref()));
    }
    for track in board.tracks.iter().filter(|track| track.layer == layer) {
        let line = Patch::line(track.from, track.to, track.width.nm());
        gerber.drawing(&[line], Function::Conductor, Owner::net(track.net.as_ref()));
    }
}

fn draw_area(gerber: &mut Gerber, FilledArea { net, pieces, .. }: &FilledArea) {
    let net = net.as_ref();
    for piece in pieces {
        gerber.region(&without_holes(piece), Function::of_surface(net), Owner::net(net));
    }
}

/// Pads and vias on a layer other than copper.
fn draw_openings(gerber: &mut Gerber, layer: Layer, board: &Board, pads: &[BoardPad]) {
    for pad in pads {
        gerber.pad(pad.middle, &pad.surface_on(layer, &board.openings), Function::Material, pad.component());
    }
    let Layer::Mask(side) = layer else { return };
    let [covers_front, covers_back] = board.openings.covers_vias;
    let covers_vias = if side == Side::Front { covers_front } else { covers_back };
    for via in board.vias.iter().filter(|via| !covers_vias && via.reaches(side.copper())) {
        let radius = via.diameter.nm() / 2 + board.openings.mask_margin.nm();
        gerber.pad(via.at, &[Patch::disc(Point::ORIGIN, radius.max(0))], Function::Material, Owner::default());
    }
}

/// A drawing or a text.
struct Graphic<'a> {
    layer: Layer,
    surface: Vec<Patch>,
    /// What it and its owner are on copper.
    function: Function,
    owner: Owner<'a>,
}

fn graphics<'a>(board: &'a Board, footprints: &[&'a PlacedFootprint]) -> Vec<Graphic<'a>> {
    let of_footprints = footprints.iter().flat_map(|footprint| {
        let owner = Owner { net: Some(""), ..Owner::component(&footprint.reference) };
        let drawings = footprint.drawings().map(|drawn| (drawn, Function::EtchedComponent));
        let texts = footprint.texts().map(|written| (written, Function::NonConductor));
        drawings.chain(texts).map(move |((layer, surface), function)| Graphic { layer, surface, function, owner })
    });
    let drawings = board.drawings.iter().map(|drawn| Graphic {
        layer: drawn.drawing.layer,
        surface: drawn.drawing.patches(),
        function: Function::of_surface(drawn.net.as_ref()),
        owner: Owner::net(drawn.net.as_ref()),
    });
    let texts = board.texts.iter().map(|written| Graphic {
        layer: written.text.layer,
        surface: written.text.patches("", ""),
        function: Function::NonConductor,
        owner: Owner::net(None),
    });
    of_footprints.chain(drawings).chain(texts).collect()
}
