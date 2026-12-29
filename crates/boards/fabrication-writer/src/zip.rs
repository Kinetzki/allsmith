use std::io::{self, Write};

use flate2::{Compression, write::DeflateEncoder};

use crate::{FabricationError, package::File};

const VERSION: u16 = 20;
const NO_FLAGS: u16 = 0;
const DEFLATED: u16 = 8;
const MIDNIGHT: u16 = 0;
/// The first day the format knows, instead of the real one, which would make every package different.
const FIRST_OF_1980: u16 = 1 << 5 | 1;
const NO_EXTRA_FIELDS: [u8; 2] = [0; 2];
const NO_COMMENT: [u8; 2] = [0; 2];
const NO_DISK_AND_ATTRIBUTES: [u8; 8] = [0; 8];
const ONLY_DISK: [u8; 4] = [0; 4];

/// Packs the files as PKWARE's APPNOTE describes it: each one after a header of its own, then a directory that
/// repeats the headers.
pub fn zip(files: impl IntoIterator<Item = File>) -> Result<Vec<u8>, FabricationError> {
    let mut packed = Vec::new();
    let mut directory = Vec::new();
    let mut count: u16 = 0;
    for File { name, content, .. } in files {
        let data = deflated(content.as_bytes()).map_err(|error| FabricationError::Packing(error.to_string()))?;
        let mut header = Vec::new();
        for word in [VERSION, NO_FLAGS, DEFLATED, MIDNIGHT, FIRST_OF_1980] {
            header.extend(word.to_le_bytes());
        }
        header.extend(crc32fast::hash(content.as_bytes()).to_le_bytes());
        header.extend(size(data.len())?);
        header.extend(size(content.len())?);
        header.extend(short(name.len())?);
        header.extend(NO_EXTRA_FIELDS);

        directory.extend(b"PK\x01\x02");
        directory.extend(VERSION.to_le_bytes());
        directory.extend(&header);
        directory.extend(NO_COMMENT);
        directory.extend(NO_DISK_AND_ATTRIBUTES);
        directory.extend(size(packed.len())?);
        directory.extend(name.as_bytes());

        packed.extend(b"PK\x03\x04");
        packed.extend(header);
        packed.extend(name.as_bytes());
        packed.extend(data);
        count += 1;
    }
    let start = size(packed.len())?;
    let length = size(directory.len())?;
    packed.extend(directory);
    packed.extend(b"PK\x05\x06");
    packed.extend(ONLY_DISK);
    packed.extend(count.to_le_bytes());
    packed.extend(count.to_le_bytes());
    packed.extend(length);
    packed.extend(start);
    packed.extend(NO_COMMENT);
    Ok(packed)
}

fn deflated(content: &[u8]) -> io::Result<Vec<u8>> {
    let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(content)?;
    encoder.finish()
}

fn size(length: usize) -> Result<[u8; 4], FabricationError> {
    let length = u32::try_from(length).map_err(|_| FabricationError::Packing("they are larger than 4 GB".into()))?;
    Ok(length.to_le_bytes())
}

fn short(length: usize) -> Result<[u8; 2], FabricationError> {
    let length = u16::try_from(length).map_err(|_| FabricationError::Packing("a name is too long".into()))?;
    Ok(length.to_le_bytes())
}
