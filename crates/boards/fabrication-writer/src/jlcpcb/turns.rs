//! How far JLCPCB's drawing of a part has to be turned to lie on our footprint, counterclockwise.

use allsmith_electronics_model::Angle;

/// In degrees, by what the name of the footprint contains. The first that fits counts.
const SMALL: [(&str, i32); 9] = [
    ("SOT-23-6", 270),
    ("SOT-23-8", 270),
    ("SOT-363", 270),
    ("SOT-143", 270),
    ("SOT-23", 180),
    ("SOT-223", 180),
    ("SOT-89", 180),
    ("SOT-323", 180),
    ("SOT-353", 180),
];
/// The number of pins follows, sometimes after a word as in `SO-PowerPAD-8` or `S-PVQFN-N14`.
const CHIPS: [&str; 10] = ["SOIC-", "SO-", "SOP-", "QFP-", "QFN-", "QFPN-", "DFN-", "DFPN-", "SON-", "DIP-"];

/// JLCPCB publishes no list, and no rule fits every part. This one fits most of the common ones (F111, A533).
pub fn usual(footprint: &str) -> Angle {
    let small = SMALL.iter().find(|(name, _)| footprint.contains(name)).map(|(_, turn)| *turn);
    let degrees = match small {
        _ if is_drawn_by_jlcpcb(footprint) => 0,
        Some(turn) => turn,
        None if pins(footprint).is_some_and(|pins| pins > 4) => 270,
        None => 0,
    };
    Angle::from_degrees(degrees)
}

/// None if it is no number of degrees.
pub fn read(written: &str) -> Option<Angle> {
    let degrees: f64 = written.trim_end_matches('°').trim_end().parse().ok()?;
    Angle::try_from(degrees).ok()
}

/// Of a chip, as the name of its footprint says it.
fn pins(footprint: &str) -> Option<u32> {
    CHIPS.iter().find_map(|name| {
        let (_, after) = footprint.split_once(name)?;
        after.split(|letter: char| !letter.is_ascii_digit()).find(|digits| !digits.is_empty())?.parse().ok()
    })
}

/// Names in JLCPCB's library go on with the length of the part, as in `SOIC-8_L4.9-W3.9-P1.27-LS6.0-BL`.
fn is_drawn_by_jlcpcb(footprint: &str) -> bool {
    footprint.split_once("_L").is_some_and(|(_, length)| length.starts_with(|letter: char| letter.is_ascii_digit()))
}
