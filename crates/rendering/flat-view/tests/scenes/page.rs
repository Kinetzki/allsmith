use std::{collections::BTreeMap, sync::Arc};

use allsmith_electronics_model::{
    testing::{Sample, every_circuit_item},
    *,
};
use allsmith_electronics_state::{Netlist, PageItem};
use allsmith_flat_scene::View;
use allsmith_flat_view::page;

use crate::support::{
    assert_near, counted, mm, names,
    pages::{PEN, caption, component, pen_strokes, state},
    piece, strokes,
};

#[test]
fn t_flat_01_everything_on_a_page_is_drawn_once_with_its_name() {
    let mut sample = Sample::new().with("R", &["R1"]).with("C", &["C1"]).with("MCU", &["U1"]).with("R", &["R2"]);
    let mut sample = {
        let elsewhere = Page::new(PageId::new(), "Page 2");
        component(&mut sample, "R2").units[0].page = elsewhere.id;
        sample.circuit.pages.push(Arc::new(elsewhere));
        sample.connect("SDA", &[("U1", "3")])
    };
    component(&mut sample, "R1").value = "10k".into();
    component(&mut sample, "C1").value = "100n".into();
    component(&mut sample, "C1").fitted = false;
    component(&mut sample, "U1").pins.insert("4".into(), PinUse::Unused);
    let ground = sample.symbol("GND").id;
    let wires = [(mm(25.4, 105.41), mm(50.8, 105.41)), (mm(50.8, 105.41), mm(76.2, 109.22))].map(|(from, to)| Wire {
        id: WireId::new(),
        from,
        to,
    });
    let label = Label { id: LabelId::new(), net: "SCL".into(), at: mm(30.48, 105.41), turn: Turn::None };
    let supply = Supply {
        id: SupplyId::new(),
        symbol: ground,
        net: "GND".into(),
        at: mm(50.8, 97.79),
        turn: Turn::None,
        mirrored: false,
    };
    let place = TextPlace { at: mm(100.0, 50.0), angle: Angle::ZERO, style: TextStyle::PAGE, hidden: false };
    let text = PageText { id: MarkId::new(), text: "A note".into(), place };
    let sheet = sample.page();
    sheet.wires = wires.iter().copied().map(Arc::new).collect();
    sheet.labels.push(Arc::new(label.clone()));
    sheet.supplies.push(Arc::new(supply.clone()));
    sheet.texts.push(Arc::new(text.clone()));
    let mut state = state(&sample);
    let dots = [(sample.circuit.pages[0].id, vec![mm(50.8, 105.41)])];
    state.netlist = Netlist::new(Vec::new(), Vec::new(), dots.into());

    let unit = |reference: &str| PageItem::Unit { component: sample.id_of(reference), unit: 1 }.to_string();
    let pin = |reference: &str, number: &str| {
        PageItem::Pin { component: sample.id_of(reference), number: number.into() }.to_string()
    };
    let written = |kind: Caption, reference: &str| caption(&sample, kind, reference, 1);
    let supply = PageItem::Supply(supply.id).to_string();
    let nothing = String::new;
    let mut expected = vec![
        ("paper", nothing(), (4, 0)),
        ("symbols/bodies", unit("R1"), (0, 2)),
        ("symbols/bodies", unit("U1"), (0, 2)),
        ("symbols/bodies (not fitted)", unit("C1"), (0, 2)),
        ("symbols/lines", unit("R1"), (4, 0)),
        ("symbols/lines", unit("U1"), (4, 0)),
        ("symbols/lines", supply.clone(), (1, 0)),
        ("symbols/lines (not fitted)", unit("C1"), (4, 0)),
        ("symbols/not fitted", unit("C1"), (2, 0)),
        ("wires", PageItem::Wire(wires[0].id).to_string(), (1, 0)),
        ("wires", PageItem::Wire(wires[1].id).to_string(), (1, 0)),
        ("labels", PageItem::Label(label.id).to_string(), (pen_strokes("SCL"), 0)),
        ("texts", PageItem::Text(text.id).to_string(), (pen_strokes("A note"), 0)),
        ("dots", nothing(), (1, 0)),
        ("pins/wires", pin("U1", "3"), (1, 0)),
        ("pins/nets", pin("U1", "3"), (pen_strokes("SDA"), 0)),
        ("pins/unused", pin("U1", "4"), (2, 0)),
        ("symbols/references", written(Caption::Reference, "R1"), (pen_strokes("R1"), 0)),
        ("symbols/references", written(Caption::Reference, "U1"), (pen_strokes("U1"), 0)),
        ("symbols/references (not fitted)", written(Caption::Reference, "C1"), (pen_strokes("C1"), 0)),
        ("symbols/values", written(Caption::Value, "R1"), (pen_strokes("10k"), 0)),
        ("symbols/values", supply.clone(), (pen_strokes("GND"), 0)),
        ("symbols/values (not fitted)", written(Caption::Value, "C1"), (pen_strokes("100n"), 0)),
        ("pins/lines", supply.clone(), (1, 0)),
        ("pins/names", supply.clone(), (pen_strokes("GND"), 0)),
        ("pins/numbers", supply, (pen_strokes("1"), 0)),
    ];
    for number in ["1", "2"] {
        expected.push(("pins/lines", pin("R1", number), (1, 0)));
        expected.push(("pins/numbers", pin("R1", number), (pen_strokes(number), 0)));
        expected.push(("pins/lines (not fitted)", pin("C1", number), (1, 0)));
        expected.push(("pins/numbers (not fitted)", pin("C1", number), (pen_strokes(number), 0)));
    }
    for (number, name) in [("1", "VDD"), ("2", "GND"), ("3", "SDA"), ("4", "SCL"), ("5", "GND")] {
        expected.push(("pins/lines", pin("U1", number), (1, 0)));
        expected.push(("pins/numbers", pin("U1", number), (pen_strokes(number), 0)));
        expected.push(("pins/names", pin("U1", number), (pen_strokes(name), 0)));
    }
    let expected: BTreeMap<_, _> =
        expected.into_iter().map(|(piece, item, count)| ((piece.to_owned(), item), count)).collect();

    let scene = page(&state, sample.circuit.pages[0].id).unwrap();
    assert_eq!(counted(&scene), expected);
    assert_eq!((scene.view, scene.background), (View { min: [0.0, 0.0], max: [297.0, 210.0] }, [245, 244, 239, 255]));
    let first_wire = PageItem::Wire(wires[0].id).to_string();
    assert_near(&strokes(piece(&scene, "wires"), &first_wire), &[[25.4, 105.41, 50.8, 105.41, PEN]]);
    assert_near(&strokes(piece(&scene, "dots"), ""), &[[50.8, 105.41, 50.8, 105.41, 0.9144]]);
}

