//! A board, the components that belong to it, and a judge of where they stand.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_board_checker::check;
use allsmith_copper_geometry::{
    Copper,
    testing::{Scene, mm, placed, rectangle},
};
use allsmith_electronics_model::{Bounds, ComponentId, Footprint, Layer, NetName, Placement, Point, Side};
use allsmith_electronics_state::{BoardRule, BoardState, FootprintOwner, PlacedFootprint};
use allsmith_placer::{Suggestion, suggest};

pub struct Bench {
    pub scene: Scene,
}

impl Bench {
    /// An upright board with its lower left corner in the origin.
    pub fn new(width: f64, height: f64) -> Self {
        let mut scene = Scene::new(2);
        scene.edge(&rectangle([0.0, 0.0], [width, height]), &[]);
        Self { scene }
    }

    pub fn without_edge() -> Self {
        Self { scene: Scene::new(2) }
    }

    /// Beside the board. The nets are those of its pads in their order, with "" for none.
    pub fn component(&mut self, reference: &str, footprint: &Footprint, nets: &[&str]) -> ComponentId {
        let index = self.scene.footprints.len();
        let at = mm(1000.0 + (index / 20) as f64 * 25.0, (index % 20) as f64 * 25.0);
        self.stands(reference, footprint, nets, at, 0, Side::Front, false)
    }

    pub fn placed(
        &mut self,
        reference: &str,
        footprint: &Footprint,
        nets: &[&str],
        at: Point,
        angle: i32,
    ) -> ComponentId {
        self.stands(reference, footprint, nets, at, angle, Side::Front, true)
    }

    #[expect(clippy::too_many_arguments, reason = "all of it describes one footprint")]
    fn stands(
        &mut self,
        reference: &str,
        footprint: &Footprint,
        nets: &[&str],
        at: Point,
        angle: i32,
        side: Side,
        is_placed: bool,
    ) -> ComponentId {
        let id = ComponentId::new();
        let net = |index: usize| nets.get(index).filter(|net| !net.is_empty()).map(|net| NetName::new(net));
        self.scene.footprint(PlacedFootprint {
            owner: FootprintOwner::Component(id),
            reference: reference.into(),
            nets: (0..footprint.pads.len()).map(net).collect(),
            is_placed,
            ..placed(footprint.clone(), at, angle, side)
        });
        id
    }

    pub fn change(&mut self, component: ComponentId, change: impl FnOnce(&mut PlacedFootprint)) {
        let mut footprints = self.scene.footprints.iter_mut();
        let found = footprints.find(|placed| placed.owner == FootprintOwner::Component(component));
        change(Arc::make_mut(found.expect("the component is on the bench")));
    }

    pub fn state(&self) -> BoardState {
        BoardState {
            board: Arc::new(self.scene.board.clone()),
            outline: self.scene.outline.clone(),
            footprints: self.scene.footprints.clone(),
            open_connections: Vec::new(),
            areas: Vec::new(),
            bare_vias: Default::default(),
            problems: Vec::new(),
            is_settled: true,
        }
    }
}

/// For all without a place, or for the chosen ones.
pub fn suggested(state: &BoardState, chosen: Option<&[ComponentId]>) -> Suggestion {
    let chosen: Option<BTreeSet<_>> = chosen.map(|chosen| chosen.iter().copied().collect());
    suggest(state, None, chosen.as_ref())
}

/// The board once the suggestion is taken.
pub fn applied(state: &BoardState, suggestion: &Suggestion) -> BoardState {
    let mut state = state.clone();
    for Placement { component, at, angle, side, .. } in &suggestion.placements {
        let owner = FootprintOwner::Component(*component);
        let mut found = state.footprints.iter_mut().filter(|placed| placed.owner == owner);
        let placed = Arc::make_mut(found.next().expect("only components of the board get a place"));
        (placed.at, placed.angle, placed.side, placed.is_placed) = (*at, *angle, *side, true);
    }
    state
}

pub fn copper(state: &BoardState) -> Copper {
    Copper::new(&state.board, &state.footprints)
}

/// What the checker finds wrong with the places. That tracks and components are missing is no news.
pub fn problems(state: &BoardState) -> Vec<String> {
    let on_board = state.footprints.iter().filter(|placed| placed.is_placed).cloned().collect();
    let state = BoardState { footprints: on_board, ..state.clone() };
    let found = check(&state, &copper(&state)).into_iter();
    let expected =
        [BoardRule::UnconnectedItems, BoardRule::NotPlaced, BoardRule::TrackDangling, BoardRule::ViaDangling];
    found.filter(|problem| !expected.contains(&problem.rule)).map(|problem| problem.text).collect()
}

/// In millimetres.
pub fn open_length(state: &BoardState) -> f64 {
    let lines = copper(state).open_connections();
    lines.iter().map(|line| line.from.distance(line.to) / 1e6).sum()
}

pub fn placed_component(state: &BoardState, component: ComponentId) -> &PlacedFootprint {
    state.footprint(FootprintOwner::Component(component)).expect("the component is on the board")
}

/// Around its courtyard, or around its pads when it has none.
pub fn room(placed: &PlacedFootprint) -> Bounds {
    let courtyards = placed.drawings().filter(|(layer, _)| matches!(layer, Layer::Courtyard(_)));
    let drawn = courtyards.filter_map(|(_, patches)| Bounds::around(&patches));
    let pads = placed.pads().filter_map(|pad| Bounds::around(&pad.copper));
    drawn.reduce(Bounds::and).or_else(|| pads.reduce(Bounds::and)).expect("every footprint takes up room")
}
