//! Names for everything on pages and boards that can be pointed at. Drawings, problems and lists share them.

use std::{fmt, str::FromStr};

use allsmith_electronics_model::{
    AreaId, Caption, ComponentId, LabelId, LooseId, MarkId, SupplyId, TrackId, ViaId, WireId,
};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PageItem {
    /// `unit` counts from 1.
    Unit {
        component: ComponentId,
        unit: u16,
    },
    /// Of a unit. It can be moved on its own.
    Caption {
        caption: Caption,
        component: ComponentId,
        unit: u16,
    },
    Pin {
        component: ComponentId,
        number: String,
    },
    Supply(SupplyId),
    Wire(WireId),
    Label(LabelId),
    Text(MarkId),
}

impl fmt::Display for PageItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unit { component, unit } => write!(f, "unit:{component}:{unit}"),
            Self::Caption { caption, component, unit } => write!(f, "{caption}:{component}:{unit}"),
            Self::Pin { component, number } => write!(f, "pin:{component}:{number}"),
            Self::Supply(id) => write!(f, "supply:{id}"),
            Self::Wire(id) => write!(f, "wire:{id}"),
            Self::Label(id) => write!(f, "label:{id}"),
            Self::Text(id) => write!(f, "text:{id}"),
        }
    }
}

/// Whose footprint lies on a board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FootprintOwner {
    Component(ComponentId),
    /// No component of the circuit stands for it.
    Loose(LooseId),
}

impl fmt::Display for FootprintOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Component(id) => write!(f, "component:{id}"),
            Self::Loose(id) => write!(f, "loose:{id}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BoardItem {
    Footprint(FootprintOwner),
    /// Of a footprint with a place on the board. It can be moved on its own.
    Caption {
        caption: Caption,
        owner: FootprintOwner,
    },
    /// `index` counts the pads of the footprint from 0, because several can share a number.
    Pad {
        owner: FootprintOwner,
        index: usize,
    },
    Track(TrackId),
    Via(ViaId),
    Area(AreaId),
    Text(MarkId),
    Drawing(MarkId),
}

impl BoardItem {
    /// The footprint that it is or belongs to.
    pub fn owner(self) -> Option<FootprintOwner> {
        match self {
            Self::Footprint(owner) | Self::Caption { owner, .. } | Self::Pad { owner, .. } => Some(owner),
            Self::Track(_) | Self::Via(_) | Self::Area(_) | Self::Text(_) | Self::Drawing(_) => None,
        }
    }
}

impl fmt::Display for BoardItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Footprint(owner) => owner.fmt(f),
            Self::Caption { caption, owner } => write!(f, "{caption}:{owner}"),
            Self::Pad { owner, index } => write!(f, "pad:{owner}:{index}"),
            Self::Track(id) => write!(f, "track:{id}"),
            Self::Via(id) => write!(f, "via:{id}"),
            Self::Area(id) => write!(f, "area:{id}"),
            Self::Text(id) => write!(f, "text:{id}"),
            Self::Drawing(id) => write!(f, "drawing:{id}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{name}` names nothing on a {place}")]
pub struct UnknownItem {
    name: String,
    place: &'static str,
}

impl FromStr for PageItem {
    type Err = UnknownItem;

    fn from_str(name: &str) -> Result<Self, UnknownItem> {
        on_page(name).ok_or_else(|| UnknownItem { name: name.to_owned(), place: "page" })
    }
}

impl FromStr for BoardItem {
    type Err = UnknownItem;

    fn from_str(name: &str) -> Result<Self, UnknownItem> {
        on_board(name).ok_or_else(|| UnknownItem { name: name.to_owned(), place: "board" })
    }
}

fn on_page(name: &str) -> Option<PageItem> {
    let (kind, id) = name.split_once(':')?;
    let unit = || {
        let (component, unit) = id.split_once(':')?;
        Some((component.parse().ok()?, unit.parse().ok()?))
    };
    if let Some(caption) = caption(kind) {
        let (component, unit) = unit()?;
        return Some(PageItem::Caption { caption, component, unit });
    }
    Some(match kind {
        "unit" => {
            let (component, unit) = unit()?;
            PageItem::Unit { component, unit }
        }
        "pin" => {
            let (component, number) = id.split_once(':')?;
            PageItem::Pin { component: component.parse().ok()?, number: number.to_owned() }
        }
        "supply" => PageItem::Supply(id.parse().ok()?),
        "wire" => PageItem::Wire(id.parse().ok()?),
        "label" => PageItem::Label(id.parse().ok()?),
        "text" => PageItem::Text(id.parse().ok()?),
        _ => return None,
    })
}

fn on_board(name: &str) -> Option<BoardItem> {
    let (kind, id) = name.split_once(':')?;
    if let Some(caption) = caption(kind) {
        return Some(BoardItem::Caption { caption, owner: owner(id)? });
    }
    Some(match kind {
        "component" | "loose" => BoardItem::Footprint(owner(name)?),
        "pad" => {
            let (footprint, index) = id.rsplit_once(':')?;
            BoardItem::Pad { owner: owner(footprint)?, index: index.parse().ok()? }
        }
        "track" => BoardItem::Track(id.parse().ok()?),
        "via" => BoardItem::Via(id.parse().ok()?),
        "area" => BoardItem::Area(id.parse().ok()?),
        "text" => BoardItem::Text(id.parse().ok()?),
        "drawing" => BoardItem::Drawing(id.parse().ok()?),
        _ => return None,
    })
}

fn caption(kind: &str) -> Option<Caption> {
    Caption::ALL.into_iter().find(|caption| caption.of("reference", "value") == kind)
}

fn owner(name: &str) -> Option<FootprintOwner> {
    let (kind, id) = name.split_once(':')?;
    match kind {
        "component" => id.parse().ok().map(FootprintOwner::Component),
        "loose" => id.parse().ok().map(FootprintOwner::Loose),
        _ => None,
    }
}
