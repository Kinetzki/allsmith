//! Components that take each other's room.

use allsmith_electronics_model::Layer;
use allsmith_electronics_state::{BoardItem, BoardRule};

use crate::{
    courtyard::{Courtyard, SHRINK},
    findings::{Finding, Findings, MOST_COUNTED},
    ground::Ground,
};

pub fn check(ground: &Ground, findings: &mut Findings) {
    let mut courtyards: Vec<&Courtyard> = Vec::new();
    for courtyard in ground.courtyards() {
        match courtyard {
            Ok(courtyard) => courtyards.push(courtyard),
            Err(malformed) => findings.add(BoardRule::MalformedCourtyard, || Finding {
                items: vec![BoardItem::Footprint(malformed.owner)],
                at: malformed.at,
                layer: Some(Layer::Courtyard(malformed.side)),
                sizes: None,
                text: format!("the courtyard of {} {}", ground.component(malformed.owner), malformed.reason),
            }),
        }
    }
    let mut count = 0;
    for (index, own) in courtyards.iter().enumerate() {
        for other in &courtyards[index + 1..] {
            if own.side != other.side || !own.bounds.overlaps(&other.bounds) {
                continue;
            }
            let Some(at) = own.shares(other, 2.0 * SHRINK) else { continue };
            findings.add(BoardRule::CourtyardsOverlap, || Finding {
                items: vec![BoardItem::Footprint(own.owner), BoardItem::Footprint(other.owner)],
                at,
                layer: Some(Layer::Courtyard(own.side)),
                sizes: None,
                text: format!("{} and {} overlap", ground.component(own.owner), ground.component(other.owner)),
            });
            count += 1;
            if count == MOST_COUNTED {
                return findings.cut_short(BoardRule::CourtyardsOverlap);
            }
        }
    }
}
