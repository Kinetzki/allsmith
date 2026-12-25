use allsmith_electronics_model::{Patch, Point};

use crate::{
    contours::{contours, edges},
    numbers::mm,
};

/// The most corners a polygon in an aperture may have.
const MAX_CORNERS: usize = 5_000;

/// A shape that is put down as a whole, around its own middle.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Aperture {
    /// By its diameter.
    Circle(i64),
    Rectangle([i64; 2]),
    /// A rectangle whose shorter sides are half circles.
    Obround([i64; 2]),
    /// Any other shape, as the parts it is made of.
    Parts(Vec<String>),
}

impl Aperture {
    /// None when nothing is left to put down, or when the shape has more corners than an aperture can have.
    pub fn of(surface: &[Patch]) -> Option<Self> {
        match surface {
            [patch] => simple(patch).or_else(|| in_parts(surface)),
            _ => in_parts(surface),
        }
    }

    /// The commands that define it under this number.
    pub fn definition(&self, number: usize) -> String {
        match self {
            Self::Circle(diameter) => format!("%ADD{number}C,{}*%\n", mm(*diameter)),
            Self::Rectangle([width, height]) => format!("%ADD{number}R,{}X{}*%\n", mm(*width), mm(*height)),
            Self::Obround([width, height]) => format!("%ADD{number}O,{}X{}*%\n", mm(*width), mm(*height)),
            Self::Parts(parts) => {
                format!("%AMShape{number}*\n{}*%\n%ADD{number}Shape{number}*%\n", parts.join("*\n"))
            }
        }
    }
}

/// One of the shapes that every reader knows, if the patch is one that stands upright around its middle.
fn simple(patch: &Patch) -> Option<Aperture> {
    let Patch { core, radius } = patch;
    let bounds = patch.bounds().filter(|bounds| bounds.min == -bounds.max)?;
    let size = [bounds.width(), bounds.height()];
    if size.contains(&0) {
        return None;
    }
    match core.as_slice() {
        [_] => Some(Aperture::Circle(2 * radius)),
        [from, to] if from.x == to.x || from.y == to.y => Some(Aperture::Obround(size)),
        [_, _, _, _] if *radius == 0 && bounds.corners().iter().all(|corner| core.contains(corner)) => {
            Some(Aperture::Rectangle(size))
        }
        _ => None,
    }
}

fn in_parts(surface: &[Patch]) -> Option<Aperture> {
    let mut parts = Vec::new();
    for Patch { core, radius } in surface {
        for border in contours(core) {
            if border.len() > MAX_CORNERS {
                return None;
            }
            parts.push(polygon(&border));
        }
        if *radius > 0 {
            parts.extend(core.iter().map(|corner| circle(*corner, 2 * radius)));
            parts.extend(edges(core).map(|(from, to)| line(from, to, 2 * radius)));
        }
    }
    (!parts.is_empty()).then_some(Aperture::Parts(parts))
}

fn circle(middle: Point, diameter: i64) -> String {
    format!("1,1,{},{}", mm(diameter), place(middle))
}

/// Its ends are cut off straight.
fn line(from: Point, to: Point, width: i64) -> String {
    format!("20,1,{},{},{},0", mm(width), place(from), place(to))
}

fn polygon(border: &[Point]) -> String {
    let places: Vec<_> = border.iter().chain(border.first()).map(|corner| place(*corner)).collect();
    format!("4,1,{},{},0", border.len(), places.join(","))
}

fn place(point: Point) -> String {
    format!("{},{}", mm(point.x), mm(point.y))
}
