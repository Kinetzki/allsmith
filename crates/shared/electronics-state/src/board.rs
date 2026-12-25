use std::sync::Arc;

use allsmith_electronics_model::{Board, NetName, Point};

use crate::{BoardItem, BoardProblem, FilledArea, FootprintOwner, PlacedFootprint};

#[derive(Debug, Clone)]
pub struct BoardState {
    pub board: Arc<Board>,
    pub outline: Outline,
    /// Those of the components in the order of the circuit, then those without a component.
    pub footprints: Vec<Arc<PlacedFootprint>>,
    pub open_connections: Vec<OpenConnection>,
    /// In the order of the board's areas, each on all of its layers. Keep-out areas have none.
    pub areas: Vec<Arc<FilledArea>>,
    pub problems: Vec<BoardProblem>,
    /// Areas and problems take longer to work out than the rest. Until then they are those of an earlier version (A134).
    pub is_settled: bool,
}

impl BoardState {
    pub fn footprint(&self, owner: FootprintOwner) -> Option<&Arc<PlacedFootprint>> {
        self.footprints.iter().find(|footprint| footprint.owner == owner)
    }
}

/// The edge of a board in straight pieces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outline {
    Missing {
        reason: String,
    },
    /// Each is closed without repeating its first point.
    Closed {
        edge: Vec<Point>,
        cutouts: Vec<Vec<Point>>,
    },
}

/// Where copper of one net is still missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenConnection {
    pub net: NetName,
    pub from: Point,
    pub to: Point,
    /// What lies at the two ends.
    pub items: [BoardItem; 2],
}
