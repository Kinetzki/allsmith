use std::collections::HashMap;

use allsmith_kernel_proto::Polyline;
use allsmith_occt_bridge::Stretch;

/// Makes one line of the stretches of an edge or outline that meet, so that its dashes run on.
pub fn joined(stretches: &[Stretch]) -> Vec<Polyline> {
    stretches.chunk_by(|a, b| a.owner == b.owner).flat_map(lines_of).collect()
}

/// Ends that lie in the same cell of a millionth of a millimetre meet.
fn cell(at: [f64; 2]) -> [i64; 2] {
    at.map(|value| (value * 1e6).round() as i64)
}

fn lines_of(stretches: &[Stretch]) -> Vec<Polyline> {
    let mut meeting: HashMap<[i64; 2], Vec<usize>> = HashMap::new();
    for (index, stretch) in stretches.iter().enumerate() {
        for end in [stretch.from, stretch.to] {
            meeting.entry(cell(end)).or_default().push(index);
        }
    }
    let is_loose = |at: [f64; 2]| meeting[&cell(at)].len() == 1;
    let forward = |(index, stretch): (usize, &Stretch)| (index, [stretch.from, stretch.to]);
    let from_a_loose_end = |(index, stretch): (usize, &Stretch)| match [stretch.from, stretch.to] {
        [from, to] if is_loose(from) => Some((index, [from, to])),
        [from, to] if is_loose(to) => Some((index, [to, from])),
        _ => None,
    };
    // A closed line has no loose end and may begin anywhere.
    let beginnings = stretches.iter().enumerate().filter_map(from_a_loose_end);
    let beginnings = beginnings.chain(stretches.iter().enumerate().map(forward));

    let mut is_used = vec![false; stretches.len()];
    let mut lines = Vec::new();
    for (first, [from, mut last]) in beginnings {
        if is_used[first] {
            continue;
        }
        is_used[first] = true;
        let mut line = vec![from, last];
        while let Some(next) = meeting[&cell(last)].iter().copied().find(|next| !is_used[*next]) {
            is_used[next] = true;
            let Stretch { from, to, .. } = stretches[next];
            last = if cell(from) == cell(last) { to } else { from };
            line.push(last);
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stretches(owner: u32, ends: &[[f64; 4]]) -> Vec<Stretch> {
        ends.iter().map(|[x, y, to_x, to_y]| Stretch { owner, from: [*x, *y], to: [*to_x, *to_y] }).collect()
    }

    #[test]
    fn stretches_that_meet_become_one_line_whichever_way_they_run() {
        let mixed = stretches(1, &[[2.0, 0.0, 3.0, 1.0], [0.0, 0.0, 1.0, 0.0], [2.0, 0.0, 1.0, 0.0]]);
        assert_eq!(joined(&mixed), [[[3.0, 1.0], [2.0, 0.0], [1.0, 0.0], [0.0, 0.0]]]);
    }

    #[test]
    fn a_closed_line_ends_where_it_begins() {
        let around = stretches(1, &[[0.0, 0.0, 1.0, 0.0], [1.0, 1.0, 0.0, 0.0], [1.0, 0.0, 1.0, 1.0]]);
        assert_eq!(joined(&around), [[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 0.0]]]);
    }

    #[test]
    fn what_is_apart_or_belongs_to_another_edge_stays_apart() {
        let mut all = stretches(1, &[[0.0, 0.0, 1.0, 0.0], [1.5, 0.0, 2.0, 0.0]]);
        all.extend(stretches(2, &[[2.0, 0.0, 3.0, 0.0]]));
        assert_eq!(joined(&all), [[[0.0, 0.0], [1.0, 0.0]], [[1.5, 0.0], [2.0, 0.0]], [[2.0, 0.0], [3.0, 0.0]]]);
        assert!(joined(&[]).is_empty());
    }

    /// Seen from above, two edges of a face can cross in one point.
    #[test]
    fn no_stretch_is_lost_or_drawn_twice_where_more_than_two_meet() {
        let cross =
            stretches(1, &[[0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 2.0, 2.0], [0.0, 2.0, 1.0, 1.0], [1.0, 1.0, 2.0, 0.0]]);
        let lines = joined(&cross);
        assert_eq!(lines.iter().map(|line| line.len() - 1).sum::<usize>(), 4, "{lines:?}");
    }
}
