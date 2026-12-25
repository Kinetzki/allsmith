use sha2::{Digest, Sha256};
use uuid::Uuid;

/// Always the same id for the same text. Ids of holes are saved in projects, so this must never change.
pub(crate) fn id_from(text: &str) -> Uuid {
    let digest: [u8; 32] = Sha256::digest(text).into();
    Uuid::from_bytes(std::array::from_fn(|byte| digest[byte]))
}
