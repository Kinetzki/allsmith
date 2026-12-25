//! Where a board lies on the sheet of paper that KiCad draws it on.

use allsmith_electronics_model::{Bounds, Patch, Point};
use allsmith_electronics_state::{BoardState, Outline};

use crate::{
    board::shapes,
    write::{grid::Grid, list::Lists},
};

const MM: i64 = 1_000_000;
/// Lying, with their sides in mm.
const PAPERS: [(&str, i64, i64); 5] =
    [("A4", 297, 210), ("A3", 420, 297), ("A2", 594, 420), ("A1", 841, 594), ("A0", 1189, 841)];
/// The longest side of a sheet with a size of its own, 48 inches.
const LONGEST: i64 = 1219;
/// Free space around the board, enough for the frame that KiCad draws. In mm.
const MARGIN: i64 = 15;
/// KiCad counts nanometres in 32 bits.
const FARTHEST: i64 = i32::MAX as i64 - 10;

pub struct Sheet {
    /// Empty for a sheet with a size of its own.
    paper: &'static str,
    /// In mm.
    width: i64,
    height: i64,
    /// Of ours, in a whole number of mm from the upper left corner of the sheet, with y pointing down.
    pub origin: Point,
}

impl Sheet {
    /// The smallest sheet on which everything has room. None when something would lie further away than KiCad can count.
    pub fn around(content: Bounds) -> Option<Self> {
        let whole_mm = |nm: i64| (nm + MM - 1).div_euclid(MM) + 2 * MARGIN;
        let (width, height) = (whole_mm(content.width()), whole_mm(content.height()));
        let fits = PAPERS.into_iter().find(|(_, across, down)| width <= *across && height <= *down);
        let (paper, width, height) = fits.unwrap_or(("", width.min(LONGEST), height.min(LONGEST)));
        let nearest = |nm: i64| (nm + MM / 2).div_euclid(MM) * MM;
        let middle = content.center();
        let mut origin = Point::nm(nearest(width * MM / 2 - middle.x), nearest(height * MM / 2 + middle.y));
        // KiCad would take this place for none.
        if origin == Point::ORIGIN {
            origin.x += MM;
        }
        let is_in_reach = |point: Point| {
            let on_sheet = origin + Point::nm(point.x, -point.y);
            on_sheet.x.abs() <= FARTHEST && on_sheet.y.abs() <= FARTHEST
        };
        content.corners().into_iter().all(is_in_reach).then_some(Self { paper, width, height, origin })
    }

    pub fn grid(&self) -> Grid {
        Grid::board(self.origin)
    }

    /// `(paper "A4")` or `(paper "User" 1000 500)`
    pub fn write(&self, lists: &mut Lists) {
        lists.list("paper", |lists| {
            if self.paper.is_empty() {
                lists.text("User");
                lists.fraction(self.width as f64);
                lists.fraction(self.height as f64);
            } else {
                lists.text(self.paper);
            }
        });
    }
}

/// Of everything that KiCad gets to see. An empty board has a point.
pub fn content(state: &BoardState) -> Bounds {
    let board = &state.board;
    let edge = match &state.outline {
        Outline::Closed { edge, .. } => Bounds::of(edge.iter().copied()),
        Outline::Missing { .. } => None,
    };
    let around = |patches: Vec<Patch>| Bounds::around(&patches);
    let own = super::own_edge(board).iter().filter_map(shapes::bounds);
    let footprints = state.footprints.iter().flat_map(|placed| {
        let pads = placed.pads().flat_map(|pad| pad.copper.into_iter().chain(pad.hole));
        let drawn = placed.drawings().chain(placed.texts()).flat_map(|(_, patches)| patches);
        let frame = placed.frame();
        let keepouts = placed.footprint.keepouts.iter().flat_map(|keepout| &keepout.outline);
        let corners = keepouts.map(|corner| frame.point(*corner)).chain([placed.at]);
        around(pads.chain(drawn).collect()).into_iter().chain(Bounds::of(corners))
    });
    let tracks = board.tracks.iter().map(|track| Patch::line(track.from, track.to, track.width.nm()));
    let vias = board.vias.iter().map(|via| Patch::disc(via.at, via.diameter.nm() / 2));
    let areas = board.areas.iter().filter_map(|area| Bounds::of(area.outline.iter().copied()));
    let drawings = board.drawings.iter().flat_map(|drawing| drawing.drawing.patches());
    let texts = board.texts.iter().flat_map(|text| text.text.patches("", ""));
    let rest = around(tracks.chain(vias).chain(drawings).chain(texts).collect());
    let everything = own.chain(edge).chain(footprints).chain(areas).chain(rest).reduce(Bounds::and);
    everything.unwrap_or(Bounds { min: Point::ORIGIN, max: Point::ORIGIN })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(width: i64, height: i64, at: Point) -> Option<Sheet> {
        Sheet::around(Bounds { min: at, max: at + Point::nm(width * MM, height * MM) })
    }

    #[test]
    fn a_board_lies_in_the_middle_of_a_sheet_that_is_large_enough() {
        for (width, height, paper) in
            [(0, 0, "A4"), (267, 180, "A4"), (268, 180, "A3"), (100, 800, "A0"), (1160, 1, "")]
        {
            let sheet = sheet(width, height, Point::um(-3_300, 1_700)).unwrap();
            assert_eq!(sheet.paper, paper, "{width} x {height}");
            let left = sheet.origin.x - 3_300_000;
            let upper = sheet.origin.y - 1_700_000 - height * MM;
            let free = Point::nm(sheet.width * MM - width * MM, sheet.height * MM - height * MM);
            assert!((left - free.x / 2).abs() <= MM && (upper - free.y / 2).abs() <= MM, "{width} x {height}");
            assert_eq!((sheet.origin.x % MM, sheet.origin.y % MM), (0, 0));
        }
    }

    #[test]
    fn our_origin_never_lies_in_the_corner_of_the_sheet() {
        let corner = Point::nm(-148_500_000, 105_000_000);
        assert_ne!(sheet(0, 0, corner).unwrap().origin, Point::ORIGIN);
    }

    #[test]
    fn a_board_that_reaches_too_far_has_no_sheet() {
        assert!(sheet(2_000, 1, Point::ORIGIN).is_some());
        assert!(sheet(4_000, 1, Point::ORIGIN).is_none());
    }
}
