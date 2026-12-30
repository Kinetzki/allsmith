//! Where things can be seen. Their triangles are drawn into a picture in which every pixel knows what it shows.

use allsmith_doc_model::Point2;
use glam::{DVec2, DVec3, Vec3Swizzles, dvec2};

/// Pixels along the longer side of the picture.
const LONGER_SIDE: f64 = 2048.0;
/// What is nowhere this many pixels away from something else shows only through a gap, or as a hairline.
const LEAST_ROOM: f32 = 1.4;
/// Enough pixels around a point to tell what it lies on.
const ENOUGH_ROOM: f32 = 16.0;
/// The picture is divided into fields of this many pixels. In each of them, a thing gets one point at most.
const FIELD: usize = 64;
const DIAGONAL: f32 = std::f32::consts::SQRT_2;

/// Triangles in the coordinates of the view, whose third axis points to the viewer.
pub struct Piece {
    pub points: Vec<DVec3>,
    /// Three for each triangle, counter-clockwise when seen from outside.
    pub corners: Vec<u32>,
    pub thing: usize,
}

/// Takes away what lies on the side that `normal` points to.
pub struct Cut {
    pub normal: DVec3,
    /// Of the plane from the origin, along `normal`.
    pub offset: f64,
    /// How far triangles may be from where their surfaces touch.
    pub tolerance: f64,
}

/// For each thing, points at which it can be seen, spread over all of it that shows and not too close to its edges.
pub fn sightings(pieces: &[Piece], things: usize, cut: Option<&Cut>) -> Vec<Vec<Point2>> {
    let Some(mut picture) = Picture::around(pieces) else { return vec![Vec::new(); things] };
    for piece in pieces {
        for corners in piece.corners.as_chunks::<3>().0 {
            picture.draw(corners.map(|corner| piece.points[corner as usize]), piece.thing, cut);
        }
    }
    picture.points(things)
}

struct Picture {
    /// The outermost pixels stay empty.
    columns: usize,
    rows: usize,
    /// Of one pixel, in millimetres.
    size: f64,
    /// The lower left corner of the picture.
    low: DVec2,
    heights: Vec<f32>,
    shown: Vec<Option<u32>>,
}

impl Picture {
    fn around(pieces: &[Piece]) -> Option<Self> {
        let points = || pieces.iter().flat_map(|piece| &piece.points).map(|point| point.xy());
        let low = points().fold(DVec2::INFINITY, DVec2::min);
        let extent = points().fold(DVec2::NEG_INFINITY, DVec2::max) - low;
        let size = extent.max_element() / LONGER_SIDE;
        if !(size.is_finite() && size > 0.0) {
            return None;
        }
        let [columns, rows] = (extent / size).to_array().map(|pixels| pixels.ceil() as usize + 3);
        let pixels = columns * rows;
        let (heights, shown) = (vec![f32::NEG_INFINITY; pixels], vec![None; pixels]);
        Some(Self { columns, rows, size, low: low - size, heights, shown })
    }

    fn draw(&mut self, corners: [DVec3; 3], thing: usize, cut: Option<&Cut>) {
        let [a, b, c] = corners.map(|corner| ((corner.xy() - self.low) / self.size).extend(corner.z));
        let normal = (b - a).cross(c - a);
        let (least, most) = (a.z.min(b.z).min(c.z), a.z.max(b.z).max(c.z));
        // Where a cut goes through something, its far side shows. That side touches what lies behind it.
        let lead = cut.filter(|_| normal.z < 0.0).map_or(0.0, |cut| cut.tolerance);
        let slope = -normal.xy() / normal.z;
        for row in centres(a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y)) {
            let y = row as f64 + 0.5;
            let crossings = [[a, b], [b, c], [c, a]].into_iter().filter(|[from, to]| (from.y > y) != (to.y > y));
            let crossings = crossings.map(|[from, to]| from.x + (to.x - from.x) * (y - from.y) / (to.y - from.y));
            let (left, right) = crossings.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, r), x| (l.min(x), r.max(x)));
            for column in centres(left, right) {
                let pixel = dvec2(column as f64 + 0.5, y);
                let height = (a.z + slope.dot(pixel - a.xy())).clamp(least, most);
                let at = (self.low + pixel * self.size).extend(height);
                let is_cut_away = cut.is_some_and(|cut| cut.normal.dot(at) > cut.offset);
                let (index, height) = (row * self.columns + column, (height + lead) as f32);
                if !is_cut_away && height > self.heights[index] {
                    self.heights[index] = height;
                    self.shown[index] = Some(thing as u32);
                }
            }
        }
    }

    fn points(&self, things: usize) -> Vec<Vec<Point2>> {
        let room = self.room();
        let mut most = vec![0.0; things];
        for (shown, room) in self.shown.iter().zip(&room) {
            if let Some(thing) = shown {
                let most: &mut f32 = &mut most[*thing as usize];
                *most = most.max(*room);
            }
        }
        let enough = |most: f32| if most < LEAST_ROOM { f32::INFINITY } else { ENOUGH_ROOM.min(most / 2.0) };
        let enough: Vec<f32> = most.into_iter().map(enough).collect();

        let mut points = vec![Vec::new(); things];
        for top in (0..self.rows).step_by(FIELD) {
            for left in (0..self.columns).step_by(FIELD) {
                let mut best: Vec<(u32, usize)> = Vec::new();
                for row in top..self.rows.min(top + FIELD) {
                    for index in row * self.columns + left..row * self.columns + self.columns.min(left + FIELD) {
                        let Some(thing) = self.shown[index].filter(|thing| room[index] >= enough[*thing as usize])
                        else {
                            continue;
                        };
                        match best.iter_mut().find(|(other, _)| *other == thing) {
                            Some((_, before)) if room[*before] >= room[index] => {}
                            Some((_, before)) => *before = index,
                            None => best.push((thing, index)),
                        }
                    }
                }
                for (thing, index) in best {
                    let pixel = dvec2((index % self.columns) as f64, (index / self.columns) as f64);
                    points[thing as usize].push((self.low + (pixel + 0.5) * self.size).to_array());
                }
            }
        }
        points
    }

    /// For each pixel, how many pixels away something else begins. Seen as an octagon, not as a circle.
    fn room(&self) -> Vec<f32> {
        let mut room = vec![f32::INFINITY; self.shown.len()];
        let width = self.columns;
        let mut look_around = |index: usize, neighbors: [(usize, f32); 4]| {
            let Some(thing) = self.shown[index] else { return };
            for (neighbor, step) in neighbors {
                let beyond = if self.shown[neighbor] == Some(thing) { room[neighbor] } else { 0.0 };
                room[index] = room[index].min(beyond + step);
            }
        };
        // From the second pixel of the second row to the last but one of the last row but one.
        let inner = width + 1..self.shown.len() - width - 1;
        for index in inner.clone() {
            let below = index - width;
            look_around(index, [(index - 1, 1.0), (below - 1, DIAGONAL), (below, 1.0), (below + 1, DIAGONAL)]);
        }
        for index in inner.rev() {
            let above = index + width;
            look_around(index, [(index + 1, 1.0), (above + 1, DIAGONAL), (above, 1.0), (above - 1, DIAGONAL)]);
        }
        room
    }
}

/// The pixels whose middle lies between two places.
fn centres(from: f64, to: f64) -> std::ops::Range<usize> {
    let first = |place: f64| (place - 0.5).ceil().max(0.0) as usize;
    if from < to { first(from)..first(to) } else { 0..0 }
}
