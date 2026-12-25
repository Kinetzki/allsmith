use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

use thiserror::Error;

use super::{FORMAT, Index, Item, MARK, compressed::unpack};

/// Of the index or of one block. A damaged file must not make us ask for more memory than there is.
const MAX_BYTES: u32 = 100_000_000;

/// What is wrong with a packed library.
#[derive(Debug, Error)]
pub enum Damage {
    #[error("is missing")]
    Missing,
    #[error("cannot be read ({0})")]
    Unreadable(io::Error),
    #[error("belongs to another version of allsmith")]
    OtherFormat,
    #[error("is damaged")]
    Damaged,
}

impl From<io::Error> for Damage {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::NotFound => Self::Missing,
            io::ErrorKind::UnexpectedEof => Self::Damaged,
            _ => Self::Unreadable(error),
        }
    }
}

/// An opened library. It holds the index and reads the rest when it is asked for.
#[derive(Debug)]
pub struct Packed {
    pub index: Index,
    /// Where each block begins in the file.
    starts: Vec<u64>,
    blocks: Mutex<Blocks>,
}

#[derive(Debug)]
struct Blocks {
    file: File,
    /// The one that was read last. What is asked for next often lies in the same.
    last: Option<(u32, Arc<Vec<u8>>)>,
}

impl Packed {
    pub fn open(path: &Path) -> Result<Self, Damage> {
        let mut file = File::open(path)?;
        let mut mark = [0; MARK.len()];
        file.read_exact(&mut mark)?;
        if mark != MARK {
            return Err(Damage::Damaged);
        }
        if read_number(&mut file)? != FORMAT {
            return Err(Damage::OtherFormat);
        }
        let (packed, unpacked) = (read_number(&mut file)?, read_number(&mut file)?);
        let bytes = read_packed(&mut file, packed, unpacked)?;
        let index: Index = rmp_serde::from_slice(&bytes).map_err(|_| Damage::Damaged)?;
        let mut next = file.stream_position()?;
        let mut starts = Vec::with_capacity(index.blocks.len());
        for block in &index.blocks {
            starts.push(next);
            next += u64::from(block.packed);
        }
        if next != file.metadata()?.len() {
            return Err(Damage::Damaged);
        }
        Ok(Self { index, starts, blocks: Mutex::new(Blocks { file, last: None }) })
    }

    /// What KiCad says about the item.
    pub fn text(&self, item: &Item) -> Result<String, Damage> {
        let block = self.block(item.place.block)?;
        let start = item.place.start as usize;
        let text = block.get(start..start.saturating_add(item.place.length as usize)).ok_or(Damage::Damaged)?;
        String::from_utf8(text.to_vec()).map_err(|_| Damage::Damaged)
    }

    fn block(&self, number: u32) -> Result<Arc<Vec<u8>>, Damage> {
        let mut blocks = self.blocks.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((last, block)) = &blocks.last
            && *last == number
        {
            return Ok(block.clone());
        }
        let at = number as usize;
        let (sizes, start) = self.index.blocks.get(at).zip(self.starts.get(at)).ok_or(Damage::Damaged)?;
        blocks.file.seek(SeekFrom::Start(*start))?;
        let block = Arc::new(read_packed(&mut blocks.file, sizes.packed, sizes.unpacked)?);
        blocks.last = Some((number, block.clone()));
        Ok(block)
    }
}

fn read_number(file: &mut File) -> io::Result<u32> {
    let mut bytes = [0; size_of::<u32>()];
    file.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

fn read_packed(file: &mut File, packed: u32, unpacked: u32) -> Result<Vec<u8>, Damage> {
    if u64::from(packed) > file.metadata()?.len() || packed.max(unpacked) > MAX_BYTES {
        return Err(Damage::Damaged);
    }
    let mut bytes = vec![0; packed as usize];
    file.read_exact(&mut bytes)?;
    unpack(&bytes, unpacked as usize).ok_or(Damage::Damaged)
}
