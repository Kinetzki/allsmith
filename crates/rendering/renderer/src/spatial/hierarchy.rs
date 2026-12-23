use glam::{DVec3, Vec3};

const ITEMS_PER_LEAF: usize = 4;

/// A tree of boxes around numbered items.
pub(crate) struct Hierarchy {
    nodes: Vec<Node>,
    items: Vec<u32>,
}

struct Node {
    min: Vec3,
    max: Vec3,
    /// First entry in `items` for a leaf, otherwise the second child. The first child follows its parent.
    link: u32,
    /// Zero for a branch.
    count: u32,
}

impl Hierarchy {
    /// `boxes[i]` holds the minimum and maximum corner of item `i`.
    pub fn new(boxes: &[[Vec3; 2]]) -> Self {
        let mut tree = Self { nodes: Vec::new(), items: in_curve_order(boxes) };
        if !boxes.is_empty() {
            tree.add_node(boxes, 0, boxes.len());
        }
        tree
    }

    /// Halves the items at every level, which bounds the recursion depth. Returns the node's box.
    fn add_node(&mut self, boxes: &[[Vec3; 2]], start: usize, end: usize) -> [Vec3; 2] {
        let index = self.nodes.len();
        if end - start <= ITEMS_PER_LEAF {
            let [min, max] = self.items[start..end]
                .iter()
                .map(|item| boxes[*item as usize])
                .fold([Vec3::INFINITY, Vec3::NEG_INFINITY], surround);
            self.nodes.push(Node { min, max, link: start as u32, count: (end - start) as u32 });
            return [min, max];
        }
        let half = start.midpoint(end);
        self.nodes.push(Node { min: Vec3::ZERO, max: Vec3::ZERO, link: 0, count: 0 });
        let first = self.add_node(boxes, start, half);
        let link = self.nodes.len() as u32;
        let second = self.add_node(boxes, half, end);
        let [min, max] = surround(first, second);
        self.nodes[index] = Node { min, max, link, count: 0 };
        [min, max]
    }

    /// Finds the item with the smallest depth. `enter` gives the depth at which a box begins and
    /// `hit` the depth of an item, or nothing when it is missed.
    pub fn nearest(
        &self,
        enter: impl Fn(DVec3, DVec3) -> Option<f64>,
        hit: impl Fn(u32) -> Option<f64>,
    ) -> Option<(u32, f64)> {
        let mut best: Option<(u32, f64)> = None;
        let beats = |depth: f64, best: &Option<(u32, f64)>| best.is_none_or(|(_, nearest)| depth < nearest);
        let entry = |index: u32| {
            let node = &self.nodes[index as usize];
            enter(node.min.as_dvec3(), node.max.as_dvec3()).map(|depth| (index, depth))
        };
        let mut pending: Vec<(u32, f64)> = if self.nodes.is_empty() { None } else { entry(0) }.into_iter().collect();
        while let Some((index, depth)) = pending.pop() {
            if !beats(depth, &best) {
                continue;
            }
            let node = &self.nodes[index as usize];
            if node.count > 0 {
                for &item in self.leaf_items(node) {
                    if let Some(depth) = hit(item).filter(|depth| beats(*depth, &best)) {
                        best = Some((item, depth));
                    }
                }
                continue;
            }
            let mut children = [entry(index + 1), entry(node.link)];
            if matches!(children, [Some((_, first)), Some((_, second))] if first < second) {
                children.reverse();
            }
            pending.extend(children.into_iter().flatten());
        }
        best
    }

    /// Calls `visit` for every item whose surrounding boxes all satisfy `touches`.
    pub fn each(&self, touches: impl Fn(DVec3, DVec3) -> bool, mut visit: impl FnMut(u32)) {
        let mut pending = if self.nodes.is_empty() { Vec::new() } else { vec![0] };
        while let Some(index) = pending.pop() {
            let node = &self.nodes[index as usize];
            if !touches(node.min.as_dvec3(), node.max.as_dvec3()) {
                continue;
            }
            if node.count > 0 {
                self.leaf_items(node).iter().for_each(|item| visit(*item));
            } else {
                pending.extend([index + 1, node.link]);
            }
        }
    }

