use allsmith_electronics_model::Point;
use allsmith_electronics_state::BoardItem;

/// A place where a line can end, and what lies there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct End {
    pub at: Point,
    pub item: BoardItem,
}

/// Copper that is joined already, with all the places where a line to it can end.
pub struct Joined {
    pub ends: Vec<End>,
    /// Of two lines of the same length, the one that leads to less of such copper is taken.
    pub is_apart: bool,
}

/// A group that no line leads to yet.
struct Waiting {
    group: usize,
    /// The shortest line to it from the groups that are joined already.
    line: Option<[End; 2]>,
    /// The square of its length, and how many of its ends are apart.
    square: f64,
    apart: u8,
}

/// Joins all groups with one line less than there are groups. Together the lines are as short as they can be.
///
/// This is Prim's algorithm: again and again, the group that is nearest to the joined ones is joined next. It looks
/// once at every pair of ends from different groups, which takes milliseconds for a net with thousands of pads.
pub fn shortest_lines(groups: &[Joined]) -> Vec<[End; 2]> {
    let mut waiting: Vec<_> =
        (1..groups.len()).map(|group| Waiting { group, line: None, square: f64::INFINITY, apart: 0 }).collect();
    let mut lines = Vec::with_capacity(waiting.len());
    let mut joined = 0;
    loop {
        for other in &mut waiting {
            other.look_from(&groups[joined], &groups[other.group]);
        }
        let by_length = |a: &Waiting, b: &Waiting| {
            a.square.total_cmp(&b.square).then(a.apart.cmp(&b.apart)).then(a.group.cmp(&b.group))
        };
        let nearest = waiting.iter().enumerate().min_by(|(_, a), (_, b)| by_length(a, b));
        let Some((position, _)) = nearest else { return lines };
        let nearest = waiting.swap_remove(position);
        joined = nearest.group;
        lines.extend(nearest.line);
    }
}

impl Waiting {
    fn look_from(&mut self, joined: &Joined, own: &Joined) {
        let apart = u8::from(joined.is_apart) + u8::from(own.is_apart);
        for from in &joined.ends {
            for to in &own.ends {
                let (x, y) = ((from.at.x - to.at.x) as f64, (from.at.y - to.at.y) as f64);
                let square = x * x + y * y;
                if square < self.square || (square == self.square && apart < self.apart) {
                    (self.line, self.square, self.apart) = (Some([*from, *to]), square, apart);
                }
            }
        }
    }
}
