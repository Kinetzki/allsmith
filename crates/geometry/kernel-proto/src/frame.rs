//! Length-prefixed MessagePack frames for the worker's stdin and stdout.

use std::io::{self, Read, Write};

use serde::{Serialize, de::DeserializeOwned};
use thiserror::Error;

pub const MAX_FRAME_BYTES: usize = 256 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum FrameError {
    /// The other side closed the pipe between frames.
    #[error("the pipe is closed")]
    Closed,
    #[error("a frame of {0} bytes is over the limit")]
    TooLarge(usize),
    #[error("a frame could not be decoded: {0}")]
    Decode(#[from] rmp_serde::decode::Error),
    #[error("a frame could not be encoded: {0}")]
    Encode(#[from] rmp_serde::encode::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
}

pub fn write_frame(writer: &mut impl Write, message: &impl Serialize) -> Result<(), FrameError> {
    let bytes = rmp_serde::to_vec_named(message)?;
    if bytes.len() > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge(bytes.len()));
    }
    writer.write_all(&(bytes.len() as u32).to_le_bytes())?;
    writer.write_all(&bytes)?;
    writer.flush()?;
    Ok(())
}

pub fn read_frame<T: DeserializeOwned>(reader: &mut impl Read) -> Result<T, FrameError> {
    let mut length = [0; 4];
    match reader.read(&mut length)? {
        0 => return Err(FrameError::Closed),
        read => reader.read_exact(&mut length[read..])?,
    }
    let length = u32::from_le_bytes(length) as usize;
    if length > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge(length));
    }
    // Grows with the data that really arrives, so a false length cannot reserve 256 MB.
    let mut bytes = Vec::new();
    reader.take(length as u64).read_to_end(&mut bytes)?;
    if bytes.len() < length {
        return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
    }
    Ok(rmp_serde::from_slice(&bytes)?)
}

#[cfg(test)]
mod tests {
    use allsmith_doc_model::{
        BodyOperation, EntityId, ExtrudeDirection, Feature, FeatureId, FeatureKind, PlaneRef, Sketch, SketchEntity,
        SketchGeometry,
    };

    use super::*;
    use crate::{KernelRequest, KernelResponse, RequestFrame, ResponseFrame, ShapeFile, StateId};

    fn build(kind: FeatureKind) -> RequestFrame {
        RequestFrame {
            id: 7,
            request: KernelRequest::Build {
                input: Some(StateId([1; 32])),
                output: StateId([2; 32]),
                feature: Box::new(Feature { id: FeatureId::new(), name: "Box".into(), kind }),
                import: Some(vec![1, 2, 3]),
            },
        }
    }

    #[test]
    fn tagged_document_types_round_trip() {
        let extrude = FeatureKind::Extrude {
            sketch: FeatureId::new(),
            distance: 10.0,
            direction: ExtrudeDirection::Symmetric,
            operation: BodyOperation::Cut { target: None },
        };
        let sketch = FeatureKind::Sketch {
            sketch: Sketch {
                plane: PlaneRef::Xy { offset: 1.5 },
                entities: vec![SketchEntity {
                    id: EntityId::new(),
                    construction: false,
                    geometry: SketchGeometry::Point { at: [1.0, 2.0] },
                }],
                constraints: vec![],
            },
        };
        for frame in [build(extrude), build(sketch)] {
            let mut pipe = Vec::new();
            write_frame(&mut pipe, &frame).unwrap();
            assert_eq!(read_frame::<RequestFrame>(&mut pipe.as_slice()).unwrap(), frame);
        }
    }

    /// As a list of numbers every byte from 128 on would take two.
    #[test]
    fn files_cross_the_pipe_byte_by_byte() {
        let file = vec![0xff; 10_000];
        let load =
            |shape| RequestFrame { id: 7, request: KernelRequest::LoadShape { output: StateId([1; 32]), shape } };
        for frame in [
            load(ShapeFile::Step { file: file.clone(), scale: [1.0, -2.0, 0.5] }),
            load(ShapeFile::Prepared(file.clone())),
        ] {
            let mut pipe = Vec::new();
            write_frame(&mut pipe, &frame).unwrap();
            assert!(pipe.len() < 10_200, "{} bytes", pipe.len());
            assert_eq!(read_frame::<RequestFrame>(&mut pipe.as_slice()).unwrap(), frame);
        }
        for prepared in [Some(file), None] {
            let size = prepared.as_ref().map_or(0, Vec::len);
            let mesh = Default::default();
            let shape = KernelResponse::Shape { mesh, colors: vec![[1, 2, 255]], prepared, left_out: 3 };
            let (mut pipe, frame) = (Vec::new(), ResponseFrame { id: 7, result: Ok(shape) });
            write_frame(&mut pipe, &frame).unwrap();
            assert!(pipe.len() < size + 200, "{} bytes", pipe.len());
            assert_eq!(read_frame::<ResponseFrame>(&mut pipe.as_slice()).unwrap(), frame);
        }
    }

    #[test]
    fn damaged_frames_are_errors() {
        let read = |bytes: &[u8]| read_frame::<RequestFrame>(&mut &bytes[..]);
        assert!(matches!(read(&[]), Err(FrameError::Closed)));
        assert!(matches!(read(&[9, 0]), Err(FrameError::Io(_))));
        assert!(matches!(read(&[9, 0, 0, 0, 1]), Err(FrameError::Io(_))));
        assert!(matches!(read(&[0xff; 8]), Err(FrameError::TooLarge(_))));
        assert!(matches!(read(&[2, 0, 0, 0, 0xc1, 0xc1]), Err(FrameError::Decode(_))));
    }
}
