use allsmith_electronics_model::{Bounds, CopperLayer, Layer, NetName, Side};
use allsmith_electronics_state::PlacedFootprint;

/// Pads that lie close together, as one rectangle, seen from the footprint.
#[derive(Debug, Clone, PartialEq)]
pub struct Strip {
    pub area: Bounds,
    /// If all of them have the same.
    pub net: Option<NetName>,
    /// Whether there is copper on the side where the footprint stands, and on the opposite one.
    pub is_on: [bool; 2],
    /// Goes through the board and is in the way of copper on every layer.
    pub is_drilled: bool,
}

/// Two strips become one when they fill at least this much of the rectangle around both.
const FILLED: f64 = 0.6;

pub fn strips(footprint: &PlacedFootprint) -> Vec<Strip> {
    let has = |layers: &[Layer], side: Side| layers.contains(&Layer::Copper(side.copper()));
    let pads = footprint.footprint.pads.iter().enumerate().filter_map(|(index, pad)| {
        let hole = pad.hole_patch();
        let copper = if pad.is_only_a_hole() { Vec::new() } else { pad.patches() };
        let area = Bounds::around(&copper).into_iter().chain(hole.iter().filter_map(|hole| hole.bounds()));
        let layers: Vec<Layer> = pad.layers.iter().collect();
        let is_drilled = hole.is_some();
        Some(Strip {
            area: area.reduce(Bounds::and)?,
            net: footprint.nets.get(index).cloned().flatten(),
            is_on: [Side::Front, Side::Back].map(|side| is_drilled || has(&layers, side)),
            is_drilled,
        })
    });
    joined(pads.collect())
}

fn joined(mut strips: Vec<Strip>) -> Vec<Strip> {
    // First along rows, then along columns, then what has come of both.
    for is_along_rows in [true, false, true, false] {
        strips.sort_by_key(|strip| {
            let Bounds { min, max } = strip.area;
            let place = if is_along_rows { [min.y, min.x, max.y, max.x] } else { [min.x, min.y, max.x, max.y] };
            (strip.is_drilled, strip.is_on, place)
        });
        let mut kept: Vec<Strip> = Vec::new();
        for strip in strips {
            match kept.last_mut() {
                Some(last) if last.fits(&strip) => last.join(strip),
                _ => kept.push(strip),
            }
        }
        strips = kept;
    }
    strips
}

impl Strip {
    fn fits(&self, other: &Self) -> bool {
        let is_alike = self.is_drilled == other.is_drilled && self.is_on == other.is_on;
        is_alike && surface(self.area) + surface(other.area) >= FILLED * surface(self.area.and(other.area))
    }

    fn join(&mut self, other: Self) {
        self.area = self.area.and(other.area);
        if self.net != other.net {
            self.net = None;
        }
    }

    /// Whether they meet copper on these outer layers. Copper that is on none of them lies inside the board.
    pub fn meets(&self, side: Side, is_on: [bool; 2]) -> bool {
        let [front, back] = match side {
            Side::Front => self.is_on,
            Side::Back => [self.is_on[1], self.is_on[0]],
        };
        self.is_drilled || (front && is_on[0]) || (back && is_on[1])
    }
}

/// Front and back, for something that reaches from one of these layers to the other.
pub fn outer_layers(reaches: impl Fn(CopperLayer) -> bool) -> [bool; 2] {
    [CopperLayer::FRONT, CopperLayer::BACK].map(reaches)
}

/// In square millimetres.
pub fn surface(bounds: Bounds) -> f64 {
    bounds.width() as f64 / 1e6 * (bounds.height() as f64 / 1e6)
}
