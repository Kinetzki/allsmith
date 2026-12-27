//! What makes a result outdated is another text (A302).

use std::sync::Arc;

use allsmith_deck_writer::write;
use allsmith_electronics_model::{Component, Page, PageId, Turn, testing::Sample};

use crate::{rc, state, switched_on, with_values};

fn text(sample: &Sample) -> String {
    write(&state(sample), &switched_on()).unwrap().text
}

#[test]
fn t_deck_14_only_what_is_simulated_changes_the_text() {
    let before = text(&rc());
    let changed = |change: fn(&mut Sample)| {
        let mut sample = rc();
        change(&mut sample);
        text(&sample)
    };
    fn resistor(sample: &mut Sample) -> &mut Component {
        Arc::make_mut(&mut sample.circuit.components[0])
    }
    type Change = fn(&mut Sample);
    let same: [(&str, Change); 5] = [
        ("moved", |sample| resistor(sample).units[0].at.y -= 50_800_000),
        ("turned", |sample| resistor(sample).units[0].turn = Turn::Half),
        ("a page more", |sample| sample.circuit.pages.push(Arc::new(Page::new(PageId::new(), "Notes")))),
        ("another title", |sample| sample.circuit.name = "Low-pass".into()),
        ("written differently", |sample| resistor(sample).value = "1000 Ω".into()),
    ];
    for (what, change) in same {
        assert_eq!(changed(change), before, "{what}");
    }

    let other = with_values(rc(), &[("R1", "2k2")]);
    assert_ne!(text(&other), before);
    assert_eq!(text(&with_values(other, &[("R1", "1k")])), before, "as if it had never been changed");
}
