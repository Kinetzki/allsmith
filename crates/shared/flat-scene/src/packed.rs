//! Rows of numbers as little-endian bytes. One by one, each would be a fifth longer and much slower to read.

use serde::{Deserializer, Serializer, de::Error};

pub trait Number: Copy {
    fn bytes(self) -> [u8; 4];
    fn of(bytes: [u8; 4]) -> Self;
}

impl Number for f32 {
    fn bytes(self) -> [u8; 4] {
        self.to_le_bytes()
    }
    fn of(bytes: [u8; 4]) -> Self {
        Self::from_le_bytes(bytes)
    }
}

impl Number for u32 {
    fn bytes(self) -> [u8; 4] {
        self.to_le_bytes()
    }
    fn of(bytes: [u8; 4]) -> Self {
        Self::from_le_bytes(bytes)
    }
}

pub fn serialize<S: Serializer, T: Number, const N: usize>(rows: &[[T; N]], serializer: S) -> Result<S::Ok, S::Error> {
    let bytes: Vec<u8> = rows.iter().flatten().flat_map(|number| number.bytes()).collect();
    serializer.serialize_bytes(&bytes)
}

pub fn deserialize<'de, D: Deserializer<'de>, T: Number, const N: usize>(
    deserializer: D,
) -> Result<Vec<[T; N]>, D::Error> {
    let bytes: &[u8] = serde_bytes::deserialize(deserializer)?;
    let (words, rest) = bytes.as_chunks::<4>();
    let (rows, incomplete) = words.as_chunks::<N>();
    if !rest.is_empty() || !incomplete.is_empty() {
        return Err(D::Error::custom("a row of numbers is not complete"));
    }
    Ok(rows.iter().map(|row| row.map(T::of)).collect())
}
