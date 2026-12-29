//! The copper that JLCPCB sells, and how fine it can etch it (F112). Its pages were read on 2026-12-30.

use allsmith_electronics_model::{Board, CopperLayer, Length};

/// Copper of a weight in oz/ft², and the least width of the tracks and gaps in it.
type Offer = (f64, Length);

const OUTSIDE_OF_TWO_LAYERS: &[Offer] =
    &[(1.0, um(100)), (2.0, um(160)), (2.5, um(200)), (3.5, um(250)), (4.5, um(300))];
/// One page says 0.15 mm for 2 oz and another 0.16 mm. The larger one is right either way.
const OUTSIDE_OF_MORE: &[Offer] = &[(1.0, THREE_AND_A_HALF_MIL), (2.0, um(160))];
const INSIDE: &[Offer] = &[(0.5, THREE_AND_A_HALF_MIL), (1.0, THREE_AND_A_HALF_MIL), (2.0, um(160))];
/// JLCPCB also calls it 0.09 mm, but boards are laid out for either of them.
const THREE_AND_A_HALF_MIL: Length = Length::from_nm(88_900);

/// Of 1 oz/ft², as JLCPCB counts it.
const OUNCE: f64 = 35_000.0;
/// So much thinner than the board asks for is still the same copper, because others count an ounce as 34.8 µm (A543).
const LEAST_PART: f64 = 0.95;

const fn um(um: i64) -> Length {
    Length::from_um(um)
}

/// What somebody has to choose who orders the board.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JlcpcbCopper {
    pub outer: Weight,
    /// Of boards with more than two layers.
    pub inner: Option<Weight>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Weight {
    /// In oz/ft². None when JLCPCB has nothing as thick.
    pub ounces: Option<f64>,
    /// No track and no gap in this copper can be narrower.
    pub least: Length,
}

impl JlcpcbCopper {
    pub fn of(board: &Board) -> Self {
        let (copper, has_inside) = (board.copper_thickness, board.copper_layers > 2);
        let outside = if has_inside { OUTSIDE_OF_MORE } else { OUTSIDE_OF_TWO_LAYERS };
        Self { outer: Weight::of(copper.outer, outside), inner: has_inside.then(|| Weight::of(copper.inner, INSIDE)) }
    }

    pub fn least_on(&self, layer: CopperLayer) -> Length {
        let of_layer = if layer.side().is_some() { Some(self.outer) } else { self.inner };
        of_layer.unwrap_or(self.outer).least
    }
}

impl Weight {
    /// The lightest that is as thick, or else how fine the heaviest can be.
    fn of(thickness: Length, offers: &[Offer]) -> Self {
        let is_as_thick = |ounces: f64| ounces * OUNCE >= thickness.nm() as f64 * LEAST_PART;
        let fitting = offers.iter().find(|(ounces, _)| is_as_thick(*ounces));
        let heaviest = offers.iter().map(|(_, least)| *least).max().unwrap_or(Length::ZERO);
        match fitting {
            Some((ounces, least)) => Self { ounces: Some(*ounces), least: *least },
            None => Self { ounces: None, least: heaviest },
        }
    }
}
