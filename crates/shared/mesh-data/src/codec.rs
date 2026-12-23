//! Little-endian layout: magic, body count, then each body's id, transform, color and arrays.
//! Every array is a `u32` element count followed by 4-byte elements.

use thiserror::Error;

use crate::{IndexRange, Mesh, SceneBody};

const MAGIC: &[u8; 4] = b"ASM1";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DecodeError {
    #[error("not a scene buffer")]
    BadMagic,
    #[error("the scene buffer ends early")]
    Truncated,
    #[error("a body id is not valid UTF-8")]
    BadId,
}

pub fn encode_scene(bodies: &[SceneBody]) -> Vec<u8> {
    let mut out = Vec::from(MAGIC);
    put_u32(&mut out, bodies.len() as u32);
    for body in bodies {
        let id_words = body.id.len().div_ceil(4);
        put_u32(&mut out, body.id.len() as u32);
        out.extend_from_slice(body.id.as_bytes());
        out.resize(out.len() + id_words * 4 - body.id.len(), 0);
        body.transform.iter().chain(&body.color).for_each(|v| out.extend(v.to_le_bytes()));
        put_f32s(&mut out, &body.mesh.positions);
        put_f32s(&mut out, &body.mesh.normals);
        put_u32(&mut out, body.mesh.indices.len() as u32);
        body.mesh.indices.iter().for_each(|v| put_u32(&mut out, *v));
        put_ranges(&mut out, &body.mesh.faces);
        put_f32s(&mut out, &body.mesh.edge_positions);
        put_ranges(&mut out, &body.mesh.edges);
    }
    out
}

pub fn decode_scene(bytes: &[u8]) -> Result<Vec<SceneBody>, DecodeError> {
    let mut reader = Reader { bytes };
    if reader.take(4)? != MAGIC {
        return Err(DecodeError::BadMagic);
    }
    let count = reader.u32()?;
    (0..count).map(|_| reader.body()).collect()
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

    fn u32(&mut self) -> Result<u32, DecodeError> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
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

    fn body(&mut self) -> Result<SceneBody, DecodeError> {
        let id_length = self.u32()? as usize;
        let padded = id_length.checked_next_multiple_of(4).ok_or(DecodeError::Truncated)?;
        let id = std::str::from_utf8(&self.take(padded)?[..id_length]).map_err(|_| DecodeError::BadId)?;
        Ok(SceneBody {
            id: id.to_owned(),
            transform: self.floats()?,
            color: self.floats()?,
            mesh: Mesh {
                positions: self.f32s()?,
                normals: self.f32s()?,
                indices: self.words(1)?.map(u32::from_le_bytes).collect(),
                faces: self.ranges()?,
                edge_positions: self.f32s()?,
                edges: self.ranges()?,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle(id: &str) -> SceneBody {
        SceneBody {
            id: id.to_owned(),
            transform: SceneBody::IDENTITY,
            color: [0.5, 0.6, 0.7, 1.0],
            mesh: Mesh {
                positions: vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
                normals: vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0],
                indices: vec![0, 1, 2],
                faces: vec![IndexRange { start: 0, count: 3 }],
                edge_positions: vec![0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                edges: vec![IndexRange { start: 0, count: 2 }],
            },
        }
    }

    #[test]
    fn a_scene_round_trips() {
        let scene = [triangle("a"), triangle("body-ü"), triangle("")];
        assert_eq!(decode_scene(&encode_scene(&scene)).unwrap(), scene);
        assert_eq!(decode_scene(&encode_scene(&[])).unwrap(), []);
    }

    #[test]
    fn damaged_buffers_are_rejected_without_panicking() {
        let bytes = encode_scene(&[triangle("body")]);
        for length in 0..bytes.len() {
            assert_eq!(decode_scene(&bytes[..length]), Err(DecodeError::Truncated), "length {length}");
        }
        assert_eq!(decode_scene(b"nope\0\0\0\0"), Err(DecodeError::BadMagic));
        let mut huge = Vec::from(MAGIC);
        huge.extend([0xff; 8]);
        assert_eq!(decode_scene(&huge), Err(DecodeError::Truncated));
    }
}
