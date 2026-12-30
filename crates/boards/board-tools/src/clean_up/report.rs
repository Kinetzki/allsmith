//! Tells what was cleaned up, and what was not.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use allsmith_board_checker::LeadingNowhere;
use allsmith_electronics_model::TrackId;
use allsmith_electronics_state::BoardItem;

use crate::{
    Remark,
    draft::Draft,
    words::{counted, fitting},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Deed {
    Doubled,
    LedNowhere,
    Shortened,
}

#[derive(Default)]
pub struct Deeds {
    items: BTreeMap<Deed, BTreeSet<BoardItem>>,
    /// Of how many tracks one was made that goes through all of them.
    made_of: HashMap<TrackId, usize>,
}

impl Deeds {
    pub fn note(&mut self, deed: Deed, items: impl Iterator<Item = BoardItem>) {
        self.items.entry(deed).or_default().extend(items);
    }

    pub fn note_joined(&mut self, track: TrackId, others: &[TrackId]) {
        let count = others.iter().chain([&track]).map(|part| self.made_of.remove(part).unwrap_or(1)).sum();
        self.made_of.insert(track, count);
    }

    /// Only of what was touched in the end.
    pub fn sentences(&self, touched: &BTreeSet<BoardItem>) -> Vec<String> {
        let count = |deed: Deed, is_via: bool| {
            let items = self.items.get(&deed).into_iter().flatten().filter(|item| touched.contains(item));
            items.filter(|item| matches!(item, BoardItem::Via(_)) == is_via).count()
        };
        let told = [
            (count(Deed::Doubled, false), "doubled track", ["was removed", "were removed"]),
            (count(Deed::Doubled, true), "doubled via", ["was removed", "were removed"]),
            (
                count(Deed::LedNowhere, false),
                "track",
                ["that led nowhere was removed", "that led nowhere were removed"],
            ),
            (
                count(Deed::LedNowhere, true),
                "via",
                ["that joined nothing was removed", "that joined nothing were removed"],
            ),
            (
                count(Deed::Shortened, false),
                "track",
                ["with a loose end was shortened", "with a loose end were shortened"],
            ),
        ];
        let told = told.into_iter().filter(|(count, ..)| *count > 0);
        let mut sentences: Vec<_> = told
            .map(|(count, what, [one, many])| format!("{} {}", counted(count, what), fitting(count, one, many)))
            .collect();
        let joined = || self.made_of.iter().filter(|(track, _)| touched.contains(&BoardItem::Track(**track)));
        if joined().next().is_some() {
            let parts: usize = joined().map(|(_, count)| count).sum();
            sentences.push(format!("{parts} tracks in one line became {}", joined().count()));
        }
        if sentences.is_empty() {
            sentences.push("There was nothing to clean up".into());
        }
        sentences
    }
}

/// What a pass left as it was, although it looks useless.
pub struct Kept {
    pub has_changed: bool,
    /// Others would come apart without them.
    pub holding: Vec<BoardItem>,
    /// Tracks that would break a rule of the board if they were laid anew.
    pub against_rules: Vec<BoardItem>,
}

impl Kept {
    pub fn remarks(self) -> Vec<Remark> {
        let (vias, tracks): (Vec<_>, Vec<_>) =
            self.holding.into_iter().partition(|item| matches!(item, BoardItem::Via(_)));
        let told = [
            (
                tracks,
                "track",
                ["has a loose end, but holds others together", "have a loose end, but hold others together"],
            ),
            (
                vias,
                "via",
                ["joins no two layers, but holds tracks together", "join no two layers, but hold tracks together"],
            ),
            (
                self.against_rules,
                "track",
                [
                    "breaks a rule of the board, so it was not changed",
                    "break a rule of the board, so they were not changed",
                ],
            ),
        ];
        let told = told.into_iter().filter(|(items, ..)| !items.is_empty());
        let remark = |(items, what, [one, many]): (Vec<BoardItem>, &str, [&'static str; 2])| {
            Remark::on(&items, counted(items.len(), what), fitting(items.len(), one, many))
        };
        told.map(remark).collect()
    }
}

/// Nothing tells what copper without a net is for, so it is only named.
pub fn without_net(draft: &Draft) -> Option<Remark> {
    let finder = LeadingNowhere::new(&draft.state, &draft.copper);
    let found: Vec<_> =
        finder.find(|shape| shape.net.is_none(), |_| false).iter().map(|(shape, _)| shape.item).collect();
    let count = found.len();
    let what = format!("{count} {} of copper without a net", fitting(count, "piece", "pieces"));
    (count > 0).then(|| Remark::on(&found, what, fitting(count, "leads nowhere", "lead nowhere")))
}
