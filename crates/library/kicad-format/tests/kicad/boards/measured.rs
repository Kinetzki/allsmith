//! What KiCad and we have to agree on. All of it is in KiCad's coordinates: nanometres, with y pointing down.

use std::collections::BTreeMap;

use serde::Deserialize;

/// Measures boards in KiCad's own Python.
pub const SCRIPT: &str = include_str!("measure.py");

pub type At = [i64; 2];
/// Left, top, right and bottom.
pub type Edges = [i64; 4];
/// By the names of layers.
pub type Count = BTreeMap<String, usize>;

/// The surface inside a closed outline, in square nanometres.
pub fn surface(corners: &[At]) -> f64 {
    let sides = corners.iter().zip(corners.iter().cycle().skip(1));
    let twice: f64 = sides.map(|([ax, ay], [bx, by])| *ax as f64 * *by as f64 - *bx as f64 * *ay as f64).sum();
    twice.abs() / 2.0
}

#[derive(Debug, Deserialize)]
pub struct MeasuredBoard {
    pub copper_layers: u8,
    pub thickness: i64,
    /// None for a board that says nothing about its layers.
    pub stackup: Option<MeasuredStackup>,
    /// For every outline its surface, and then the surfaces of what is cut out of it.
    pub outline: Vec<Vec<f64>>,
    pub footprints: Vec<MeasuredFootprint>,
    pub vias: Vec<MeasuredVia>,
    /// By net and layer.
    pub tracks: BTreeMap<String, BTreeMap<String, TrackLength>>,
    pub areas: Vec<MeasuredArea>,
    pub texts: Count,
    pub drawings: Count,
    /// Where our own origin has to lie (A188). None for a board without an edge.
    pub origin: Option<At>,
}

/// How thick the layers are.
#[derive(Debug, Deserialize)]
pub struct MeasuredStackup {
    /// From front to back.
    pub copper: Vec<i64>,
    /// Of all layers together, those without copper included.
    pub total: i64,
}

/// All tracks of a net on a layer, and by how much they may be shorter because curves become straight pieces.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
pub struct TrackLength(pub f64, pub f64);

#[derive(Debug, Deserialize)]
pub struct MeasuredFootprint {
    pub reference: String,
    pub at: At,
    pub angle: f64,
    pub is_on_back: bool,
    pub reference_at: At,
    /// As it is drawn, never on its head.
    pub reference_angle: f64,
    pub pads: Vec<MeasuredPad>,
    pub texts: Count,
    /// Pieces of drawings. A text that is drawn has as many as it has strokes.
    pub drawings: Count,
}

#[derive(Debug, Deserialize)]
pub struct MeasuredPad {
    pub number: String,
    /// Empty when it is on none.
    pub net: String,
    pub at: At,
    pub angle: f64,
    /// Both ends of a slot, which are one place for a round hole, and its width.
    pub hole: Option<[i64; 5]>,
    pub copper: BTreeMap<String, Edges>,
}

#[derive(Debug, PartialEq, Deserialize)]
pub struct MeasuredVia {
    pub at: At,
    pub diameter: i64,
    pub hole: i64,
    /// Where it begins and ends.
    pub layers: Vec<String>,
    /// The layers on which it has a ring of copper.
    pub rings: Vec<String>,
    pub net: String,
}

#[derive(Debug, Deserialize)]
pub struct MeasuredArea {
    pub net: String,
    pub layers: Vec<String>,
    pub priority: u32,
    /// What is forbidden there. Empty for an area of copper.
    pub bans: Vec<String>,
    /// The outline, and then what is cut out of it.
    pub corners: Vec<Vec<At>>,
    #[serde(default)]
    pub has_curves: bool,
}
