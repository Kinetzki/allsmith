//! Makes tracks wider, as far as the rules of the board allow (A790).

use std::{
    collections::{BTreeMap, HashSet},
    ops::Range,
    sync::Arc,
};

use allsmith_electronics_model::{BoardEdit, Length, NetName, Track, limits::MAX_RULE};
use allsmith_electronics_state::{BoardItem, BoardState};

use crate::{
    Outcome, Remark, ToolError,
    draft::Draft,
    in_the_way::{Obstacle, in_the_way},
    settled::{SECOND_CHANCES, Settled},
    vias::check_nets,
    words::{counted, fitting},
};

const STEP: i64 = 50_000;
/// Halving the steps of one track takes six to eleven of them. After so many more than one track is taken at a time.
const CAREFUL_TRIES: usize = 24;

/// The first net gets the room that several could take.
pub fn widen(board: Settled, nets: &[NetName], width: Length) -> Result<Outcome, ToolError> {
    let Settled { state, copper, .. } = board;
    let least = state.board.rules.minimum.track_width;
    if width < least || width > MAX_RULE {
        return Err(ToolError::invalid("width", format!("has to be {} to {} mm", least.mm(), MAX_RULE.mm())));
    }
    check_nets(state, copper, nets)?;
    if nets.iter().all(|net| tracks_of(state, net).next().is_none()) {
        return Err(ToolError::invalid("nets", "must have tracks"));
    }
    let mut draft = Draft::new(state, copper);
    let mut searches = Vec::new();
    let mut known = HashSet::new();
    for net in nets.iter().filter(|net| known.insert(*net)) {
        let narrower = tracks_of(state, net).filter(|track| track.width < width);
        let mut of_net: Vec<_> = narrower.map(|track| Search::new(track, width, least)).collect();
        while Search::go_on(&mut of_net, &draft) {}
        draft.change(&HashSet::new(), &Search::wider(&of_net), &[]);
        searches.extend(of_net);
    }
    spare_areas(board, &mut searches)?;
    let wider: Vec<_> = Search::wider(&searches).iter().map(|track| Track::clone(track)).collect();
    let mut narrow: BTreeMap<(Length, Limit), Vec<BoardItem>> = BTreeMap::new();
    for search in &searches {
        if let Some(limit) = search.limit {
            narrow.entry((search.width(), limit)).or_default().push(search.item());
        }
    }
    let left_out = narrow.into_iter().map(|((width, limit), items)| {
        Remark::on(&items, counted(items.len(), "track"), limit.says(items.len(), width))
    });
    let left_out: Vec<_> = left_out.collect();
    let summary = sentences(&wider, width, left_out.is_empty());
    let done = wider.iter().map(|track| BoardItem::Track(track.id)).collect();
    let edits = if wider.is_empty() { Vec::new() } else { vec![BoardEdit::Lay { tracks: wider, vias: Vec::new() }] };
    Ok(Outcome { edits, done, summary, left_out, ..Outcome::default() })
}

/// Makes some of them narrower again, each by as little as possible, until nothing is cut off from an area.
fn spare_areas(board: Settled, searches: &mut [Search]) -> Result<(), ToolError> {
    let former = searches.to_vec();
    for tries in 0_usize.. {
        let most = 1 << tries.saturating_sub(CAREFUL_TRIES);
        let harmful = board.harmful(&Search::wider(searches), &[], most)?;
        for search in searches.iter_mut() {
            if harmful.contains(&search.item()) { search.go_narrower(Limit::CutsOff) } else { search.go_wider() }
        }
        if harmful.is_empty() && searches.iter().all(|search| search.steps.is_empty()) {
            break;
        }
    }
    let narrowed = (0..former.len()).filter(|index| searches[*index].width() < former[*index].width());
    let narrowed: Vec<_> = narrowed.collect();
    if narrowed.len() <= SECOND_CHANCES {
        for index in narrowed {
            go_on_alone(board, searches, index, &former[index])?;
        }
    }
    Ok(())
}

/// Others that were in the way of this one, too, can have become narrower since it was found.
fn go_on_alone<'a>(
    board: Settled,
    searches: &mut [Search<'a>],
    index: usize,
    former: &Search<'a>,
) -> Result<(), ToolError> {
    // For most of them one step already tells that there is no more room.
    for widest in [searches[index].step() - 1, former.step()] {
        let found = searches[index].step();
        searches[index].steps = widest..found;
        while !searches[index].steps.is_empty() {
            let is_whole = board.stays_whole(&Search::wider(searches), &[])?;
            let search = &mut searches[index];
            if is_whole { search.go_wider() } else { search.go_narrower(Limit::CutsOff) }
        }
        if searches[index].step() == found {
            break;
        }
    }
    if searches[index].step() == former.step() {
        searches[index] = former.clone();
    }
    Ok(())
}

