use std::{
    fmt,
    hash::{DefaultHasher, Hasher},
    num::ParseIntError,
    str::FromStr,
};

use crate::Mesh;

/// What a body looks like in its own space. Bodies that look the same can share one.
#[derive(Debug, Clone, PartialEq)]
pub struct SceneShape {
    mesh: Mesh,
    colors: Vec<[u8; 3]>,
    key: ShapeKey,
}

/// Stands for the content of a shape while the program runs that made it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ShapeKey(pub u64);

impl SceneShape {
    /// `colors` are sRGB, one for each face. Without any, all faces have the colour of the body.
    pub fn new(mesh: Mesh, colors: Vec<[u8; 3]>) -> Self {
        let key = ShapeKey::of(&mesh, &colors);
        Self { mesh, colors, key }
    }

    /// A shape from another program, which calls it so.
    pub(crate) fn received(key: ShapeKey, mesh: Mesh, colors: Vec<[u8; 3]>) -> Self {
        Self { mesh, colors, key }
    }

    pub fn mesh(&self) -> &Mesh {
        &self.mesh
    }

    pub fn colors(&self) -> &[[u8; 3]] {
        &self.colors
    }

    pub fn key(&self) -> ShapeKey {
        self.key
    }
}

impl ShapeKey {
    fn of(mesh: &Mesh, colors: &[[u8; 3]]) -> Self {
        let mut hasher = DefaultHasher::new();
        for floats in [&mesh.positions, &mesh.normals, &mesh.edge_positions] {
            hasher.write_usize(floats.len());
            floats.iter().for_each(|value| hasher.write_u32(value.to_bits()));
        }
        hasher.write_usize(mesh.indices.len());
        mesh.indices.iter().for_each(|index| hasher.write_u32(*index));
        for ranges in [&mesh.faces, &mesh.edges] {
            hasher.write_usize(ranges.len());
            ranges.iter().for_each(|range| hasher.write_u64(u64::from(range.start) << 32 | u64::from(range.count)));
        }
        colors.iter().for_each(|color| hasher.write(color));
        Self(hasher.finish())
    }
}

impl fmt::Display for ShapeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:016x}", self.0)
    }
}

impl FromStr for ShapeKey {
    type Err = ParseIntError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        u64::from_str_radix(text, 16).map(Self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::IndexRange;

    #[test]
    fn a_key_stands_for_everything_that_can_be_seen() {
        let mesh = Mesh {
            positions: vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            normals: vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0],
            indices: vec![0, 1, 2],
            faces: vec![IndexRange { start: 0, count: 3 }],
            edge_positions: vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            edges: vec![IndexRange { start: 0, count: 2 }],
        };
        let red = || vec![[255, 0, 0]];
        let shape = SceneShape::new(mesh.clone(), red());
        assert_eq!(shape, SceneShape::new(mesh.clone(), red()));
        let changes: [fn(&mut Mesh); 6] = [
            |mesh| mesh.positions[3] = 2.0,
            |mesh| mesh.normals[2] = -1.0,
            |mesh| mesh.indices.swap(0, 1),
            |mesh| mesh.faces[0].count = 0,
            |mesh| mesh.edge_positions[3] = 2.0,
            |mesh| mesh.edges[0].start = 1,
        ];
        let mut keys = vec![shape.key(), SceneShape::new(mesh.clone(), Vec::new()).key()];
        keys.push(SceneShape::new(mesh.clone(), vec![[0, 0, 255]]).key());
        keys.extend(changes.map(|change| {
            let mut changed = mesh.clone();
            change(&mut changed);
            SceneShape::new(changed, red()).key()
        }));
        let count = keys.len();
        keys.sort_by_key(|key| key.0);
        keys.dedup();
        assert_eq!(keys.len(), count);
    }

    #[test]
    fn a_key_can_be_written_as_text() {
        for key in [ShapeKey(0), ShapeKey(0x2f), ShapeKey(u64::MAX)] {
            assert_eq!(key.to_string().len(), 16);
            assert_eq!(key.to_string().parse(), Ok(key));
        }
        assert!("no key".parse::<ShapeKey>().is_err());
    }
}
