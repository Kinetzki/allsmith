//! Journal entries as bytes: a mark, the length, a checksum of both length and text, then the text.

use crate::digest;

/// Starts with a byte that UTF-8 text never contains, so an entry's text cannot imitate a frame.
const MARK: [u8; 4] = [0xFF, b'A', b'J', 1];
const LENGTH_BYTES: usize = 4;
const CHECKSUM_BYTES: usize = 8;
const HEADER_BYTES: usize = MARK.len() + LENGTH_BYTES + CHECKSUM_BYTES;

#[derive(Debug, PartialEq, Eq)]
pub struct Decoded {
    pub entries: Vec<String>,
    /// Where the next entry belongs. Anything after it is a torn last entry.
    pub valid_length: usize,
}

/// Another entry follows an unreadable one, so this is not an interrupted write.
#[derive(Debug, PartialEq, Eq)]
pub struct Damaged {
    pub after_entries: usize,
}

/// `None` when the text is too long for a frame.
pub fn encode(entry: &str) -> Option<Vec<u8>> {
    let length = u32::try_from(entry.len()).ok()?.to_le_bytes();
    let mut frame = Vec::with_capacity(encoded_length(entry));
    frame.extend(MARK);
    frame.extend(length);
    frame.extend(checksum(length, entry.as_bytes()));
    frame.extend(entry.as_bytes());
    Some(frame)
}

pub fn encoded_length(entry: &str) -> usize {
    HEADER_BYTES + entry.len()
}

pub fn decode(bytes: &[u8]) -> Result<Decoded, Damaged> {
    let mut entries = Vec::new();
    let mut rest = bytes;
    while let Some((entry, after)) = split_frame(rest) {
        entries.push(entry.to_owned());
        rest = after;
    }
    // The mark is proof enough. Checking whole frames from every position could take hours.
    if rest.windows(MARK.len()).skip(1).any(|bytes| bytes == MARK) {
        return Err(Damaged { after_entries: entries.len() });
    }
    Ok(Decoded { entries, valid_length: bytes.len() - rest.len() })
}

fn split_frame(bytes: &[u8]) -> Option<(&str, &[u8])> {
    let rest = bytes.strip_prefix(&MARK)?;
    let (length, rest) = rest.split_first_chunk::<LENGTH_BYTES>()?;
    let (expected, rest) = rest.split_first_chunk::<CHECKSUM_BYTES>()?;
    let (text, rest) = rest.split_at_checked(usize::try_from(u32::from_le_bytes(*length)).ok()?)?;
    if checksum(*length, text) != *expected {
        return None;
    }
    Some((std::str::from_utf8(text).ok()?, rest))
}

fn checksum(length: [u8; LENGTH_BYTES], text: &[u8]) -> [u8; CHECKSUM_BYTES] {
    let mut checked = Vec::with_capacity(LENGTH_BYTES + text.len());
    checked.extend(length);
    checked.extend(text);
    let digest = digest::of_bytes(&checked);
    std::array::from_fn(|index| digest[index])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn journal(entries: &[&str]) -> Vec<u8> {
        entries.iter().flat_map(|entry| encode(entry).expect("short")).collect()
    }

    #[test]
    fn entries_come_back_in_order() {
        for entries in [vec![], vec![""], vec!["a", "", "Ø bore\n{\"x\":1}", "a"]] {
            let bytes = journal(&entries);
            let decoded = decode(&bytes).expect("undamaged");
            assert_eq!(decoded.entries, entries);
            assert_eq!(decoded.valid_length, bytes.len());
            assert_eq!(entries.iter().map(|entry| encoded_length(entry)).sum::<usize>(), bytes.len());
        }
    }

    #[test]
    fn t_store_08_a_tail_torn_at_any_byte_is_dropped() {
        let kept = journal(&["first", "second"]);
        let full = journal(&["first", "second", "third"]);
        for cut in kept.len()..full.len() {
            let expected = Decoded { entries: vec!["first".into(), "second".into()], valid_length: kept.len() };
            assert_eq!(decode(&full[..cut]), Ok(expected), "cut at {cut}");
        }
    }

    #[test]
    fn t_store_08_a_tail_whose_last_bytes_never_reached_the_disk_is_dropped() {
        let kept = journal(&["first"]);
        for written in kept.len()..journal(&["first", "second"]).len() {
            let mut bytes = journal(&["first", "second"]);
            bytes[written..].fill(0);
            assert_eq!(decode(&bytes).expect("torn, not damaged").entries, ["first"], "written up to {written}");
        }
    }

    #[test]
    fn t_store_08_damage_to_any_byte_before_the_last_entry_is_reported() {
        let first = journal(&["first"]).len();
        let second = journal(&["first", "second"]).len();
        for position in 0..second {
            let mut bytes = journal(&["first", "second", "third"]);
            bytes[position] ^= 0x40;
            let after_entries = usize::from(position >= first);
            assert_eq!(decode(&bytes), Err(Damaged { after_entries }), "damaged at {position}");
        }
    }

    #[test]
    fn an_unfinished_entry_before_a_whole_one_is_damage() {
        let mut bytes = journal(&["first"]);
        bytes.extend(&journal(&["second"])[..10]);
        bytes.extend(journal(&["third"]));
        assert_eq!(decode(&bytes), Err(Damaged { after_entries: 1 }));
    }

    /// Checking the checksum of each of these would take a time that grows with the square of their number.
    #[test]
    fn frames_made_up_to_keep_the_reader_busy_are_damage() {
        const FRAMES: usize = 4096;
        let bytes: Vec<u8> = (1..=FRAMES)
            .flat_map(|number| {
                let length = u32::try_from((FRAMES - number) * HEADER_BYTES).expect("short");
                [&MARK[..], &length.to_le_bytes(), &[0; CHECKSUM_BYTES]].concat()
            })
            .collect();
        assert_eq!(decode(&bytes), Err(Damaged { after_entries: 0 }));
    }
}
