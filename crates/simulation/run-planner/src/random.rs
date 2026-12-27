/// SplitMix64. The same start gives the same numbers on every computer (D80).
pub struct Random(u64);

impl Random {
    /// Each run has its own, so none depends on how many parts the others vary.
    pub fn of_run(starting_number: u32, run: usize) -> Self {
        Self(u64::from(starting_number) << 32 | run as u64)
    }

    /// From -1 to 1, all equally likely.
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.0 ^ self.0 >> 30).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ mixed >> 27).wrapping_mul(0x94D0_49BB_1331_11EB);
        // As many bits as fit into the number.
        let from_zero_to_one = ((mixed ^ mixed >> 31) >> 11) as f64 / (1_u64 << 53) as f64;
        from_zero_to_one * 2.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::Random;

    #[test]
    fn the_numbers_are_spread_evenly() {
        let mut thirds = [0_u32; 3];
        for run in 0..3_000 {
            let mut random = Random::of_run(1, run);
            for number in [random.next(), random.next()] {
                assert!((-1.0..=1.0).contains(&number), "{number}");
                thirds[((number + 1.0) * 1.5) as usize] += 1;
            }
        }
        assert!(thirds.iter().all(|count| (1_880..2_120).contains(count)), "{thirds:?}");
    }
}
