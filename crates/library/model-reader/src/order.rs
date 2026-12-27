//! Puts things behind those that they need.

use std::collections::BTreeMap;

/// How much of a circle is told.
const MAX_WAY: usize = 10;

pub struct Order<T> {
    pub sorted: Vec<T>,
    /// Those that need something that needs them, with the way there.
    pub circles: BTreeMap<T, Vec<T>>,
}

/// Does not call itself, because a file may have any number of things in a row.
pub fn in_order<T: Copy + Ord>(things: impl IntoIterator<Item = T>, needed: impl Fn(T) -> Vec<T>) -> Order<T> {
    let mut order = Order { sorted: Vec::new(), circles: BTreeMap::new() };
    let mut is_sorted = BTreeMap::new();
    for thing in things {
        if is_sorted.contains_key(&thing) {
            continue;
        }
        is_sorted.insert(thing, false);
        let mut way = vec![(thing, needed(thing).into_iter())];
        while let Some((current, rest)) = way.last_mut() {
            let current = *current;
            let Some(next) = rest.next() else {
                way.pop();
                is_sorted.insert(current, true);
                order.sorted.push(current);
                continue;
            };
            match is_sorted.get(&next) {
                Some(true) => {}
                Some(false) => {
                    order.circles.entry(current).or_insert_with(|| {
                        let back = way.iter().rev().map(|(thing, _)| *thing).take_while(|thing| *thing != next);
                        let mut circle = vec![next];
                        circle.extend(back.take(MAX_WAY));
                        circle.push(next);
                        circle.reverse();
                        circle
                    });
                }
                None => {
                    is_sorted.insert(next, false);
                    way.push((next, needed(next).into_iter()));
                }
            }
        }
    }
    order
}
