//! Binary STL: an 80-byte header, a triangle count, then 50 bytes per triangle.

use allsmith_mesh_data::Mesh;
use glam::{DAffine3, Vec3};

pub type Triangle = [Vec3; 3];

/// The mesh's triangles where the placement puts them.
pub fn triangles<'a>(mesh: &'a Mesh, placement: &'a DAffine3) -> impl Iterator<Item = Triangle> + 'a {
    let corner = |index: u32| {
        let at = index as usize * 3;
        let point = Vec3::from_slice(&mesh.positions[at..at + 3]);
        placement.transform_point3(point.as_dvec3()).as_vec3()
    };
    mesh.indices.as_chunks().0.iter().map(move |ids: &[u32; 3]| ids.map(corner))
}

/// `None` when there are more triangles than the format can count.
pub fn encode(triangles: &[Triangle]) -> Option<Vec<u8>> {
    let count = u32::try_from(triangles.len()).ok()?;
    let mut out = Vec::with_capacity(84 + triangles.len() * 50);
    // A header that starts with "solid" would make readers take the file for a text STL.
    out.extend_from_slice(b"binary STL, millimetres");
    out.resize(80, 0);
    out.extend(count.to_le_bytes());
    for [a, b, c] in triangles {
        let normal = (*b - *a).cross(*c - *a).normalize_or_zero();
        for vector in [normal, *a, *b, *c] {
            vector.to_array().iter().for_each(|value| out.extend(value.to_le_bytes()));
        }
        out.extend([0, 0]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_triangle_is_written_with_its_normal() {
        let bytes = encode(&[[Vec3::ZERO, Vec3::X * 2.0, Vec3::Y * 3.0]]).unwrap();
        assert_eq!(bytes.len(), 134);
        assert!(!bytes.starts_with(b"solid"));
        assert_eq!(bytes[80..84], 1_u32.to_le_bytes());
        let float = |at: usize| f32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        let values: Vec<f32> = (0..12).map(|i| float(84 + i * 4)).collect();
        assert_eq!(values, [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 0.0, 3.0, 0.0]);
        assert_eq!(bytes[132..], [0, 0]);
    }
}
