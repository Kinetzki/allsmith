//! What the names of KiCad's footprints and 3D shapes say.

/// Followed by a number, these say what lies below the body or how its pads are made.
const PADS: [&str; 6] = ["ep", "mask", "pad", "clearance", "ball", "layout"];
/// So do words that begin like this, whatever follows,
const VIAS_AND_VARIANTS: [&str; 3] = ["thermalvias", "handsolder", "stagger"];
/// and these by themselves.
const WORDS: [&str; 6] = ["toptented", "compact", "smdpad", "smdpads", "nsmdpad", "nsmdpads"];

/// The name of a 3D shape without what it says about the pad below, about vias and about pads that are made longer. If
/// two are equal then, the bodies are the same (A567).
pub fn of_body(file: &str) -> String {
    let name = file.rsplit(['/', '\\']).next().unwrap_or_default().to_ascii_lowercase();
    let name = [".step", ".stp", ".wrl"].iter().find_map(|ending| name.strip_suffix(ending)).unwrap_or(&name);
    let words = name.split('_').take_while(|word| !word.starts_with("fp-")).filter(|word| !is_about_pads(word));
    words.map(without_pads_below).collect::<Vec<_>>().join("_")
}

/// The first word, such as `QFN`. Footprints that share it are parts of the same kind.
pub fn kind(name: &str) -> &str {
    name.split(['-', '_']).next().unwrap_or_default()
}

fn is_about_pads(word: &str) -> bool {
    let has_number = |rest: &str| rest.starts_with(|first: char| first.is_ascii_digit());
    PADS.iter().any(|start| word.strip_prefix(start).is_some_and(has_number))
        || VIAS_AND_VARIANTS.iter().any(|start| word.starts_with(start))
        || WORDS.contains(&word)
}

/// `qfn-32-1ep` has the body of `qfn-32`.
fn without_pads_below(word: &str) -> &str {
    let count = word.strip_suffix("ep").and_then(|word| word.rsplit_once('-'));
    let is_number = |count: &str| !count.is_empty() && count.bytes().all(|digit| digit.is_ascii_digit());
    count.filter(|(_, count)| is_number(count)).map_or(word, |(name, _)| name)
}
