//! T-SYNC-02 on random boards, against a way to find what hangs together that walks along every track.

mod common;

use allsmith_copper_geometry::testing::NET;
use allsmith_electronics_state::BoardItem;

use common::*;

const COLUMNS: usize = 5;
const ROWS: usize = 4;

/// Numbers that look random and are the same in every run.
struct Numbers(u64);

impl Numbers {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % limit
    }
}

/// 10 mm apart, so that tracks between neighbours meet nowhere else.
fn at(place: usize) -> [f64; 2] {
    [(place % COLUMNS) as f64 * 10.0, (place / COLUMNS) as f64 * 10.0]
}

/// The net that most of these pads have. Where several have as many, `favourite`, otherwise the one of the first pad.
fn most(nets: impl Iterator<Item = Option<&'static str>>, favourite: &'static str) -> Option<&'static str> {
    let nets: Vec<_> = nets.flatten().collect();
    let count = |net: &str| nets.iter().filter(|other| **other == net).count();
    let highest = nets.iter().map(|net| count(net)).max()?;
    let best: Vec<_> = nets.iter().copied().filter(|net| count(net) == highest).collect();
    Some(if best.contains(&favourite) { favourite } else { best[0] })
}

#[test]
fn t_sync_02_any_board_is_split_as_by_walking_along_its_tracks() {
    let mut numbers = Numbers(3);
    for round in 0..300 {
        let places = COLUMNS * ROWS;
        let pads: Vec<usize> = (0..places).filter(|_| numbers.below(2) == 0).collect();
        let nets: Vec<_> = pads.iter().map(|_| [Some(NET), Some("A"), Some("B"), None][numbers.below(4)]).collect();
        let beside = (0..places).filter(|place| place % COLUMNS > 0).map(|place| [place - 1, place]);
        let above = (COLUMNS..places).map(|place| [place - COLUMNS, place]);
        let tracks: Vec<[usize; 2]> = beside.chain(above).filter(|_| numbers.below(2) == 0).collect();

        let letters: Vec<char> = ('a'..).take(pads.len()).collect();
        let on_board: Vec<_> = letters.iter().copied().zip(pads.iter().map(|place| at(*place))).collect();
        let mut bench = Bench::new(&on_board);
        let items: Vec<BoardItem> = tracks.iter().map(|[from, to]| bench.track(at(*from), at(*to))).collect();
        let all: String = letters.iter().collect();
        let after = [NET, "A", "B"].map(|net| {
            let pins = letters.iter().zip(&nets).filter(|(_, own)| **own == Some(net));
            (net, pins.map(|(letter, _)| *letter).collect::<String>())
        });
        let after: Vec<_> =
            after.iter().filter(|(_, pins)| !pins.is_empty()).map(|(net, pins)| (*net, &**pins)).collect();

        let mut group: Vec<usize> = (0..places).collect();
        (0..places).for_each(|_| {
            tracks.iter().for_each(|[a, b]| {
                let first = group[*a].min(group[*b]);
                (group[*a], group[*b]) = (first, first);
            })
        });
        let main = most(nets.iter().copied(), NET).unwrap_or(NET);
        let expected = tracks.iter().map(|[place, _]| {
            let in_group = pads.iter().zip(&nets).filter(|(pad, _)| group[**pad] == group[*place]);
            most(in_group.map(|(_, net)| *net), main).unwrap_or(main)
        });
        let expected: Vec<_> = expected.collect();
        assert_eq!(
            bench.nets(&[(NET, &all)], &after, &items),
            expected,
            "round {round}: {on_board:?} {tracks:?} {after:?}"
        );
    }
}
