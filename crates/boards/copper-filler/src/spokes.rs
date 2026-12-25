use std::ops::Range;

use allsmith_electronics_model::{Angle, Bounds, PadShape, Point};
use allsmith_electronics_state::PlacedPad;

use crate::contours::cross;

/// How much further than the gap a spoke leads, as in KiCad.
const OVERLAP: i64 = 5_000;

/// A strip of copper from the middle of a pad across the gap around it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Spoke {
    strip: [Point; 4],
    /// The strip after it was made narrower on every side, as the rest of the area is.
    pub narrow: [Point; 4],
    /// The middle of the outer end, where it has to meet copper.
    pub tip: Point,
}

/// Four, or none when they would be thinner than `min_width`. `half` is how much they get narrower on every side.
pub fn spokes(placed: &PlacedPad, width: i64, gap: i64, min_width: i64, half: i64) -> Vec<Spoke> {
    let shape = &placed.pad.shape;
    let width = width.min(shape.size().smaller().nm());
    let Some(bounds) = Bounds::around(&shape.patches()).filter(|_| width >= min_width) else { return Vec::new() };
    let beyond = gap + OVERLAP + min_width / 2;
    let [across, up] = [bounds.width(), bounds.height()].map(|side| (side / 2 + beyond) as f64);
    let build = |angle: Angle| {
        let [x, y] = angle.direction();
        // They end at the box around the pad. A circle would leave far too much room in its corners.
        let is_circle = matches!(shape, PadShape::Circle { .. });
        let length = if is_circle { across } else { (across / x.abs()).min(up / y.abs()) };
        let place = |along: f64, aside: f64| {
            let [x, y] = [x * along - y * aside, y * along + x * aside];
            placed.frame.point(bounds.center() + Point::nm(x.round() as i64, y.round() as i64))
        };
        let strip = |Range { start, end }: Range<f64>, aside: f64| {
            [place(start, -aside), place(end, -aside), place(end, aside), place(start, aside)]
        };
        Spoke {
            strip: strip(0.0..length, (width / 2) as f64),
            narrow: strip(0.0..length - half as f64, (width / 2 - half) as f64),
            tip: place(length, 0.0),
        }
    };
    (0..4).map(|quarter| build(shape.spoke_angle() + Angle::from_degrees(90 * quarter))).collect()
}

impl Spoke {
    /// Where two pads stand close together, their spokes can lead into each other instead of into the area.
    pub fn meets(&self, other: &Self) -> bool {
        self.covers(other.tip) && other.covers(self.tip)
    }

    fn covers(&self, point: Point) -> bool {
        let sides = self.strip.iter().zip(self.strip.iter().cycle().skip(1));
        let (mut left, mut right) = (false, false);
        for (from, to) in sides {
            let turn = cross(*to - *from, point - *from);
            left |= turn > 0;
            right |= turn < 0;
        }
        // On the back of the board the strip runs the other way round.
        !(left && right)
    }

    pub fn length(&self) -> i64 {
        let [start, end, ..] = self.strip;
        start.distance(end).ceil() as i64
    }
}
