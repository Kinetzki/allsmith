/// Things that are joined pair by pair, known by their position.
pub struct Union {
    /// Leads from each thing to an earlier one of its group. The first of a group leads to itself.
    earlier: Vec<usize>,
}

impl Union {
    pub fn new(count: usize) -> Self {
        Self { earlier: (0..count).collect() }
    }

    pub fn is_joined(&mut self, a: usize, b: usize) -> bool {
        self.first(a) == self.first(b)
    }

    pub fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.first(a), self.first(b));
        self.earlier[a.max(b)] = a.min(b);
    }

    /// Ordered by the first of each group, and so is every group within.
    pub fn groups(mut self) -> Vec<Vec<usize>> {
        let mut groups = vec![Vec::new(); self.earlier.len()];
        for position in 0..self.earlier.len() {
            groups[self.first(position)].push(position);
        }
        groups.retain(|group| !group.is_empty());
        groups
    }

    fn first(&mut self, mut position: usize) -> usize {
        while self.earlier[position] != position {
            // Halves the way for the next question.
            self.earlier[position] = self.earlier[self.earlier[position]];
            position = self.earlier[position];
        }
        position
    }
}
