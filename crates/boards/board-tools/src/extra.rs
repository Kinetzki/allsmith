//! What JLCPCB charges extra for, as far as a board tells it (A784). The conditions are those of its page
//! <https://jlcpcb.com/help/article/in-what-cases-will-there-be-charged-extra>.

use allsmith_board_checker::finer_than;
use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{CopperThickness, Length, Size};
use allsmith_electronics_state::BoardState;
use serde::Serialize;
use ts_rs::TS;

use crate::{
    BoardFigures,
    figures::{holes_on, size},
};

/// When the page was changed last. It was read on 2026-12-30.
const AS_OF: &str = "2026-11-10";
const NOT_JUDGED: &str = "Color, surface finish, board thickness, milled slots, V-cuts and the many cutouts of a keyboard can cost extra too.";

const SPECIAL_PRICE: Length = Length::from_um(102_000);
const SMALLEST_HOLE: Length = Length::from_um(300);
const MOST_HOLES_ON_A_SQUARE_METRE: f64 = 150_000.0;
/// 3.5 mil.
const FINEST: Length = Length::from_nm(88_900);
const SHORT: Length = Length::from_um(30_000);
const LONG: Length = Length::from_um(600_000);
/// In square millimetres.
const LARGE: f64 = 65_000.0;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ExtraCosts {
    /// The day of the list that this is from, such as `2026-11-10`.
    pub as_of: String,
    /// One sentence for each.
    pub reasons: Vec<String>,
    /// What the board does not tell, in one sentence.
    pub not_judged: String,
}

pub fn costs(state: &BoardState, copper: &Copper, figures: &BoardFigures) -> ExtraCosts {
    let mut reasons = Vec::new();
    let mut add = |applies: bool, reason: String| {
        if applies {
            reasons.push(reason);
        }
    };
    let holes: usize = figures.holes.iter().map(|hole| hole.count).sum();
    if let Some(size @ Size { width, height }) = figures.size {
        let (short, long) = (width.min(height), width.max(height));
        // Boards are paid for by the rectangle around them.
        let surface = width.mm() * height.mm();
        add(long > SPECIAL_PRICE, "It is larger than 102 by 102 mm, and only up to there is a special price.".into());
        add(surface > LARGE, "It is larger than 650 cm².".into());
        add(long >= LONG, "It is 60 cm long or longer.".into());
        add(short <= SHORT, "One side is 3 cm or shorter.".into());
        add(is_dense(holes, size), "It has more than 150,000 holes per square metre.".into());
    }
    let small: usize = figures.holes.iter().filter(|hole| hole.size.width < SMALLEST_HOLE).map(|hole| hole.count).sum();
    let are = if small == 1 { "hole is" } else { "holes are" };
    add(small > 0, format!("{small} {are} smaller than 0.3 mm."));
    let layers = figures.copper_layers;
    let is_fine = layers > 2 && finer_than(state, copper, &|_| FINEST).total > 0;
    add(is_fine, format!("Tracks or gaps are finer than 3.5 mil (0.089 mm) on a board with {layers} layers."));
    let CopperThickness { outer, inner } = state.board.copper_thickness;
    let usual = CopperThickness::USUAL;
    let is_thick = outer > usual.outer || layers > 2 && inner > usual.inner;
    add(is_thick, "Its copper is thicker than usual, which is 1 oz outside and 0.5 oz inside.".into());
    ExtraCosts { as_of: AS_OF.into(), reasons, not_judged: NOT_JUDGED.into() }
}

/// Whether the holes stand too close for the usual price once there are so many more.
pub fn becomes_dense(state: &BoardState, copper: &Copper, more: usize) -> bool {
    size(&state.outline).is_some_and(|size| is_dense(holes_on(state, copper).count() + more, size))
}

fn is_dense(holes: usize, size: Size) -> bool {
    holes as f64 > MOST_HOLES_ON_A_SQUARE_METRE * size.width.mm() * size.height.mm() / 1e6
}
