//! Filled areas draw back from new copper. What was connected through them has to stay connected.

use std::{
    collections::{BTreeSet, HashSet},
    sync::Arc,
};

use allsmith_board_checker::check;
use allsmith_copper_geometry::{Copper, distance};
use allsmith_electronics_model::{AreaKind, CopperLayer, Layer, NetName, Patch, Point, Track, Via};
use allsmith_electronics_state::{BoardItem, BoardProblem, BoardRule, BoardState, OpenConnection};

use crate::{ToolError, draft::Draft};

/// What lies near a lost connection can be innocent of it. If no more than so many were given up, each is tried again.
pub const SECOND_CHANCES: usize = 16;
/// What shows that too little of an area is left around something that it joined.
const AT_AREAS: [BoardRule; 3] = [BoardRule::StarvedThermal, BoardRule::TrackDangling, BoardRule::ViaDangling];

/// A board with its areas filled and its problems found.
#[derive(Clone, Copy)]
pub struct Settled<'a> {
    pub state: &'a BoardState,
    pub copper: &'a Copper,
    /// Asked while areas are filled anew.
    pub is_wanted: &'a (dyn Fn() -> bool + Sync),
}

/// A connection that would get lost.
struct Loss {
    net: NetName,
    /// From what is cut off to the nearest copper that it was joined with. Twice the same place if there is no telling.
    way: [Point; 2],
    /// `None` if there is no telling.
    layer: Option<CopperLayer>,
}

/// A new via, or a track that has become wider.
struct Laid {
    item: BoardItem,
    patch: Patch,
    layers: Vec<CopperLayer>,
}

impl Settled<'_> {
    /// Which of these vias and wider tracks are to blame if areas cannot keep all their connections once they lie on
    /// the board. For each connection that gets lost these are the nearest, `most` at the most.
    pub fn harmful(
        &self,
        tracks: &[Arc<Track>],
        vias: &[Arc<Via>],
        most: usize,
    ) -> Result<HashSet<BoardItem>, ToolError> {
        let losses = self.losses(tracks, vias)?;
        let of_tracks = tracks.iter().map(|track| Laid {
            item: BoardItem::Track(track.id),
            patch: Patch::line(track.from, track.to, track.width.nm()),
            layers: vec![track.layer],
        });
        let of_vias = vias.iter().map(|via| Laid {
            item: BoardItem::Via(via.id),
            patch: Patch::disc(via.at, via.diameter.nm() / 2),
            layers: CopperLayer::stack(self.state.board.copper_layers).collect(),
        });
        let laid: Vec<_> = of_tracks.chain(of_vias).collect();
        Ok(losses.iter().flat_map(|loss| self.nearest(loss, &laid, most)).collect())
    }

    /// Whether areas keep all their connections beside these vias and wider tracks.
    pub fn stays_whole(&self, tracks: &[Arc<Track>], vias: &[Arc<Via>]) -> Result<bool, ToolError> {
        Ok(self.losses(tracks, vias)?.is_empty())
    }

    fn losses(&self, tracks: &[Arc<Track>], vias: &[Arc<Via>]) -> Result<Vec<Loss>, ToolError> {
        let mut draft = Draft::new(self.state, self.copper);
        draft.change(&HashSet::new(), tracks, vias);
        if !draft.settle(self.is_wanted).ok_or(ToolError::NotWanted)? {
            return Ok(Vec::new());
        }
        let mut losses = newly_open(&self.state.open_connections, &draft.state.open_connections);
        let is_known = |problem: &BoardProblem| {
            let same = |known: &BoardProblem| {
                (known.rule, &known.items, known.layer) == (problem.rule, &problem.items, problem.layer)
            };
            self.state.problems.iter().any(same)
        };
        let is_new = |item: &BoardItem| vias.iter().any(|via| *item == BoardItem::Via(via.id));
        let problems = check(&draft.state, &draft.copper);
        let of_areas = problems.iter().filter(|problem| AT_AREAS.contains(&problem.rule) && !is_known(problem));
        for problem in of_areas.filter(|problem| !problem.items.iter().any(is_new)) {
            let mut shapes = draft.copper.shapes().iter();
            let Some(net) =
                shapes.find(|shape| problem.items.contains(&shape.item)).and_then(|shape| shape.net.clone())
            else {
                continue;
            };
            let layer = problem.layer.and_then(Layer::copper);
            losses.push(Loss { net, way: [problem.at; 2], layer });
        }
        Ok(losses)
    }

    /// Of those that push areas of the net back, if there are any. If several lie across the way, those come first that
    /// are nearest to what is cut off.
    fn nearest(&self, loss: &Loss, laid: &[Laid], most: usize) -> Vec<BoardItem> {
        let [from, to] = loss.way;
        let (way, from) = (Patch::line(from, to, 0), Patch::disc(from, 0));
        let away = |laid: &Laid| [&way, &from].map(|place| distance(&laid.patch, place));
        let mut laid: Vec<_> = laid.iter().map(|laid| (away(laid), laid)).collect();
        laid.sort_by(|(a, _), (b, _)| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        let reach = self.reach();
        let pushes = |laid: &Laid| {
            let around = laid.patch.clone().grown(reach);
            let mut layers = laid.layers.iter().filter(|layer| loss.layer.is_none_or(|on| on == **layer));
            layers.any(|layer| !self.copper.pieces_touched(&loss.net, *layer, &around).is_empty())
        };
        let pushing: Vec<_> = laid.iter().filter(|(_, laid)| pushes(laid)).take(most).collect();
        // Another area can have pushed it back, one that had no room there before.
        let nearest = if pushing.is_empty() { laid.iter().take(most).collect() } else { pushing };
        nearest.into_iter().map(|(_, laid)| laid.item).collect()
    }

    /// How far areas stay away from copper at the most.
    fn reach(&self) -> i64 {
        let asked = self.state.board.areas.iter().map(|area| match &area.kind {
            AreaKind::Copper { fill, .. } => fill.clearance.nm(),
            AreaKind::Keepout { .. } => 0,
        });
        asked.fold(self.copper.reach(), i64::max)
    }
}

/// As many of a net as it has more than before.
fn newly_open(before: &[OpenConnection], now: &[OpenConnection]) -> Vec<Loss> {
    let count = |open: &[OpenConnection], net: &NetName| open.iter().filter(|open| open.net == *net).count();
    let nets: BTreeSet<_> = now.iter().map(|open| &open.net).collect();
    let lost = nets.into_iter().flat_map(|net| {
        let mut new: Vec<_> = now.iter().filter(|open| open.net == *net && !before.contains(open)).collect();
        // What was pushed apart just now lies closer together than what nobody has joined yet.
        new.sort_by(|a, b| a.from.distance(a.to).total_cmp(&b.from.distance(b.to)));
        new.truncate(count(now, net).saturating_sub(count(before, net)));
        new
    });
    let lost = lost.map(|open| {
        // Between a pad and an area, it is the pad that is cut off.
        let is_other_way = matches!(open.items, [BoardItem::Area(_), other] if !matches!(other, BoardItem::Area(_)));
        let way = if is_other_way { [open.to, open.from] } else { [open.from, open.to] };
        Loss { net: open.net.clone(), way, layer: None }
    });
    lost.collect()
}
