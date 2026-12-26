//! Splits long lists, so that no reply outgrows what an agent can take in at once (A166).

use serde::Serialize;
use serde_json::{Value, json};

use crate::{changes::to_json, tool::Outcome};

/// Ids are the worst case with less than two bytes to a token, and a reply may have 25,000 of those.
const MAX_BYTES: usize = 40_000;

/// Adds the items from `start` on that fit to the reply, and where the next call has to go on.
pub fn add(reply: &mut Value, name: &str, items: Vec<Value>, start: usize) {
    let total = items.len();
    let mut room = MAX_BYTES.saturating_sub(reply.to_string().len());
    let (mut shown, mut next) = (Vec::new(), None);
    for (index, item) in items.into_iter().enumerate().skip(start) {
        let size = item.to_string().len();
        if size > room && !shown.is_empty() {
            next = Some(index);
            break;
        }
        room = room.saturating_sub(size);
        shown.push(if size > MAX_BYTES { json!({ "left_out": "this one is too long to show" }) } else { item });
    }
    reply[name] = Value::Array(shown);
    reply["total"] = json!(total);
    if let Some(next) = next {
        reply["next_start"] = json!(next);
    }
}

/// Adds the items that fit beside a list of those that do not, and says how many these are.
pub fn add_fitting(reply: &mut Value, name: &str, items: Vec<Value>) -> usize {
    let mut room = (MAX_BYTES - MAX_BYTES / 4).saturating_sub(reply.to_string().len());
    let fits = |item: &Value| {
        let size = item.to_string().len();
        let fits = size <= room;
        room = room.saturating_sub(size);
        fits
    };
    let shown: Vec<Value> = items.into_iter().take_while(fits).collect();
    let count = shown.len();
    reply[name] = Value::Array(shown);
    count
}

/// For a list that no later call can go on with. It takes up to a quarter of a reply.
pub fn first_of(items: &[impl Serialize]) -> Outcome {
    let mut room = MAX_BYTES / 4;
    let mut first = Vec::new();
    for item in items {
        let item = to_json(item)?;
        let size = item.to_string().len();
        if size > room {
            break;
        }
        room -= size;
        first.push(item);
    }
    Ok(json!({ "total": items.len(), "first": first }))
}

/// The same for a list that is empty as a rule.
pub fn first_if_any(items: &[impl Serialize]) -> Outcome {
    if items.is_empty() { Ok(json!([])) } else { first_of(items) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_pages(items: &[Value]) -> Vec<Vec<Value>> {
        let (mut pages, mut start) = (Vec::new(), Some(0));
        while let Some(from) = start {
            let mut reply = json!({ "name": "Main" });
            add(&mut reply, "items", items.to_vec(), from);
            assert!(reply.to_string().len() < 45_000);
            assert_eq!(reply["total"], items.len());
            pages.push(reply["items"].as_array().unwrap().clone());
            start = reply["next_start"].as_u64().map(|next| next as usize);
        }
        pages
    }

    #[test]
    fn pages_hold_everything_once_and_in_order() {
        let items: Vec<Value> = (0..5_000).map(|index| json!({ "index": index, "text": "x".repeat(20) })).collect();
        let pages = all_pages(&items);
        assert!(pages.len() > 2);
        assert_eq!(pages.concat(), items);
        assert_eq!(all_pages(&items[..3]), [&items[..3]]);
        assert_eq!(all_pages(&[]), [Vec::<Value>::new()]);
    }

    #[test]
    fn a_list_without_further_pages_says_how_long_it_is() {
        let items: Vec<String> = (0..5_000).map(|index| format!("item {index}")).collect();
        let shown = first_of(&items).unwrap();
        let first = shown["first"].as_array().unwrap();
        assert_eq!((&shown["total"], &first[0]), (&json!(5_000), &json!("item 0")));
        assert!((100..5_000).contains(&first.len()) && shown.to_string().len() < 15_000, "{}", first.len());
        assert_eq!(first_of(&items[..2]).unwrap(), json!({ "total": 2, "first": ["item 0", "item 1"] }));
    }

    #[test]
    fn an_item_that_never_fits_is_named_and_does_not_block_the_others() {
        let items = [json!("first"), json!("x".repeat(50_000)), json!("last")];
        let shown = all_pages(&items).concat();
        assert_eq!((shown.len(), &shown[0], &shown[2]), (3, &items[0], &items[2]));
        assert!(shown[1]["left_out"].is_string());
    }
}
