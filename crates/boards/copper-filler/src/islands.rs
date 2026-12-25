//! Takes away the pieces of areas that nothing connects.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_copper_geometry::{Copper, Piece};
use allsmith_electronics_model::{AreaId, AreaKind, Board, Islands, Region};
use allsmith_electronics_state::{BoardItem, FilledArea};

/// The same areas with their pieces sorted anew. As in KiCad, a piece is an island when the copper it belongs to
/// reaches no pad. An area that is made of nothing else stays as it is (A196).
pub fn without_islands(board: &Board, copper: &Copper, filled: &[Arc<FilledArea>]) -> Vec<Arc<FilledArea>> {
    let whole: Vec<_> = filled.iter().map(with_islands).collect();
    let islands = islands(copper, &whole);
    let is_kept = |piece: &Piece| {
        let area = whole[piece.area].area;
        !islands.contains(piece) || keeps_islands(board, area) || is_all_island(&whole, &islands, area)
    };
    let sorted = whole.iter().enumerate().map(|(area, whole)| {
        let mut sorted = FilledArea { pieces: Vec::new(), islands: Vec::new(), ..FilledArea::clone(whole) };
        for (piece, region) in whole.pieces.iter().enumerate() {
            let into = if is_kept(&Piece { area, piece }) { &mut sorted.pieces } else { &mut sorted.islands };
            into.push(region.clone());
        }
        if sorted == *filled[area] { Arc::clone(&filled[area]) } else { Arc::new(sorted) }
    });
    sorted.collect()
}

fn with_islands(filled: &Arc<FilledArea>) -> Arc<FilledArea> {
    if filled.islands.is_empty() {
        return Arc::clone(filled);
    }
    let mut pieces: Vec<Region> = filled.pieces.iter().chain(&filled.islands).cloned().collect();
    pieces.sort_unstable_by(|a, b| a.outline.cmp(&b.outline));
    Arc::new(FilledArea { pieces, islands: Vec::new(), ..FilledArea::clone(filled) })
}

fn islands(copper: &Copper, whole: &[Arc<FilledArea>]) -> BTreeSet<Piece> {
    let nets: BTreeSet<_> = whole.iter().filter_map(|filled| filled.net.as_ref()).collect();
    let copper = copper.with_areas(whole);
    let groups = nets.into_iter().flat_map(|net| copper.groups(net));
    let is_pad = |shape: &usize| matches!(copper.shapes()[*shape].item, BoardItem::Pad { .. });
    groups.filter(|group| !group.shapes.iter().any(is_pad)).flat_map(|group| group.pieces).collect()
}

fn keeps_islands(board: &Board, area: AreaId) -> bool {
    let area = board.areas.iter().find(|candidate| candidate.id == area);
    area.is_some_and(|area| matches!(&area.kind, AreaKind::Copper { fill, .. } if fill.islands == Islands::Keep))
}

fn is_all_island(whole: &[Arc<FilledArea>], islands: &BTreeSet<Piece>, area: AreaId) -> bool {
    let layers = whole.iter().enumerate().filter(|(_, filled)| filled.area == area);
    let mut pieces = layers.flat_map(|(area, filled)| (0..filled.pieces.len()).map(move |piece| Piece { area, piece }));
    pieces.all(|piece| islands.contains(&piece))
}
