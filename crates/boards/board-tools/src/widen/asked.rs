//! How wide tracks should be: as wide as somebody says, or as wide as the current of their net asks for (A920).

use allsmith_board_checker::Currents;
use allsmith_electronics_model::{Length, NetName, Track};
use allsmith_electronics_state::{BoardItem, BoardState};

use crate::{
    Remark,
    settled::Settled,
    words::{counted, fitting},
};

/// A width for a current is rounded up to this.
const ROUND: i64 = 10_000;

/// How wide the tracks of each net should be.
pub struct Asked<'a> {
    state: &'a BoardState,
    width: Option<Length>,
    currents: Currents<'a>,
    /// Tracks that need more than the tables for currents know.
    beyond: Vec<BoardItem>,
    pub not_judged: Vec<Remark>,
}

impl<'a> Asked<'a> {
    pub fn new(Settled { state, copper, .. }: Settled<'a>, width: Option<Length>) -> Self {
        let currents = Currents::new(state, copper);
        Self { state, width, currents, beyond: Vec::new(), not_judged: Vec::new() }
    }

    /// Of all tracks that are narrower.
    pub fn targets(&mut self, net: &'a NetName) -> Vec<(&'a Track, Length)> {
        if let Some(width) = self.width {
            return tracks_of(self.state, net)
                .filter(|track| track.width < width)
                .map(|track| (track, width))
                .collect();
        }
        let narrow = match self.currents.too_narrow(net) {
            Ok(narrow) => narrow,
            Err(reason) => {
                let items: Vec<_> = tracks_of(self.state, net).map(|track| BoardItem::Track(track.id)).collect();
                self.not_judged.push(Remark::on(&items, net.to_string(), reason.to_string()));
                return Vec::new();
            }
        };
        let mut targets = Vec::new();
        for (track, needed) in narrow {
            match needed {
                Some(needed) => targets.push((track, Length::from_nm((needed.nm() + ROUND - 1) / ROUND * ROUND))),
                None => self.beyond.push(BoardItem::Track(track.id)),
            }
        }
        targets
    }

    pub fn beyond_tables(&self) -> Option<Remark> {
        let count = self.beyond.len();
        let need = fitting(count, "needs", "need");
        let reason = format!("{need} more than {} mm, so lay a copper area there instead", Currents::WIDEST.mm());
        (count > 0).then(|| Remark::on(&self.beyond, counted(count, "track"), reason))
    }
}

pub fn tracks_of<'a>(state: &'a BoardState, net: &'a NetName) -> impl Iterator<Item = &'a Track> {
    state.board.tracks.iter().map(AsRef::as_ref).filter(|track: &&Track| track.net.as_ref() == Some(net))
}
