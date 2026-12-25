//! The form in which a component's shape is kept between sessions: a mark, the version, a checksum
//! of what follows, how many shapes were left out, the number of faces and their colours, and the
//! solids with their triangles as OCCT writes them. Numbers are little-endian.

use allsmith_occt_bridge::{Meshed, OcctError, read_meshed, write_meshed};
use sha2::{Digest, Sha256};
use thiserror::Error;

const MARK: &[u8] = b"ALLSHAPE";

/// To be raised whenever reading STEP files, the choice of colours, the triangles or this layout
/// change, so that every shape is then read from its STEP file again.
const VERSION: u32 = 1;

pub struct Component {
    pub solids: Vec<Meshed>,
    /// sRGB, one for each face, solid after solid.
    pub colors: Vec<[u8; 3]>,
    /// How many shapes of the STEP file are no solids or could not be read.
    pub left_out: u32,
}

#[derive(Debug, Error)]
pub enum PreparedError {
    #[error("this is no prepared shape")]
    Foreign,
    #[error("the shape was prepared by another version of allsmith")]
    OtherVersion,
    #[error("the prepared shape is damaged")]
    Damaged,
    #[error("the prepared shape cannot be used: {0}")]
    Unusable(#[from] OcctError),
}

pub fn write(component: &Component) -> Result<Vec<u8>, OcctError> {
    let Component { solids, colors, left_out } = component;
    let solids = write_meshed(solids)?;
    let faces = colors.len() as u32;
    let content = [left_out.to_le_bytes().as_slice(), &faces.to_le_bytes(), colors.as_flattened(), &solids].concat();
    let checksum: [u8; 32] = Sha256::digest(&content).into();
    Ok([MARK, VERSION.to_le_bytes().as_slice(), &checksum, &content].concat())
}

/// OCCT trusts what it reads, so it gets to see only what `write` has written.
pub fn read(form: &[u8]) -> Result<Component, PreparedError> {
    let form = form.strip_prefix(MARK).ok_or(PreparedError::Foreign)?;
    let (version, form) = form.split_first_chunk().ok_or(PreparedError::Damaged)?;
    if u32::from_le_bytes(*version) != VERSION {
        return Err(PreparedError::OtherVersion);
    }
    let (checksum, content) = form.split_first_chunk::<32>().ok_or(PreparedError::Damaged)?;
    if Sha256::digest(content) != *checksum {
        return Err(PreparedError::Damaged);
    }
    let (left_out, content) = content.split_first_chunk().ok_or(PreparedError::Damaged)?;
    let (faces, content) = content.split_first_chunk().ok_or(PreparedError::Damaged)?;
    let colors = u32::from_le_bytes(*faces) as usize * 3;
    let (colors, solids) = content.split_at_checked(colors).ok_or(PreparedError::Damaged)?;
    Ok(Component {
        solids: read_meshed(solids)?,
        colors: colors.as_chunks().0.to_vec(),
        left_out: u32::from_le_bytes(*left_out),
    })
}
