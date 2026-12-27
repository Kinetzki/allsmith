//! Draws the first page, the board or the single part of a file with documents, saves the scene, so that it can be
//! looked at, and tells how long the drawing took: `cargo run --release -p allsmith-flat-view --example draw -- documents.json scene.json`
//!
//! All pages together become a PDF when the second file is called so: `documents.json pages.pdf`.

use std::{collections::BTreeMap, env, error::Error, fs, sync::Arc, time::Instant};

use allsmith_copper_filler::{Ground, fill};
use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{
    Board, BoardOutline, Circuit, Footprint, LooseFootprint, PageId, Point, Symbol, Turn,
};
use allsmith_electronics_state::{BoardState, CircuitState, FootprintOwner, Netlist, Outline, PlacedFootprint};
use allsmith_flat_scene::FlatScene;
use allsmith_flat_view::{BoardView, board, footprint, page, pdf, symbol};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Documents {
    Page {
        symbols: Vec<Arc<Symbol>>,
        circuit: Circuit,
        #[serde(default)]
        dots: Vec<Point>,
    },
    /// Its footprints must be loose ones.
    Board {
        footprints: Vec<Arc<Footprint>>,
        board: Box<Board>,
        view: BoardView,
    },
    Symbol {
        drawn: Box<Symbol>,
        unit: u16,
        turn: Turn,
        mirrored: bool,
    },
    Footprint(Box<Footprint>),
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut arguments = env::args().skip(1);
    let (Some(from), Some(to)) = (arguments.next(), arguments.next()) else {
        return Err("two files are needed: the documents and the scene to be written".into());
    };
    let scene = match serde_json::from_str(&fs::read_to_string(from)?)? {
        Documents::Page { symbols, circuit, dots } => {
            let first = circuit.pages.first().ok_or("the circuit has no page")?.id;
            let state = circuit_state(symbols, circuit, [(first, dots)].into());
            if to.ends_with(".pdf") {
                return Ok(fs::write(to, timed(|| pdf(&state)))?);
            }
            timed(|| page(&state, first)).ok_or("the page cannot be drawn")?
        }
        Documents::Board { footprints, board, view } => draw_board(&footprints, *board, &view)?,
        Documents::Symbol { drawn, unit, turn, mirrored } => timed(|| symbol(&drawn, unit, turn, mirrored)),
        Documents::Footprint(drawn) => timed(|| footprint(&drawn)),
    };
    let pieces = scene.pieces.iter().map(|piece| {
        serde_json::json!({
            "name": piece.name, "color": piece.color, "items": piece.items, "strokes": piece.strokes,
            "corners": piece.corners, "triangles": piece.triangles,
        })
    });
    let pieces: Vec<_> = pieces.collect();
    let scene = serde_json::json!({ "background": scene.background, "view": scene.view, "pieces": pieces });
    Ok(fs::write(to, scene.to_string())?)
}

fn circuit_state(symbols: Vec<Arc<Symbol>>, circuit: Circuit, dots: BTreeMap<PageId, Vec<Point>>) -> CircuitState {
    CircuitState {
        circuit: Arc::new(circuit),
        symbols: symbols.into_iter().map(|symbol| (symbol.id, symbol)).collect(),
        footprints: None,
        simulation_models: BTreeMap::new(),
        netlist: Netlist::new(Vec::new(), Vec::new(), dots),
        problems: Vec::new(),
    }
}

fn draw_board(footprints: &[Arc<Footprint>], model: Board, view: &BoardView) -> Result<FlatScene, Box<dyn Error>> {
    let place = |loose: &Arc<LooseFootprint>| {
        let footprint = footprints.iter().find(|footprint| footprint.id == loose.footprint)?;
        let nets = footprint.pads.iter().map(|pad| loose.pads.get(&pad.number).cloned());
        Some(Arc::new(PlacedFootprint {
            owner: FootprintOwner::Loose(loose.id),
            reference: loose.reference.clone(),
            value: loose.value.clone(),
            footprint: footprint.clone(),
            at: loose.at,
            angle: loose.angle,
            side: loose.side,
            is_placed: true,
            is_locked: loose.locked,
            is_fitted: loose.fitted,
            presence: loose.presence,
            reference_place: loose.reference_text,
            value_place: loose.value_text,
            nets: nets.collect(),
            copper_layers: model.copper_layers,
        }))
    };
    let placed: Option<Vec<_>> = model.loose.iter().map(place).collect();
    let outline = match &model.outline {
        BoardOutline::Own { shapes } if !shapes.is_empty() => {
            Outline::Closed { edge: shapes[0].path(), cutouts: shapes[1..].iter().map(|shape| shape.path()).collect() }
        }
        _ => Outline::Missing { reason: "the board has none".into() },
    };
    let footprints = placed.ok_or("the board names a footprint that the file lacks")?;
    let copper = Copper::new(&model, &footprints);
    let ground = Ground { board: &model, outline: &outline, footprints: &footprints, copper: &copper };
    let areas = fill(&ground, &[], &|| true).unwrap_or_default();
    let state = BoardState {
        board: Arc::new(model),
        outline,
        footprints,
        open_connections: Vec::new(),
        areas,
        bare_vias: copper.bare_vias().clone(),
        problems: Vec::new(),
        is_settled: true,
    };
    Ok(timed(|| board(&state, view)))
}

fn timed<T>(draw: impl Fn() -> T) -> T {
    let start = Instant::now();
    let scene = draw();
    println!("drawn in {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
    scene
}