    fn leaf_items(&self, node: &Node) -> &[u32] {
        &self.items[node.link as usize..][..node.count as usize]
    }
}

fn surround([a_min, a_max]: [Vec3; 2], [b_min, b_max]: [Vec3; 2]) -> [Vec3; 2] {
    [a_min.min(b_min), a_max.max(b_max)]
}

/// Sorts items along a curve that fills space (Morton order), so that neighbours in the list are
/// close together. Far quicker to build than choosing the best split at every level.
fn in_curve_order(boxes: &[[Vec3; 2]]) -> Vec<u32> {
    const CELLS: f32 = 1023.0;
    let center = |[min, max]: [Vec3; 2]| min * 0.5 + max * 0.5;
    let [min, max] =
        boxes.iter().map(|corners| [center(*corners); 2]).fold([Vec3::INFINITY, Vec3::NEG_INFINITY], surround);
    let scale = (max - min).max(Vec3::splat(f32::MIN_POSITIVE)).recip() * CELLS;
    let mut keyed: Vec<u64> = boxes
        .iter()
        .enumerate()
        .map(|(item, corners)| {
            let cell = (center(*corners) - min) * scale;
            let key = spread_bits(cell.x as u32) << 2 | spread_bits(cell.y as u32) << 1 | spread_bits(cell.z as u32);
            u64::from(key) << 32 | item as u64
        })
        .collect();
    keyed.sort_unstable();
    keyed.into_iter().map(|entry| entry as u32).collect()
}

/// Puts two zero bits between each of the lowest ten bits.
fn spread_bits(value: u32) -> u32 {
    let mut bits = value & 0x3ff;
    bits = (bits | bits << 16) & 0x030000ff;
    bits = (bits | bits << 8) & 0x0300f00f;
    bits = (bits | bits << 4) & 0x030c30c3;
    (bits | bits << 2) & 0x09249249
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Scattered points with known positions, some of them equal.
    fn points(count: u32) -> Vec<Vec3> {
        (0..count).map(|i| Vec3::new((i * 37 % 101) as f32, (i * 53 % 97) as f32, (i * 11 % 13) as f32)).collect()
    }

    #[test]
    fn a_search_visits_exactly_the_touched_items() {
        for count in [0, 1, 4, 5, 1000] {
            let points = points(count);
            let tree = Hierarchy::new(&points.iter().map(|point| [*point; 2]).collect::<Vec<_>>());
            let mut found = Vec::new();
            tree.each(|min, _| min.x <= 20.0, |item| found.push(item));
            found.retain(|item| points[*item as usize].x <= 20.0);
            found.sort_unstable();
            let expected: Vec<u32> = (0..count).filter(|item| points[*item as usize].x <= 20.0).collect();
            assert_eq!(found, expected, "{count} points");
        }
    }

    #[test]
    fn the_nearest_item_is_found_without_testing_them_all() {
        let points = points(1000);
        let tree = Hierarchy::new(&points.iter().map(|point| [*point; 2]).collect::<Vec<_>>());
        let target = DVec3::new(50.2, 40.1, 6.3);
        let distance = |point: DVec3| point.distance(target);
        let tested = std::cell::Cell::new(0);
        let found = tree.nearest(
            |min, max| Some(distance(target.clamp(min, max))),
            |item| {
                tested.set(tested.get() + 1);
                Some(distance(points[item as usize].as_dvec3()))
            },
        );
        let expected = points.iter().map(|point| distance(point.as_dvec3())).fold(f64::INFINITY, f64::min);
        assert_eq!(found.map(|(_, distance)| distance), Some(expected));
        assert!(tested.get() < 200, "{} of 1000 items were tested", tested.get());
    }
}
