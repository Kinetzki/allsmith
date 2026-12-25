use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{
    apply::{corrected_footprint, corrected_symbol},
    testing::Sample,
    *,
};

fn row(number: &str, name: &str, kind: PinKind) -> PinRow {
    PinRow { number: number.into(), name: name.into(), kind }
}

fn set(number: &str, pin: PinRow) -> SymbolEdit {
    SymbolEdit::SetPin { number: number.into(), pin }
}

fn field(error: &DocError) -> &str {
    match error {
        DocError::InvalidArgs { field, .. } => field,
        other => panic!("{other}"),
    }
}

#[test]
fn t_elec_10_a_pin_gets_another_number_name_and_kind() {
    let sample = Sample::new();
    let known = sample.symbol("R");
    let (after, renumbered) = corrected_symbol(known, &[set("1", row("A7", "IN", PinKind::Input))]).unwrap();
    let pins: Vec<PinRow> = after.pins().map(PinRow::from).collect();
    assert_eq!(pins[0], row("A7", "IN", PinKind::Input));
    assert_eq!(pins[1..], known.pins().map(PinRow::from).collect::<Vec<_>>()[1..]);
    assert_eq!(renumbered.into_iter().collect::<Vec<_>>(), [("1".to_owned(), "A7".to_owned())]);
    let places = |symbol: &Symbol| symbol.pins().map(|pin| (pin.at, pin.turn, pin.length)).collect::<Vec<_>>();
    assert_eq!((after.id, places(&after)), (known.id, places(known)));
}

#[test]
fn t_elec_10_two_pins_trade_their_numbers() {
    let sample = Sample::new();
    let known = sample.symbol("R");
    let kind = known.units[0].pins[0].kind;
    let trade = [set("1", row("2", "", kind)), set("2", row("1", "", kind))];
    let (after, renumbered) = corrected_symbol(known, &trade).unwrap();
    assert_eq!(after.pins().map(|pin| pin.number.as_str()).collect::<Vec<_>>(), ["2", "1"]);
    assert_eq!((renumbered["1"].as_str(), renumbered["2"].as_str()), ("2", "1"));
}

#[test]
fn a_number_that_another_pin_has_is_refused() {
    let sample = Sample::new();
    let known = sample.symbol("R");
    let kind = known.units[0].pins[0].kind;
    let error = corrected_symbol(known, &[set("1", row("2", "", kind))]).unwrap_err();
    assert_eq!(field(&error), "edits");
    assert!(error.to_string().contains("number 2"), "{error}");
    let missing = corrected_symbol(known, &[set("9", row("1", "", kind))]).unwrap_err();
    assert_eq!(missing, DocError::NotFound { what: "pin", id: "9".into() });
}

#[test]
fn t_elec_10_a_pad_gets_another_number_place_and_size() {
    let sample = Sample::new();
    let known = sample.footprint("R_0603");
    let size = Size { width: Length::from_um(1_000), height: Length::from_um(900) };
    let pad = PadRow { number: "7".into(), at: Point::um(-850, 50), size, ..PadRow::from(&known.pads[0]) };
    let after = corrected_footprint(known, &[FootprintEdit::SetPad { index: 0, pad: pad.clone() }]).unwrap();
    assert_eq!(PadRow::from(&after.pads[0]), pad);
    assert_eq!((after.pads[0].kind, after.pads[0].layers), (known.pads[0].kind, known.pads[0].layers));
    assert_eq!((&after.pads[1..], after.id, after.mount), (&known.pads[1..], known.id, known.mount));
}

#[test]
fn a_pad_with_a_new_hole_goes_through_the_board() {
    let sample = Sample::new();
    let known = sample.footprint("R_0603");
    let hole = Some(Size::square(Length::from_um(500)));
    let drill = |index: usize| {
        let row = PadRow { size: Size::square(Length::from_um(900)), hole, ..PadRow::from(&known.pads[index]) };
        FootprintEdit::SetPad { index, pad: row }
    };
    let after = corrected_footprint(known, &[drill(0), drill(1)]).unwrap();
    assert!(after.pads.iter().all(|pad| pad.kind == PadKind::Through && pad.hole == hole));
    assert!(after.pads[0].layers.contains(Layer::Copper(CopperLayer::BACK)));
    assert_eq!(after.mount, Mount::ThroughHole);

    let closed = FootprintEdit::SetPad { index: 0, pad: PadRow { hole: None, ..PadRow::from(&after.pads[0]) } };
    let mixed = corrected_footprint(&after, &[closed]).unwrap();
    assert_eq!((mixed.pads[0].kind, mixed.mount), (PadKind::Surface, Mount::ThroughHole));
    assert!(!mixed.pads[0].layers.contains(Layer::Copper(CopperLayer::BACK)));
}

#[test]
fn a_drawn_pad_keeps_its_size_but_can_be_moved_and_renumbered() {
    let sample = Sample::new();
    let mut footprint = Footprint::clone(sample.footprint("R_0603"));
    let size = footprint.pads[0].shape.size();
    footprint.pads[0].shape = PadShape::Custom { base: PadBase::Circle, size, drawings: Vec::new() };
    let known = PadRow::from(&footprint.pads[0]);
    let set = |pad: PadRow| corrected_footprint(&footprint, &[FootprintEdit::SetPad { index: 0, pad }]);
    let moved = PadRow { number: "A".into(), at: Point::um(5, 5), ..known.clone() };
    assert_eq!(PadRow::from(&set(moved.clone()).unwrap().pads[0]), moved);
    let larger = PadRow { size: Size::square(Length::from_um(3_000)), ..known };
    assert_eq!(field(&set(larger).unwrap_err()), "edits[0].pad.size");
    let nowhere = FootprintEdit::SetPad { index: 2, pad: moved };
    let missing = corrected_footprint(&footprint, &[nowhere]).unwrap_err();
    assert_eq!(missing, DocError::NotFound { what: "pad", id: "2".into() });
}
