//! Names things the way people do. Any of these names can be missing.

use allsmith_electronics_model::{AreaId, AreaKind, Length, MarkId, NetName, PadKind};
use allsmith_electronics_state::{BoardItem, FootprintOwner};

use crate::ground::Ground;

/// Of a text on the board. It is there to find it, not to read it.
const MOST_CHARS: usize = 30;
/// Of nets or layers in one sentence.
const MOST_NAMED: usize = 5;

/// Such as `+5V, GND and VCC`, or with `net` for more of them `+5V, A, B, C, GND and 3 other nets`.
pub fn listed(names: &[impl ToString], one: &str) -> String {
    let named: Vec<_> = names.iter().take(MOST_NAMED).map(ToString::to_string).collect();
    match (names.len() - named.len(), named.split_last()) {
        (0, Some((last, others))) if !others.is_empty() => format!("{} and {last}", others.join(", ")),
        (0, _) => named.join(", "),
        (1, _) => format!("{} and one other {one}", named.join(", ")),
        (more, _) => format!("{} and {more} other {one}s", named.join(", ")),
    }
}

impl Ground<'_> {
    /// Such as `the track of GND`, `pad 1 of R5 (VCC)` or `R5`.
    pub fn name(&self, item: BoardItem, net: Option<&NetName>) -> String {
        let of_net = || net.map_or_else(|| " without a net".to_owned(), |net| format!(" of {net}"));
        match item {
            BoardItem::Footprint(owner) => self.component(owner),
            BoardItem::Caption { caption, owner } => format!("the {caption} of {}", self.component(owner)),
            BoardItem::Pad { owner, .. } => {
                let number = self.pad(item).map_or("", |pad| pad.number.as_str());
                let pad = if number.is_empty() { "a pad".to_owned() } else { format!("pad {number}") };
                let net = net.map_or_else(String::new, |net| format!(" ({net})"));
                format!("{pad} of {}{net}", self.component(owner))
            }
            BoardItem::Track(_) => format!("the track{}", of_net()),
            BoardItem::Via(_) => format!("the via{}", of_net()),
            BoardItem::Drawing(_) => format!("the drawing{}", of_net()),
            BoardItem::Text(id) => self.text(id),
            BoardItem::Area(id) => self.area(id),
        }
    }

    /// The same for copper. What a footprint draws is not the whole component.
    pub fn name_of_copper(&self, item: BoardItem, net: Option<&NetName>) -> String {
        match item {
            BoardItem::Footprint(owner) => format!("a drawing of {}", self.component(owner)),
            _ => self.name(item, net),
        }
    }

    /// The same for the hole of a pad or via.
    pub fn name_of_hole(&self, item: BoardItem, net: Option<&NetName>) -> String {
        match (item, self.pad(item)) {
            (BoardItem::Pad { owner, .. }, Some(pad)) if pad.kind == PadKind::Hole => {
                format!("a hole of {}", self.component(owner))
            }
            _ => format!("the hole of {}", self.name(item, net)),
        }
    }

    pub fn component(&self, owner: FootprintOwner) -> String {
        match self.footprint(owner) {
            Some(footprint) if !footprint.reference.is_empty() => footprint.reference.clone(),
            Some(footprint) if !footprint.footprint.name.is_empty() => format!("a {}", footprint.footprint.name),
            _ => "a component without a reference".to_owned(),
        }
    }

    pub fn area(&self, id: AreaId) -> String {
        let area = self.state.board.areas.iter().find(|area| area.id == id);
        let name = area.map(|area| area.name.as_str()).filter(|name| !name.is_empty());
        let (kind, net) = match area.map(|area| &area.kind) {
            Some(AreaKind::Keepout { .. }) => ("keep-out area", None),
            Some(AreaKind::Copper { net, .. }) => ("copper area", net.as_ref()),
            None => ("area", None),
        };
        match (name, net) {
            (Some(name), Some(net)) => format!("the {kind} {name} ({net})"),
            (Some(name), None) => format!("the {kind} {name}"),
            (None, Some(net)) => format!("the {kind} of {net}"),
            (None, None) => format!("a {kind} without a name"),
        }
    }

    fn text(&self, id: MarkId) -> String {
        let text = self.state.board.texts.iter().find(|text| text.id == id).map_or("", |text| text.text.text.trim());
        let line = text.lines().next().unwrap_or_default();
        let start: String = line.chars().take(MOST_CHARS).collect();
        let more = if start.len() < text.len() { "…" } else { "" };
        format!("the text \"{start}{more}\"")
    }
}

/// Such as `0.12 mm`.
pub fn mm(length: Length) -> String {
    format!("{} mm", length.mm())
}

/// The same for something measured, which is never known better than to a micrometre.
pub fn about(length: Length) -> String {
    mm(Length::from_nm((length.nm() + 500).div_euclid(1_000) * 1_000))
}
