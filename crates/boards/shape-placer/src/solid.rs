//! The surface of a shape, and what of it is near the board. Lengths are in millimetres.

use std::collections::{BTreeMap, HashMap};

use allsmith_mesh_data::Mesh;

use crate::{extent::Extent, turns::Stance};

/// Corners closer together than this are one.
pub const GRID: f64 = 1e-4;

pub struct Solid {
    corners: Vec<[f64; 3]>,
    /// Between the corners with these numbers.
    triangles: Vec<[u32; 3]>,
    /// The corners of each.
    faces: Vec<Vec<u32>>,
}

/// A foot, or a pin that is cut through.
pub struct Piece {
    pub points: Vec<[f64; 2]>,
    pub around: Extent,
}

/// Which of many things hang together.
struct Groups(Vec<u32>);

impl Solid {
    /// Faces that meet in a corner have it once each. Here they share it.
    pub fn of(mesh: &Mesh) -> Self {
        let on_grid = |corner: &[f32; 3]| corner.map(|value| (f64::from(value) / GRID).round() as i64);
        let given = mesh.positions.as_chunks::<3>().0;
        let mut places: Vec<([i64; 3], usize)> = given
            .iter()
            .enumerate()
            .filter(|(_, corner)| corner.iter().all(|value| value.is_finite()))
            .map(|(number, corner)| (on_grid(corner), number))
            .collect();
        places.sort_unstable();
        let (mut corners, mut numbers) = (Vec::new(), vec![None; given.len()]);
        let mut last = None;
        for (place, number) in places {
            if last != Some(place) {
                corners.push(place.map(|steps| steps as f64 * GRID));
                last = Some(place);
            }
            numbers[number] = Some(corners.len() as u32 - 1);
        }
        let number = |index: u32| numbers.get(index as usize).copied().flatten();
        let (mut triangles, mut groups) = (Vec::new(), Groups::new(given.len()));
        for given in mesh.indices.as_chunks::<3>().0 {
            let [Some(a), Some(b), Some(c)] = given.map(number) else { continue };
            if a != b && b != c && c != a {
                triangles.push([a, b, c]);
                groups.join(given[0], given[1]);
                groups.join(given[1], given[2]);
            }
        }
        let mut faces: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for (index, corner) in (0..).zip(&numbers) {
            if let Some(corner) = corner {
                faces.entry(groups.first(index)).or_default().push(*corner);
            }
        }
        Self { corners, triangles, faces: faces.into_values().collect() }
    }

    pub fn turned(&self, stance: &Stance) -> Self {
        let corners = self.corners.iter().map(|corner| stance.point(*corner)).collect();
        Self { corners, triangles: self.triangles.clone(), faces: self.faces.clone() }
    }

    /// The lowest one first.
    pub fn corners_by_height(&self) -> Vec<[f64; 3]> {
        let mut corners = self.corners.clone();
        corners.sort_unstable_by(|one, other| one[2].total_cmp(&other[2]));
        corners
    }

    /// The pieces of what lies between two heights.
    pub fn between(&self, low: f64, high: f64) -> Vec<Piece> {
        let is_there = |corner: u32| (low..=high).contains(&self.corners[corner as usize][2]);
        let mut groups = Groups::new(self.corners.len());
        for [a, b, c] in &self.triangles {
            for (one, other) in [(*a, *b), (*b, *c), (*c, *a)] {
                if is_there(one) && is_there(other) {
                    groups.join(one, other);
                }
            }
        }
        let there = (0..self.corners.len() as u32).filter(|corner| is_there(*corner));
        groups.pieces(there.map(|corner| {
            let [x, y, _] = self.corners[corner as usize];
            (corner, [x, y])
        }))
    }

    /// The faces that lie between two heights. A foot has one of its own even if it is flush with the body.
    pub fn faces_between(&self, low: f64, high: f64) -> Vec<Piece> {
        let corner = |number: &u32| self.corners[*number as usize];
        let is_there = |face: &&Vec<u32>| face.len() > 2 && face.iter().all(|at| (low..=high).contains(&corner(at)[2]));
        let piece = |face: &Vec<u32>| {
            let points: Vec<[f64; 2]> = face.iter().map(corner).map(|[x, y, _]| [x, y]).collect();
            Extent::around(points.iter().copied()).map(|around| Piece { points, around })
        };
        self.faces.iter().filter(is_there).filter_map(piece).collect()
    }

    /// The pieces of what a plane at this height cuts through.
    pub fn cut(&self, height: f64) -> Vec<Piece> {
        let mut edges: HashMap<[u32; 2], u32> = HashMap::new();
        let (mut points, mut links) = (Vec::new(), Vec::new());
        for triangle in &self.triangles {
            let is_above = triangle.map(|corner| self.corners[corner as usize][2] > height);
            // The corner that is alone on its side of the plane has both edges that are cut.
            let is_alone =
                |at: &usize| is_above[*at] != is_above[(at + 1) % 3] && is_above[*at] != is_above[(at + 2) % 3];
            let Some(alone) = (0..3).find(is_alone) else { continue };
            links.push([1, 2].map(|step| {
                let mut edge = [triangle[alone], triangle[(alone + step) % 3]];
                edge.sort_unstable();
                *edges.entry(edge).or_insert_with(|| {
                    points.push(self.on_edge(edge, height));
                    points.len() as u32 - 1
                })
            }));
        }
        let mut groups = Groups::new(points.len());
        links.iter().for_each(|[one, other]| groups.join(*one, *other));
        groups.pieces((0..).zip(points))
    }

    fn on_edge(&self, edge: [u32; 2], height: f64) -> [f64; 2] {
        let [from, to] = edge.map(|corner| self.corners[corner as usize]);
        let share = (height - from[2]) / (to[2] - from[2]);
        [0, 1].map(|axis| from[axis] + share * (to[axis] - from[axis]))
    }
}

impl Groups {
    fn new(count: usize) -> Self {
        Self((0..count as u32).collect())
    }

    fn first(&mut self, mut of: u32) -> u32 {
        while self.0[of as usize] != of {
            let next = self.0[self.0[of as usize] as usize];
            self.0[of as usize] = next;
            of = next;
        }
        of
    }

    fn join(&mut self, one: u32, other: u32) {
        let (one, other) = (self.first(one), self.first(other));
        self.0[one.max(other) as usize] = one.min(other);
    }

    fn pieces(&mut self, members: impl Iterator<Item = (u32, [f64; 2])>) -> Vec<Piece> {
        let mut numbers: HashMap<u32, usize> = HashMap::new();
        let mut pieces: Vec<Piece> = Vec::new();
        for (member, point) in members {
            let number = *numbers.entry(self.first(member)).or_insert(pieces.len());
            match pieces.get_mut(number) {
                Some(piece) => {
                    piece.around = piece.around.and(Extent::at(point));
                    piece.points.push(point);
                }
                None => pieces.push(Piece { points: vec![point], around: Extent::at(point) }),
            }
        }
        pieces
    }
}
