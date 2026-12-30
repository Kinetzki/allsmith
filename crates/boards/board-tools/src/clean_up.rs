//! Takes away what a net does not need, and makes one track of several in one line (A789).

mod doubled;
mod in_line;
mod joined;
mod loose;
mod report;

use std::collections::{BTreeSet, HashMap, HashSet};

use allsmith_copper_geometry::{Copper, CopperShape};
use allsmith_electronics_model::{Board, BoardEdit, NetName, Track, TrackId, ViaId};
use allsmith_electronics_state::{BoardItem, BoardState};

use crate::{Outcome, Remark, ToolError, draft::Draft, vias::check_nets};
use joined::joins;
use report::{Deed, Deeds, Kept, without_net};

/// One pass can make room for the next, such as when a stub goes away between two tracks in one line.
const MOST_PASSES: usize = 20;

/// All nets if none is named.
pub fn clean_up(state: &BoardState, copper: &Copper, names: &[NetName]) -> Result<Outcome, ToolError> {
    check_nets(state, copper, names)?;
    let nets = if names.is_empty() { copper.nets().cloned().collect() } else { names.iter().cloned().collect() };
    let mut work = Work { draft: Draft::new(state, copper), nets, deeds: Deeds::default() };
    let mut kept = work.pass();
    for _ in 1..MOST_PASSES {
        if !kept.has_changed {
            break;
        }
        kept = work.pass();
    }
    let mut outcome = work.compared_with(&state.board, copper);
    outcome.left_out.extend(kept.remarks());
    if names.is_empty() {
        outcome.left_out.extend(without_net(&work.draft));
    }
    Ok(outcome)
}

fn is_of(nets: &BTreeSet<NetName>, shape: &CopperShape) -> bool {
    shape.net.as_ref().is_some_and(|net| nets.contains(net))
}

struct Work {
    draft: Draft,
    nets: BTreeSet<NetName>,
    deeds: Deeds,
}

impl Work {
    fn pass(&mut self) -> Kept {
        let doubled = doubled::find(&self.draft.copper, &self.nets);
        let loose = loose::find(&self.draft, &self.nets, &doubled);
        self.deeds.note(Deed::Doubled, doubled.iter().copied());
        self.deeds.note(Deed::LedNowhere, loose.gone.iter().copied());
        self.deeds.note(Deed::Shortened, loose.shortened.iter().map(|track| BoardItem::Track(track.id)));
        let gone: HashSet<_> = doubled.into_iter().chain(loose.gone).collect();
        let has_less = self.draft.change(&gone, &loose.shortened, &[]);

        let (longer, in_pieces) = in_line::find(&self.draft, &self.nets);
        let mut gone = HashSet::new();
        for longer in &longer {
            self.deeds.note_joined(longer.track.id, &longer.others);
            gone.extend(longer.others.iter().map(|other| BoardItem::Track(*other)));
        }
        let longer: Vec<_> = longer.into_iter().map(|longer| longer.track).collect();
        let has_longer = self.draft.change(&gone, &longer, &[]);

        let against_rules = loose.against_rules.into_iter().chain(in_pieces).collect();
        Kept { has_changed: has_less || has_longer, holding: loose.holding, against_rules }
    }

    /// What was done to the board. A net that would not join the same as before stays as it was.
    fn compared_with(&self, before: &Board, copper: &Copper) -> Outcome {
        let after = &self.draft.state.board;
        let tracks: HashMap<TrackId, &Track> = after.tracks.iter().map(|track| (track.id, track.as_ref())).collect();
        let vias: HashSet<ViaId> = after.vias.iter().map(|via| via.id).collect();
        let is_changed = |track: &&Track| tracks.get(&track.id).is_none_or(|now| now != track);
        let mut changed: Vec<&Track> = before.tracks.iter().map(AsRef::as_ref).filter(is_changed).collect();
        let mut gone_vias: Vec<_> = before.vias.iter().filter(|via| !vias.contains(&via.id)).collect();

        let touched = changed.iter().map(|track| &track.net).chain(gone_vias.iter().map(|via| &via.net));
        let mut spoiled: BTreeSet<_> = touched.flatten().collect();
        spoiled.retain(|net| joins(copper, net) != joins(&self.draft.copper, net));
        let is_fine = |net: &Option<NetName>| net.as_ref().is_some_and(|net| !spoiled.contains(net));
        changed.retain(|track| is_fine(&track.net));
        gone_vias.retain(|via| is_fine(&via.net));

        let is_there = |track: &&Track| tracks.contains_key(&track.id);
        let (laid, gone): (Vec<&Track>, Vec<&Track>) = changed.iter().copied().partition(is_there);
        let gone: Vec<_> = gone.iter().map(|track| track.id).collect();
        let vias: Vec<_> = gone_vias.iter().map(|via| via.id).collect();
        let touched = changed.iter().map(|track| BoardItem::Track(track.id));
        let touched = touched.chain(vias.iter().copied().map(BoardItem::Via)).collect();
        let stays = |net: &&NetName| Remark::on(&[], net.as_str(), "would have come apart, so it was left as it was");
        let mut outcome = Outcome {
            done: laid.iter().map(|track| BoardItem::Track(track.id)).collect(),
            summary: self.deeds.sentences(&touched),
            left_out: spoiled.iter().map(stays).collect(),
            ..Outcome::default()
        };
        if !gone.is_empty() || !vias.is_empty() {
            let (areas, texts, drawings, loose) = Default::default();
            outcome.edits.push(BoardEdit::Delete { tracks: gone, vias, areas, texts, drawings, loose });
        }
        if !laid.is_empty() {
            let tracks = laid.iter().map(|track| tracks[&track.id].clone()).collect();
            outcome.edits.push(BoardEdit::Lay { tracks, vias: Vec::new() });
        }
        outcome
    }
}
