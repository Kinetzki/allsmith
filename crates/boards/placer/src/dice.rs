/// Always the same sequence of numbers.
pub struct Dice(u64);

impl Dice {
    pub fn new() -> Self {
        Self(0)
    }

    /// SplitMix64 by Sebastiano Vigna, which is in the public domain.
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// From 0 to below `count`.
    pub fn below(&mut self, count: usize) -> usize {
        ((u128::from(self.next()) * count as u128) >> 64) as usize
    }

    /// Including both ends. `low` when there is nothing between them.
    pub fn between(&mut self, low: i64, high: i64) -> i64 {
        low + self.below((high - low).max(0) as usize + 1) as i64
    }

    /// From 0 to below 1.
    pub fn share(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1_u64 << 53) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::Dice;

    #[test]
    fn t_place_01_the_numbers_are_the_published_ones() {
        // The first values of SplitMix64 for the seed 0, as printed in the documentation of several libraries.
        let mut dice = Dice::new();
        let numbers = [dice.next(), dice.next(), dice.next()];
        assert_eq!(numbers, [0xe220_a839_7b1d_cdaf, 0x6e78_9e6a_a1b9_65f4, 0x06c4_5d18_8009_454f]);
    }

    #[test]
    fn t_place_01_both_ends_come_up_and_nothing_beyond_them() {
        let mut dice = Dice::new();
        let rolls: Vec<i64> = (0..200).map(|_| dice.between(-1, 1)).collect();
        assert_eq!([rolls.iter().min(), rolls.iter().max()], [Some(&-1), Some(&1)]);
        assert_eq!(dice.between(5, 3), 5);
        assert!((0..200).map(|_| dice.share()).all(|share| (0.0..1.0).contains(&share)));
    }
}
