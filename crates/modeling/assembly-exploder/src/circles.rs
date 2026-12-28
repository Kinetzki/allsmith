//! Parts that lie on each other in a circle have no right order, so the least clear one gives way (A483).

use crate::order::Order;

/// Turns round what would close a circle, and says how often. Begins with the clearest orders.
pub fn without_circles(mut orders: Vec<Order>, count: usize) -> (Vec<Order>, usize) {
    orders.sort_by(|a, b| b.clarity.total_cmp(&a.clarity).then((a.low, a.high).cmp(&(b.low, b.high))));
    let mut above = Above::new(count);
    let mut turned = 0;
    let checked = orders.into_iter().map(|order| {
        let order = if above.has(order.high, order.low) {
            turned += 1;
            order.turned_round()
        } else {
            order
        };
        above.add(order.low, order.high);
        order
    });
    (checked.collect(), turned)
}

/// Which parts lie above which ones, over however many others.
struct Above {
    count: usize,
    words: usize,
    /// For each part one bit for each other one.
    bits: Vec<u64>,
}

impl Above {
    fn new(count: usize) -> Self {
        let words = count.div_ceil(64);
        Self { count, words, bits: vec![0; count * words] }
    }

    fn has(&self, low: usize, high: usize) -> bool {
        self.bits[low * self.words + high / 64] >> (high % 64) & 1 == 1
    }

    fn add(&mut self, low: usize, high: usize) {
        if self.has(low, high) {
            return;
        }
        let words = self.words;
        let row = |part: usize| part * words..(part + 1) * words;
        let mut more = self.bits[row(high)].to_vec();
        more[high / 64] |= 1 << (high % 64);
        for part in 0..self.count {
            if part == low || self.has(part, low) {
                self.bits[row(part)].iter_mut().zip(&more).for_each(|(bits, more)| *bits |= more);
            }
        }
    }
}
