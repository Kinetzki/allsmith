//! What keeps tracks and vias from lying where a tool wants them.

use std::{collections::HashMap, sync::Arc};

use allsmith_board_checker::check_new;
use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{Track, Via};
use allsmith_electronics_state::{BoardItem, BoardRule, BoardState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Obstacle {
    Copper,
    Hole,
    Edge,
    Keepout,
}

impl Obstacle {
    pub fn name(self) -> &'static str {
        match self {
            Self::Copper => "copper of another net",
            Self::Hole => "a hole",
            Self::Edge => "the edge of the board",
            Self::Keepout => "a keep-out area",
        }
    }
}

impl From<BoardRule> for Obstacle {
    fn from(rule: BoardRule) -> Self {
        match rule {
            BoardRule::HoleClearance | BoardRule::HoleToHole | BoardRule::HolesCoLocated => Self::Hole,
            BoardRule::CopperEdgeClearance => Self::Edge,
            BoardRule::ItemsNotAllowed => Self::Keepout,
            _ => Self::Copper,
        }
    }
}

/// Of these pieces the ones that would break a rule of the board. The session refuses them (D43).
pub fn in_the_way(
    state: &BoardState,
    copper: &Copper,
    tracks: &[Arc<Track>],
    vias: &[Arc<Via>],
) -> HashMap<BoardItem, Obstacle> {
    let problems = check_new(state, copper, tracks, vias);
    problems.iter().filter_map(|problem| Some((*problem.items.first()?, problem.rule.into()))).collect()
}
