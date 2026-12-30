use allsmith_drawing_exporter::{to_dxf, to_pdf};
use sha2::{Digest, Sha256};

use crate::sheets::*;

/// Files of drawings that nobody has changed stay the same, so that a comparison of two exports shows only what is
/// new. A change that is meant to alter every drawing comes with new digests.
#[test]
fn t_drawexp_11_a_sheet_of_before_is_written_with_the_same_bytes() {
    let mut sheet = plate_at(1.0);
    sheet.title_block.title = "⌀8 Größe ±0.1".to_owned();
    let digest = |bytes: Vec<u8>| Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    assert_eq!(
        [digest(to_pdf(&sheet).unwrap()), digest(to_dxf(&sheet).unwrap())],
        [
            "4ad71e5e61ba34b015cd3e1503e643c39d903f7410f98c97db8df315d1a1e960",
            "130d2ec13977598de1cacae18da73375ff840321c7e117c126e13682f5db2e9a",
        ],
    );
}
