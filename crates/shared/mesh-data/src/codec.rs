//! Little-endian layout: magic, then the shapes, each with its key, arrays and colours, then the bodies, each with its
//! id, transform, colour and the key of its shape.
//! Every array is a `u32` element count followed by its elements, which have four bytes, or eight for ranges and runs of
//! colours. Shapes and bodies start with a `u32` count, too.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use thiserror::Error;

use crate::{ColorRun, IndexRange, Mesh, SceneBody, SceneShape, ShapeKey};

const MAGIC: &[u8; 4] = b"ASM3";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DecodeError {
    #[error("not a scene buffer")]
    BadMagic,
    #[error("the scene buffer ends early")]
    Truncated,
    #[error("a body id is not valid UTF-8")]
    BadId,
    #[error("a body has a shape that is neither in the scene buffer nor known")]
    UnknownShape,
}

/// Holds every shape once, except for those that are known where the scene goes.
pub fn encode_scene(bodies: &[SceneBody], known: &HashSet<ShapeKey>) -> Vec<u8> {
    let mut sent = known.clone();
    let new = bodies.iter().map(|body| &body.shape).filter(|shape| sent.insert(shape.key()));
    let shapes: Vec<&Arc<SceneShape>> = new.collect();
    let mut out = Vec::from(MAGIC);
    put_u32(&mut out, shapes.len() as u32);
    shapes.into_iter().for_each(|shape| put_shape(&mut out, shape));
    put_u32(&mut out, bodies.len() as u32);
    bodies.iter().for_each(|body| put_body(&mut out, body));
    out
}

/// `known` finds the shapes that were left out because they were sent before.
pub fn decode_scene(
    bytes: &[u8],
    known: impl Fn(ShapeKey) -> Option<Arc<SceneShape>>,
) -> Result<Vec<SceneBody>, DecodeError> {
    let mut reader = Reader { bytes };
    if reader.take(4)? != MAGIC {
        return Err(DecodeError::BadMagic);
    }
    let mut sent = HashMap::new();
    for _ in 0..reader.u32()? {
        let shape = reader.shape()?;
        sent.insert(shape.key(), Arc::new(shape));
    }
    let shape = |key| sent.get(&key).cloned().or_else(|| known(key)).ok_or(DecodeError::UnknownShape);
    let count = reader.u32()?;
    (0..count).map(|_| reader.body(&shape)).collect()
}

fn put_shape(out: &mut Vec<u8>, shape: &SceneShape) {
    let mesh = shape.mesh();
    out.extend(shape.key().0.to_le_bytes());
    put_f32s(out, &mesh.positions);
    put_f32s(out, &mesh.normals);
    put_u32(out, mesh.indices.len() as u32);
    mesh.indices.iter().for_each(|v| put_u32(out, *v));
    put_ranges(out, &mesh.faces);
    put_f32s(out, &mesh.edge_positions);
    put_ranges(out, &mesh.edges);
    put_u32(out, shape.colors().len() as u32);
    for ColorRun { color: [red, green, blue], triangles } in shape.colors() {
        out.extend([*red, *green, *blue, 0]);
        put_u32(out, *triangles);
    }
}

fn put_body(out: &mut Vec<u8>, body: &SceneBody) {
    let id_words = body.id.len().div_ceil(4);
    put_u32(out, body.id.len() as u32);
    out.extend_from_slice(body.id.as_bytes());
    out.resize(out.len() + id_words * 4 - body.id.len(), 0);
    body.transform.iter().chain(&body.color).for_each(|v| out.extend(v.to_le_bytes()));
    out.extend(body.shape.key().0.to_le_bytes());
}

fn put_u32(out: &mut Vec<u8>, value: u32) {
    out.extend(value.to_le_bytes());
}

fn put_f32s(out: &mut Vec<u8>, values: &[f32]) {
    put_u32(out, values.len() as u32);
    values.iter().for_each(|v| out.extend(v.to_le_bytes()));
}

