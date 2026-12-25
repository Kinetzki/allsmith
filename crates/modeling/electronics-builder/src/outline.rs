//! Finds the edge of a board: in the sketch that it follows, or in what is drawn on its edge layer.

mod joined;
mod names;
mod piece;

use allsmith_doc_model::{Feature, FeatureId, PartId, Project, Sketch};
use allsmith_electronics_model::{BoardOutline, Bounds, Frame, Layer, Point};
use allsmith_electronics_state::{Outline, PlacedFootprint};
use allsmith_sketch_outline::{Loop, Region};

use self::{
    joined::{Ring, joined},
    names::Names,
    piece::Piece,
};

/// Gives a sketch of a part as its constraints hold it, or says why it could not be built.
pub type SolveSketch<'a> = &'a dyn Fn(PartId, &Feature) -> Result<Sketch, String>;

/// The loops of the sketch that a board follows, or why it gives none.
pub type Drawn = Result<Vec<Ring>, String>;

/// An outline in exact curves, or why the board cannot be a solid body.
pub type Curves = Result<Region, String>;

/// The edge of a board in both forms that are needed.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    /// In straight pieces, for everything flat.
    pub outline: Outline,
    pub curves: Curves,
}

/// `None` for a board that follows no sketch.
pub fn from_sketch(project: &Project, outline: &BoardOutline, solve: SolveSketch<'_>) -> Option<Drawn> {
    let BoardOutline::Sketch { part, sketch } = outline else { return None };
    Some(drawn(project, *part, *sketch, solve))
}

fn drawn(project: &Project, part: PartId, sketch: FeatureId, solve: SolveSketch<'_>) -> Drawn {
    let features = &project.part(part).ok_or("the part with its sketch was deleted")?.features;
    let feature = features.iter().find(|feature| feature.id == sketch).ok_or("its sketch was deleted")?;
    let sketch = solve(part, feature).map_err(|reason| format!("its sketch cannot be built: {reason}"))?;
    let region = allsmith_sketch_outline::outline(&sketch).map_err(|error| error.to_string())?;
    let rings: Option<_> = std::iter::once(&region.edge).chain(&region.cutouts).map(Ring::of_sketch).collect();
    rings.ok_or_else(|| "the sketch reaches further than 1 m from its origin".to_owned())
}

/// The edge is the loop around all others, which are cut out of it. Edge lines inside footprints belong to it, too.
pub fn edge(own: &BoardOutline, drawn: Option<&Drawn>, footprints: &[PlacedFootprint]) -> Edge {
    let mut rings = match drawn {
        Some(Err(reason)) => return missing(reason),
        Some(Ok(rings)) => rings.clone(),
        None => Vec::new(),
    };
    let mut names = Names::default();
    let mut pieces = Vec::new();
    if let BoardOutline::Own { shapes } = own {
        pieces.extend(shapes.iter().map(|shape| Piece::new(shape, &Frame::HERE, None, &mut names)));
    }
    for footprint in footprints.iter().filter(|footprint| footprint.is_placed) {
        let frame = footprint.frame();
        let drawings = footprint.footprint.drawings.iter().filter(|drawing| drawing.layer == Layer::Edge);
        pieces.extend(drawings.map(|drawing| Piece::new(&drawing.shape, &frame, Some(footprint.owner), &mut names)));
    }
    match joined(pieces) {
        Ok(closed) => rings.extend(closed),
        Err(end) => {
            let [x, y] = end.mm();
            return missing(&format!("it has a gap at {x}, {y} mm"));
        }
    }
    let size = |ring: &Ring| {
        let bounds = Bounds::of(ring.path.iter().copied());
        bounds.map_or(0, |bounds| bounds.width() + bounds.height())
    };
    let Some(largest) = (0..rings.len()).max_by_key(|index| size(&rings[*index])) else {
        return missing("none has been drawn yet");
    };
    let around = rings.swap_remove(largest);
    if rings.iter().any(|cutout| cutout.path.first().is_some_and(|corner| !contains(&around.path, *corner))) {
        return missing("several shapes lie side by side");
    }
    let (cutouts, inner): (Vec<_>, Vec<_>) = rings.into_iter().map(|ring| (ring.path, ring.curves)).unzip();
    Edge { outline: Outline::Closed { edge: around.path, cutouts }, curves: region(&around.curves, inner) }
}

fn missing(reason: &str) -> Edge {
    Edge {
        outline: Outline::Missing { reason: reason.to_owned() },
        curves: Err(format!("the board has no outline: {reason}")),
    }
}

/// Everything flat puts up with an edge that crosses itself, a solid body does not.
fn region(edge: &Loop, mut cutouts: Vec<Loop>) -> Curves {
    if edge.curves.is_empty() {
        return Err("the outline of the board encloses nothing".to_owned());
    }
    cutouts.retain(|cutout| !cutout.curves.is_empty());
    let region = Region::new(edge, &cutouts);
    match region.crossing() {
        Some([x, y]) => Err(format!("the outline of the board crosses or touches itself at {x:.3}, {y:.3} mm")),
        None => Ok(region),
    }
}

/// Counts how often a line from the point to the right crosses the edge.
fn contains(edge: &[Point], point: Point) -> bool {
    let sides = edge.iter().zip(edge.iter().cycle().skip(1));
    let crossings = sides.filter(|(a, b)| {
        let (low, high) = if a.y <= b.y { (a, b) } else { (b, a) };
        let is_level = low.y <= point.y && point.y < high.y;
        let turn = i128::from(high.x - low.x) * i128::from(point.y - low.y)
            - i128::from(point.x - low.x) * i128::from(high.y - low.y);
        is_level && turn > 0
    });
    crossings.count() % 2 == 1
}
