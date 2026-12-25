use std::{borrow::Cow, collections::HashMap};

use allsmith_mesh_data::SceneShape;

const COLOR_OF_THE_BODY: [u8; 4] = [0; 4];

/// The mesh of a shape as the graphics device needs it, where a colour belongs to a vertex and not to a face.
pub(super) struct Vertices<'a> {
    pub positions: Cow<'a, [f32]>,
    pub normals: Cow<'a, [f32]>,
    pub indices: Cow<'a, [u32]>,
    /// sRGB. The last byte is 255 where a face has a colour of its own, and 0 where it has that of the body.
    pub colors: Vec<[u8; 4]>,
}

impl<'a> Vertices<'a> {
    /// The shape must be a checked one. A vertex between faces of different colours is there once for each of them.
    pub fn of(shape: &'a SceneShape) -> Self {
        let mesh = shape.mesh();
        let mut vertices = Self {
            positions: Cow::Borrowed(&mesh.positions),
            normals: Cow::Borrowed(&mesh.normals),
            indices: Cow::Borrowed(&mesh.indices),
            colors: vec![COLOR_OF_THE_BODY; mesh.positions.len() / 3],
        };
        if !shape.colors().is_empty() {
            vertices.color(&colors_of_triangles(shape));
        }
        vertices
    }

    fn color(&mut self, triangles: &[[u8; 4]]) {
        let mut is_colored = vec![false; self.colors.len()];
        let mut doubles = HashMap::new();
        for corner in 0..self.indices.len() {
            let (vertex, color) = (self.indices[corner], triangles[corner / 3]);
            let index = vertex as usize;
            if !is_colored[index] {
                is_colored[index] = true;
                self.colors[index] = color;
            } else if self.colors[index] != color {
                let double = *doubles.entry((vertex, color)).or_insert_with(|| {
                    for values in [&mut self.positions, &mut self.normals] {
                        values.to_mut().extend_from_within(index * 3..index * 3 + 3);
                    }
                    self.colors.push(color);
                    (self.colors.len() - 1) as u32
                });
                self.indices.to_mut()[corner] = double;
            }
        }
    }
}

/// Where faces overlap, the last one counts, as it does for picking.
fn colors_of_triangles(shape: &SceneShape) -> Vec<[u8; 4]> {
    let mesh = shape.mesh();
    let mut colors = vec![COLOR_OF_THE_BODY; mesh.indices.len() / 3];
    for (face, [red, green, blue]) in mesh.faces.iter().zip(shape.colors()) {
        let first = face.start as usize / 3;
        colors[first..first + face.count as usize / 3].fill([*red, *green, *blue, 255]);
    }
    colors
}

#[cfg(test)]
mod tests {
    use allsmith_mesh_data::{IndexRange, Mesh};

    use super::*;

    const RED: [u8; 3] = [255, 0, 0];
    const BLUE: [u8; 3] = [0, 0, 255];

    /// A row of triangles, each of which shares two vertices with the next one, and a face for every one but the last.
    fn strip(colors: Vec<[u8; 3]>) -> SceneShape {
        let count = colors.len() as u32 + 1;
        let mesh = Mesh {
            positions: (0..count + 2).flat_map(|vertex| [vertex as f32, (vertex % 2) as f32, 0.0]).collect(),
            normals: (0..count + 2).flat_map(|vertex| [0.0, vertex as f32, 1.0]).collect(),
            indices: (0..count).flat_map(|triangle| [triangle, triangle + 1, triangle + 2]).collect(),
            faces: (0..count - 1).map(|face| IndexRange { start: face * 3, count: 3 }).collect(),
            ..Mesh::default()
        };
        SceneShape::new(mesh, colors)
    }

    #[test]
    fn vertices_between_faces_of_different_colours_are_doubled_and_no_others() {
        let shape = strip(vec![RED, RED, BLUE]);
        let vertices = Vertices::of(&shape);
        // The third face shares vertices 2 and 3 with red ones. The last triangle has no face; it shares 3 and 4.
        assert_eq!(vertices.indices[..], [0, 1, 2, 1, 2, 3, 6, 7, 4, 8, 9, 5]);
        let [red, blue, body] = [[255, 0, 0, 255], [0, 0, 255, 255], [0; 4]];
        assert_eq!(vertices.colors, [red, red, red, red, blue, body, blue, blue, body, body]);
        let of_doubles = |values: &[f32]| values[6 * 3..].to_vec();
        assert_eq!(of_doubles(&vertices.positions), [2., 0., 0., 3., 1., 0., 3., 1., 0., 4., 0., 0.]);
        assert_eq!(of_doubles(&vertices.normals), [0., 2., 1., 0., 3., 1., 0., 3., 1., 0., 4., 1.]);
    }

    #[test]
    fn a_shape_without_colours_of_its_own_is_taken_as_it_is() {
        let mut shape = strip(vec![RED, BLUE]);
        shape = SceneShape::new(shape.mesh().clone(), Vec::new());
        let vertices = Vertices::of(&shape);
        assert!(matches!(vertices.positions, Cow::Borrowed(_)) && matches!(vertices.indices, Cow::Borrowed(_)));
        assert_eq!(vertices.colors, [[0; 4]; 5]);
    }
}