fn put_ranges(out: &mut Vec<u8>, ranges: &[IndexRange]) {
    put_u32(out, ranges.len() as u32);
    for range in ranges {
        put_u32(out, range.start);
        put_u32(out, range.count);
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], DecodeError> {
        let (head, tail) = self.bytes.split_at_checked(count).ok_or(DecodeError::Truncated)?;
        self.bytes = tail;
        Ok(head)
    }

    fn fixed<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        let (head, tail) = self.bytes.split_first_chunk().ok_or(DecodeError::Truncated)?;
        self.bytes = tail;
        Ok(*head)
    }

    fn u32(&mut self) -> Result<u32, DecodeError> {
        self.fixed().map(u32::from_le_bytes)
    }

    fn key(&mut self) -> Result<ShapeKey, DecodeError> {
        self.fixed().map(u64::from_le_bytes).map(ShapeKey)
    }

    /// Checks the claimed length against the remaining bytes before allocating.
    fn words(&mut self, words_per_item: usize) -> Result<impl Iterator<Item = [u8; 4]> + use<'a>, DecodeError> {
        let length = (self.u32()? as usize).checked_mul(words_per_item * 4).ok_or(DecodeError::Truncated)?;
        Ok(self.take(length)?.as_chunks().0.iter().copied())
    }

    fn f32s(&mut self) -> Result<Vec<f32>, DecodeError> {
        Ok(self.words(1)?.map(f32::from_le_bytes).collect())
    }

    fn floats<const N: usize>(&mut self) -> Result<[f32; N], DecodeError> {
        let mut out = [0.0; N];
        for value in &mut out {
            *value = f32::from_bits(self.u32()?);
        }
        Ok(out)
    }

    fn ranges(&mut self) -> Result<Vec<IndexRange>, DecodeError> {
        let words: Vec<u32> = self.words(2)?.map(u32::from_le_bytes).collect();
        Ok(words.as_chunks().0.iter().map(|&[start, count]| IndexRange { start, count }).collect())
    }

    fn shape(&mut self) -> Result<SceneShape, DecodeError> {
        let key = self.key()?;
        let mesh = Mesh {
            positions: self.f32s()?,
            normals: self.f32s()?,
            indices: self.words(1)?.map(u32::from_le_bytes).collect(),
            faces: self.ranges()?,
            edge_positions: self.f32s()?,
            edges: self.ranges()?,
        };
        let runs: Vec<[u8; 4]> = self.words(2)?.collect();
        let run = |&[[red, green, blue, _], triangles]: &[[u8; 4]; 2]| ColorRun {
            color: [red, green, blue],
            triangles: u32::from_le_bytes(triangles),
        };
        Ok(SceneShape::received(key, mesh, runs.as_chunks().0.iter().map(run).collect()))
    }

    fn body(
        &mut self,
        shape: &impl Fn(ShapeKey) -> Result<Arc<SceneShape>, DecodeError>,
    ) -> Result<SceneBody, DecodeError> {
        let id_length = self.u32()? as usize;
        let padded = id_length.checked_next_multiple_of(4).ok_or(DecodeError::Truncated)?;
        let id = std::str::from_utf8(&self.take(padded)?[..id_length]).map_err(|_| DecodeError::BadId)?;
        Ok(SceneBody {
            id: id.to_owned(),
            transform: self.floats()?,
            color: self.floats()?,
            shape: shape(self.key()?)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle(size: f32, colors: &[[u8; 3]]) -> Arc<SceneShape> {
        let mesh = Mesh {
            positions: vec![0.0, 0.0, 0.0, size, 0.0, 0.0, 0.0, size, 0.0],
            normals: vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0],
            indices: vec![0, 1, 2],
            faces: vec![IndexRange { start: 0, count: 3 }],
            edge_positions: vec![0.0, 0.0, 0.0, size, 0.0, 0.0],
            edges: vec![IndexRange { start: 0, count: 2 }],
        };
        Arc::new(SceneShape::with_face_colors(mesh, colors))
    }

    fn body(id: &str, shape: &Arc<SceneShape>) -> SceneBody {
        let id = id.to_owned();
        SceneBody { id, transform: SceneBody::IDENTITY, color: [0.5, 0.6, 0.7, 1.0], shape: Arc::clone(shape) }
    }

    fn decode(bytes: &[u8]) -> Result<Vec<SceneBody>, DecodeError> {
        decode_scene(bytes, |_| None)
    }

    #[test]
    fn a_scene_round_trips() {
        let (plain, green) = (triangle(1.0, &[]), triangle(1.0, &[[0, 128, 1]]));
        let scene = [body("a", &plain), body("body-ü", &green), body("", &plain)];
        let back = decode(&encode_scene(&scene, &HashSet::new())).unwrap();
        assert_eq!(back, scene);
        assert!(Arc::ptr_eq(&back[0].shape, &back[2].shape), "both have the same shape");
        assert_eq!(decode(&encode_scene(&[], &HashSet::new())).unwrap(), []);
    }

    #[test]
    fn a_shape_is_sent_once_and_not_at_all_when_it_is_known() {
        let (large, small) = (triangle(2.0, &[]), triangle(1.0, &[]));
        let nothing_known = HashSet::new();
        let one = encode_scene(&[body("0", &large)], &nothing_known).len();
        let bodies: Vec<_> = (0..10).map(|number| body(&number.to_string(), &large)).collect();
        let body_alone = one - encode_scene(&[], &nothing_known).len() - encoded_shape(&large);
        assert_eq!(encode_scene(&bodies, &nothing_known).len(), one + 9 * body_alone);

        let scene = [body("known", &large), body("new", &small)];
        let bytes = encode_scene(&scene, &HashSet::from([large.key()]));
        assert_eq!(decode(&bytes), Err(DecodeError::UnknownShape));
        let back = decode_scene(&bytes, |key| (key == large.key()).then(|| Arc::clone(&large))).unwrap();
        assert_eq!(back, scene);
        assert!(Arc::ptr_eq(&back[0].shape, &large));
    }

    fn encoded_shape(shape: &SceneShape) -> usize {
        let mut out = Vec::new();
        put_shape(&mut out, shape);
        out.len()
    }

    #[test]
    fn damaged_buffers_are_rejected_without_panicking() {
        let bytes = encode_scene(&[body("body", &triangle(1.0, &[[1, 2, 3]]))], &HashSet::new());
        for length in 0..bytes.len() {
            assert_eq!(decode(&bytes[..length]), Err(DecodeError::Truncated), "length {length}");
        }
        assert_eq!(decode(b"nope\0\0\0\0"), Err(DecodeError::BadMagic));
        let mut huge = Vec::from(MAGIC);
        huge.extend([0xff; 24]);
        assert_eq!(decode(&huge), Err(DecodeError::Truncated));
    }
}
