use allsmith_electronics_model::Point;
use serde::Deserialize;
use ts_rs::TS;

/// Which of the two pieces of a track comes first.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Bend {
    /// The one along an axis.
    #[default]
    Straight,
    /// The one at 45°.
    Diagonal,
}

/// At most one along an axis and one at 45°, and none from a point to itself.
pub fn lines(from: Point, to: Point, first: Bend) -> impl Iterator<Item = [Point; 2]> {
    let way = to - from;
    let aside = way.x.abs().min(way.y.abs());
    let diagonal = Point::nm(way.x.signum() * aside, way.y.signum() * aside);
    let corner = match first {
        Bend::Straight => to - diagonal,
        Bend::Diagonal => from + diagonal,
    };
    [[from, corner], [corner, to]].into_iter().filter(|[from, to]| from != to)
}
