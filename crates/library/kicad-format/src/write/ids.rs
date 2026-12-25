//! Ids for what has one in KiCad and none in our documents.

use sha2::{Digest, Sha256};

/// Always the same for the same seed. It has the form that RFC 9562 has for ids of one's own making.
pub(super) fn derived(seed: &str) -> String {
    const VERSION: usize = 6;
    const VARIANT: usize = 8;
    let mut hex = String::with_capacity(36);
    for (index, byte) in Sha256::digest(seed.as_bytes()).into_iter().take(16).enumerate() {
        let byte = match index {
            VERSION => byte & 0x0f | 0x80,
            VARIANT => byte & 0x3f | 0x80,
            _ => byte,
        };
        if matches!(index, 4 | 6 | 8 | 10) {
            hex.push('-');
        }
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_well_formed_and_depend_on_nothing_but_their_seed() {
        let id = derived("track:1");
        assert_eq!(id, derived("track:1"));
        assert_ne!(id, derived("track:2"));
        assert_eq!((id.len(), &id[14..15]), (36, "8"));
        assert!(matches!(&id[19..20], "8" | "9" | "a" | "b"));
        assert_eq!([8, 13, 18, 23].map(|index| &id[index..=index]), ["-"; 4]);
    }
}
