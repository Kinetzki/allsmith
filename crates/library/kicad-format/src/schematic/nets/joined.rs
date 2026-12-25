/// Remembers what belongs together (union-find).
#[derive(Default)]
pub(in crate::schematic) struct Joined {
    parents: Vec<usize>,
}

impl Joined {
    /// Adds so many items that belong to nothing yet, and returns the first of them.
    pub fn add(&mut self, count: usize) -> usize {
        let first = self.parents.len();
        self.parents.extend(first..first + count);
        first
    }

    /// The smallest of the items that belong together with this one.
    pub fn first(&mut self, mut item: usize) -> usize {
        while self.parents[item] != item {
            self.parents[item] = self.parents[self.parents[item]];
            item = self.parents[item];
        }
        item
    }

    pub fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.first(a), self.first(b));
        self.parents[a.max(b)] = a.min(b);
    }

    pub fn join_all(&mut self, items: &[usize]) {
        for pair in items.windows(2) {
            self.join(pair[0], pair[1]);
        }
    }
}
