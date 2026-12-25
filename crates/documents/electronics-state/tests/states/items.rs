//! Names of items, which files, scenes, problems and tools share.

use allsmith_electronics_model::{
    AreaId, Caption, ComponentId, LabelId, LooseId, MarkId, SupplyId, TrackId, ViaId, WireId,
};
use allsmith_electronics_state::{BoardItem, FootprintOwner, PageItem};

#[test]
fn an_item_on_a_page_is_found_again_by_its_name() {
    let component = ComponentId::new();
    let pin = |number: &str| PageItem::Pin { component, number: number.to_owned() };
    let items = [
        PageItem::Unit { component, unit: 1 },
        PageItem::Unit { component, unit: 200 },
        PageItem::Caption { caption: Caption::Reference, component, unit: 1 },
        PageItem::Caption { caption: Caption::Value, component, unit: 200 },
        pin("7"),
        pin("A:1"),
        pin(""),
        PageItem::Supply(SupplyId::new()),
        PageItem::Wire(WireId::new()),
        PageItem::Label(LabelId::new()),
        PageItem::Text(MarkId::new()),
    ];
    for item in items {
        assert_eq!(item.to_string().parse(), Ok(item));
    }
}

#[test]
fn an_item_on_a_board_is_found_again_by_its_name() {
    let component = FootprintOwner::Component(ComponentId::new());
    let loose = FootprintOwner::Loose(LooseId::new());
    let items = [
        BoardItem::Footprint(component),
        BoardItem::Footprint(loose),
        BoardItem::Caption { caption: Caption::Reference, owner: component },
        BoardItem::Caption { caption: Caption::Value, owner: loose },
        BoardItem::Pad { owner: component, index: 0 },
        BoardItem::Pad { owner: loose, index: 1_234 },
        BoardItem::Track(TrackId::new()),
        BoardItem::Via(ViaId::new()),
        BoardItem::Area(AreaId::new()),
        BoardItem::Text(MarkId::new()),
        BoardItem::Drawing(MarkId::new()),
    ];
    for item in items {
        assert_eq!(item.to_string().parse(), Ok(item));
    }
}

#[test]
fn other_texts_name_nothing_on_a_page() {
    let id = ComponentId::new();
    let names = [
        String::new(),
        "wire".to_owned(),
        "wire:".to_owned(),
        "wire:17".to_owned(),
        id.to_string(),
        format!("track:{id}"),
        format!("Wire:{id}"),
        format!("unit:{id}"),
        format!("unit:{id}:first"),
        format!("unit:{id}:70000"),
        format!("reference:{id}"),
        format!("name:{id}:1"),
        format!("pin:{id}"),
        "pin:R1:1".to_owned(),
    ];
    for name in names {
        let error = name.parse::<PageItem>().unwrap_err();
        assert_eq!(error.to_string(), format!("`{name}` names nothing on a page"));
    }
}

#[test]
fn other_texts_name_nothing_on_a_board() {
    let id = TrackId::new();
    let names = [
        String::new(),
        "track".to_owned(),
        "track:".to_owned(),
        "track:17".to_owned(),
        id.to_string(),
        format!("wire:{id}"),
        format!("Track:{id}"),
        format!("value:{id}"),
        format!("value:track:{id}"),
        format!("pad:{id}:0"),
        format!("pad:component:{id}"),
        format!("pad:component:{id}:first"),
        format!("pad:track:{id}:0"),
    ];
    for name in names {
        let error = name.parse::<BoardItem>().unwrap_err();
        assert_eq!(error.to_string(), format!("`{name}` names nothing on a board"));
    }
}