fn tracks_of<'a>(state: &'a BoardState, net: &'a NetName) -> impl Iterator<Item = &'a Track> {
    state.board.tracks.iter().map(AsRef::as_ref).filter(|track: &&Track| track.net.as_ref() == Some(net))
}

fn sentences(wider: &[Track], width: Length, are_all: bool) -> Vec<String> {
    let there = wider.iter().filter(|track| track.width == width).count();
    let (between, width) = (wider.len() - there, width.mm());
    let mut sentences = Vec::new();
    if there > 0 {
        sentences.push(format!("{} {} {width} mm wide now", counted(there, "track"), fitting(there, "is", "are")));
    }
    if between > 0 {
        let is = fitting(between, "is", "are");
        sentences.push(format!("{} {is} wider than before, but less than {width} mm", counted(between, "track")));
    }
    if wider.is_empty() {
        let are_wide = format!("All of the tracks are {width} mm wide or wider already");
        sentences.push(if are_all { are_wide } else { "No track can be wider than it is".into() });
    }
    sentences
}

/// Why a track is not as wide as it should be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Limit {
    TooClose(Obstacle),
    CutsOff,
}

impl Limit {
    fn says(self, count: usize, width: Length) -> String {
        let is = fitting(count, "is", "are");
        let more = match self {
            Self::TooClose(obstacle) => format!("come too close to {}", obstacle.name()),
            Self::CutsOff => "cut something off from a copper area".into(),
        };
        format!("{is} {} mm wide, because more would {more}", width.mm())
    }
}

/// Halves the steps between what a track should be and what it is until the widest is found that breaks no rule.
#[derive(Clone)]
struct Search<'a> {
    track: &'a Track,
    target: Length,
    /// Those that are left. Each one makes the track narrower, and the last of all stands for it as it is.
    steps: Range<i64>,
    last: i64,
    /// What spoke against one step less.
    limit: Option<Limit>,
}

impl<'a> Search<'a> {
    fn new(track: &'a Track, target: Length, least: Length) -> Self {
        let room = target.nm() - track.width.nm().max(least.nm() - 1);
        let last = (room - 1) / STEP + 1;
        Self { track, target, steps: 0..last, last, limit: None }
    }

    /// Tries one step of each. Tracks of one net are not in each other's way.
    fn go_on(searches: &mut [Self], draft: &Draft) -> bool {
        let mut open: Vec<_> = searches.iter_mut().filter(|search| !search.steps.is_empty()).collect();
        let tried: Vec<_> = open.iter().map(|search| search.track()).collect();
        let obstacles = in_the_way(&draft.state, &draft.copper, &tried, &[]);
        for search in &mut open {
            match obstacles.get(&search.item()) {
                Some(obstacle) => search.go_narrower(Limit::TooClose(*obstacle)),
                None => search.go_wider(),
            }
        }
        !open.is_empty()
    }

    /// Also after it was found, when it turns out later that something else speaks against it.
    fn go_narrower(&mut self, limit: Limit) {
        let end = if self.steps.is_empty() { self.last } else { self.steps.end };
        (self.steps, self.limit) = (self.step() + 1..end, Some(limit));
    }

    /// Changes nothing once it was found.
    fn go_wider(&mut self) {
        self.steps.end = self.step();
    }

    /// Those that are wider than before, as wide as they are by now.
    fn wider(searches: &[Self]) -> Vec<Arc<Track>> {
        let have_grown = searches.iter().filter(|search| search.width() > search.track.width);
        have_grown.map(Self::track).collect()
    }

    fn item(&self) -> BoardItem {
        BoardItem::Track(self.track.id)
    }

    /// The one to try next, or the one that was found.
    fn step(&self) -> i64 {
        i64::midpoint(self.steps.start, self.steps.end)
    }

    fn width(&self) -> Length {
        let step = self.step();
        if step == self.last { self.track.width } else { self.target - Length::from_nm(step * STEP) }
    }

    fn track(&self) -> Arc<Track> {
        Arc::new(Track { width: self.width(), ..self.track.clone() })
    }
}