#[test]
fn what_lies_on_top_is_drawn_last() {
    let mut sample = every_circuit_item();
    component(&mut sample, "r_2").units[0].value_text = None;
    let second = sample.circuit.pages.pop().unwrap();
    *sample.page() = Page { id: sample.circuit.pages[0].id, ..Arc::unwrap_or_clone(second) };
    let mut state = state(&sample);
    let id = sample.circuit.pages[0].id;
    state.netlist = Netlist::new(Vec::new(), Vec::new(), [(id, vec![Point::ORIGIN])].into());
    let expected = [
        "paper",
        "symbols/bodies",
        "symbols/bodies (not fitted)",
        "symbols/lines",
        "symbols/lines (not fitted)",
        "pins/lines",
        "pins/lines (not fitted)",
        "symbols/not fitted",
        "wires",
        "pins/wires",
        "labels",
        "pins/nets",
        "pins/unused",
        "dots",
        "pins/names",
        "pins/numbers",
        "pins/numbers (not fitted)",
        "symbols/values",
        "symbols/values (not fitted)",
        "symbols/references",
        "symbols/references (not fitted)",
    ];
    assert_eq!(names(&page(&state, id).unwrap()), expected);
}

#[test]
fn the_same_page_gives_the_same_marks() {
    let sample = every_circuit_item();
    for sheet in &sample.circuit.pages {
        let marks = || {
            let scene = page(&state(&sample), sheet.id).unwrap();
            scene.pieces.iter().map(|piece| (piece.name.clone(), piece.mark)).collect::<Vec<_>>()
        };
        assert_eq!(marks(), marks());
    }
}

#[test]
fn a_page_that_does_not_exist_is_not_drawn() {
    assert_eq!(page(&state(&Sample::new()), PageId::new()), None);
}
