//! Finds where the lists contradict themselves (A167, A185).

use std::collections::BTreeMap;

use allsmith_copper_geometry::distance;
use allsmith_doc_checks::{Check, Within, ensure, invalid};
use allsmith_electronics_model::{Bounds, Length, Patch};

use crate::{
    described::{DescribedPad, DescribedPart},
    footprint::pad,
};

pub fn check(part: &DescribedPart) -> Check {
    let has_extent = part.body.smaller() > Length::ZERO;
    ensure(has_extent, "body", "must be above 0 mm in both directions")?;
    ensure(!part.pins.is_empty(), "pins", "must hold at least one pin")?;
    let mut pins = BTreeMap::new();
    for (index, pin) in part.pins.iter().enumerate() {
        if let Some(earlier) = pins.insert(pin.number.as_str(), index) {
            let reason = format!("{} is the number of pins[{earlier}] already", pin.number);
            return Err(invalid(format!("pins[{index}].number"), reason));
        }
    }
    for (index, pad) in part.pads.iter().enumerate() {
        sizes(pad).within_item("pads", index)?;
        if !pad.number.is_empty() && !pins.contains_key(pad.number.as_str()) {
            let reason = format!("there is no pin {}", pad.number);
            return Err(invalid(format!("pads[{index}].number"), reason));
        }
    }
    let lonely = part.pins.iter().position(|pin| part.pads.iter().all(|pad| pad.number != pin.number));
    if let Some(index) = lonely {
        let reason = format!("no pad has the number {}", part.pins[index].number);
        return Err(invalid(format!("pins[{index}].number"), reason));
    }
    apart(&part.pads)
}

fn sizes(pad: &DescribedPad) -> Check {
    ensure(pad.size.smaller() > Length::ZERO, "size", "must be above 0 mm in both directions")?;
    let Some(hole) = pad.hole else { return Ok(()) };
    ensure(hole.smaller() > Length::ZERO, "hole", "must be above 0 mm in both directions")?;
    if pad.is_bare_hole() {
        return ensure(pad.number.is_empty(), "number", "a hole without copper belongs to no pin");
    }
    let leaves_copper = hole.width < pad.size.width && hole.height < pad.size.height;
    ensure(leaves_copper, "hole", "must be smaller than the pad, or just as large for a hole without copper")
}

/// Pads of different pins must not touch.
fn apart(pads: &[DescribedPad]) -> Check {
    let copper = pads.iter().enumerate().filter_map(|(index, described)| {
        let patches = pad(described).patches();
        Some((Bounds::around(&patches)?, index, patches))
    });
    let mut copper: Vec<(Bounds, usize, Vec<Patch>)> = copper.collect();
    copper.sort_by_key(|(bounds, index, _)| (bounds.min.x, *index));
    for (place, (bounds, a, patches)) in copper.iter().enumerate() {
        let near = copper[place + 1..].iter().take_while(|(other, ..)| other.min.x <= bounds.max.x);
        let others = near.filter(|(other, b, _)| pads[*a].number != pads[*b].number && bounds.overlaps(other));
        for (_, b, theirs) in others {
            if patches.iter().any(|patch| theirs.iter().any(|other| distance(patch, other) == 0.0)) {
                let (first, second) = (a.min(b), a.max(b));
                let reason = format!("lies on pads[{first}], which {}", owner(&pads[*first]));
                return Err(invalid(format!("pads[{second}].at"), reason));
            }
        }
    }
    Ok(())
}

fn owner(pad: &DescribedPad) -> String {
    if pad.number.is_empty() { "belongs to no pin".to_owned() } else { format!("belongs to pin {}", pad.number) }
}
