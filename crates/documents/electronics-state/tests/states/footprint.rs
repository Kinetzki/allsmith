use std::sync::Arc;

use allsmith_electronics_model::{
    Angle, Bounds, Layer, LayerSet, Point, Presence, Side,
    testing::{chip, header},
    *,
};
use allsmith_electronics_state::{BoardItem, FootprintOwner, PlacedFootprint};

fn placed(footprint: Footprint, angle: i32, side: Side) -> PlacedFootprint {
    let pads = footprint.pads.len();
    PlacedFootprint {
        owner: FootprintOwner::Component(ComponentId::new()),
        reference: "R1".into(),
        value: "10k".into(),
        footprint: Arc::new(footprint),
        at: Point::um(100_000, 50_000),
        angle: Angle::from_degrees(angle),
        side,
        is_placed: true,
        is_locked: false,
        is_fitted: true,
        presence: Presence::default(),
        reference_place: None,
        value_place: None,
        nets: vec![None; pads],
        copper_layers: 4,
    }
}

fn layers(names: &[&str]) -> LayerSet {
    LayerSet::from_names(names.iter().copied()).unwrap()
}

#[test]
fn pads_stand_where_the_footprint_is_placed() {
    let footprint = PlacedFootprint { nets: vec![Some("VCC".into()), None], ..placed(chip("R_0603"), 90, Side::Front) };
    let pads: Vec<_> = footprint.pads().collect();
    assert_eq!(pads[0].at, Point::um(100_000, 49_175));
    assert_eq!(pads[1].at, Point::um(100_000, 50_825));
    assert_eq!(pads[0].net, Some(&"VCC".into()));
    assert_eq!(pads[1].net, None);
    assert_eq!(pads[1].item, BoardItem::Pad { owner: footprint.owner, index: 1 });
    assert_eq!(pads[0].layers, layers(&["F.Cu", "F.Paste", "F.Mask"]));
    let bounds = Bounds::around(&pads[0].copper).unwrap();
    assert_eq!((bounds.width(), bounds.height()), (950_000, 800_000));
}

#[test]
fn on_the_back_everything_is_mirrored_and_changes_its_layer() {
    let footprint = placed(chip("R_0603"), 0, Side::Back);
    let pads: Vec<_> = footprint.pads().collect();
    assert_eq!(pads[0].at, Point::um(99_175, 50_000));
    assert_eq!(pads[0].layers, layers(&["B.Cu", "B.Paste", "B.Mask"]));
    let (layer, reference) = footprint.texts().next().unwrap();
    assert_eq!(layer, Layer::Print(Side::Back));
    assert!(Bounds::around(&reference).unwrap().max.y < 50_000_000, "the text above the part is now below it");
}

#[test]
fn a_pads_angle_is_the_one_its_copper_has() {
    for (side, expected) in [(Side::Front, 120), (Side::Back, 60)] {
        let mut footprint = chip("R_0603");
        let size = Size::new(Length::from_um(4_000), Length::from_um(100));
        let pad = footprint.pads.remove(0);
        let angle = Angle::from_degrees(30);
        footprint.pads = vec![Pad { angle, shape: PadShape::Rectangle { size }, ..pad }];
        let footprint = placed(footprint, 90, side);
        let pad = footprint.pads().next().unwrap();
        assert_eq!(pad.angle, Angle::from_degrees(expected));
        let [x, y] = pad.angle.direction().map(|part| (part * 2_000_000.0) as i64);
        let top = pad.copper[0].core.iter().max_by_key(|corner| corner.y).unwrap();
        assert!(top.distance(pad.at + Point::nm(x, y)) < 60_000.0, "{side:?}: {top:?}");
    }
}

#[test]
fn holes_and_all_copper_layers_stay_on_the_back() {
    let pads = placed(header("Pins_1x02"), 0, Side::Back);
    let first = pads.pads().next().unwrap();
    assert_eq!(first.at, Point::um(100_000, 48_730));
    assert_eq!(first.layers, layers(&["*.Cu", "*.Mask"]));
    assert_eq!(first.hole, Some(Patch::disc(first.at, 500_000)));
}

/// Where a text of one letter that has no mirror axis stands: its middle, and where its corners lie from there.
fn letter(footprint: &PlacedFootprint) -> (Layer, Point, Vec<Point>) {
    let (layer, patches) = footprint.texts().next().unwrap();
    let bounds = Bounds::around(&patches).unwrap();
    let middle = Point::nm((bounds.min.x + bounds.max.x) / 2, (bounds.min.y + bounds.max.y) / 2);
    let corners = patches.iter().flat_map(|patch| &patch.core);
    (layer, middle, corners.map(|corner| *corner - middle).collect())
}

fn is_same(a: &[Point], b: impl Iterator<Item = Point>) -> bool {
    a.iter().zip(b).all(|(a, b)| a.distance(b) < 5.0)
}

fn lettered(angle: i32, side: Side, text_angle: i32) -> PlacedFootprint {
    let mut footprint = chip("R_0603");
    footprint.reference_text.text = "F".into();
    footprint.reference_text.place.angle = Angle::from_degrees(text_angle);
    placed(footprint, angle, side)
}

#[test]
fn texts_never_stand_on_their_head() {
    let (_, above, upright) = letter(&lettered(0, Side::Front, 0));
    let (_, below, turned) = letter(&lettered(180, Side::Front, 0));
    assert!(is_same(&turned, upright.iter().copied()));
    assert!(above.y > 50_000_000 && below.y < 50_000_000);

    let (_, _, rising) = letter(&lettered(90, Side::Front, 0));
    let quarter = |corner: &Point| Point::nm(-corner.y, corner.x);
    assert!(is_same(&rising, upright.iter().map(quarter)));
    for (angle, text_angle) in [(270, 0), (0, 270), (180, 90), (45, 225)] {
        let (_, _, turned) = letter(&lettered(angle, Side::Front, text_angle));
        assert!(is_same(&turned, rising.iter().copied()), "{angle} and {text_angle}");
    }
}

#[test]
fn a_text_that_is_turned_around_keeps_its_area() {
    let mut footprint = lettered(180, Side::Front, 0);
    let text = &mut Arc::make_mut(&mut footprint.footprint).reference_text;
    text.text = "LONG".into();
    text.place.style.horizontal = Horizontal::Left;
    let bounds = Bounds::around(&footprint.texts().next().unwrap().1).unwrap();
    assert!(bounds.max.x <= 100_100_000 && bounds.min.x < 97_000_000, "{bounds:?}");
}

#[test]
fn texts_on_the_back_read_from_there() {
    let (_, _, front) = letter(&lettered(0, Side::Front, 0));
    let mirrored = |corner: &Point| Point::nm(-corner.x, corner.y);
    for angle in [0, 180] {
        let (layer, _, back) = letter(&lettered(angle, Side::Back, 0));
        assert_eq!(layer, Layer::Print(Side::Back));
        assert!(is_same(&back, front.iter().map(mirrored)), "{angle}");
    }
    let mut both = lettered(0, Side::Back, 0);
    Arc::make_mut(&mut both.footprint).reference_text.layer = Layer::Comments;
    let (layer, _, from_both_sides) = letter(&both);
    assert_eq!(layer, Layer::Comments);
    assert!(is_same(&from_both_sides, front.iter().copied()), "it lies on no side");
}

#[test]
fn its_reference_and_value_are_things_of_their_own_once_it_has_a_place() {
    let mut footprint = placed(chip("R_0603"), 0, Side::Front);
    let further = footprint.footprint.reference_text.clone();
    Arc::make_mut(&mut footprint.footprint).texts = vec![further];
    let items = |footprint: &PlacedFootprint| footprint.written().map(|(item, _)| item).collect::<Vec<_>>();
    let owner = footprint.owner;
    let [reference, value] = Caption::ALL.map(|caption| BoardItem::Caption { caption, owner });
    assert_eq!(items(&footprint), [reference, value, BoardItem::Footprint(owner)]);
    footprint.is_placed = false;
    assert_eq!(items(&footprint), [BoardItem::Footprint(owner); 3]);
}

#[test]
fn a_moved_text_replaces_the_place_of_the_footprint() {
    let hidden = TextPlace { hidden: true, ..chip("R_0603").value_text.place };
    let above = TextPlace { at: Point::um(0, 10_000), ..chip("R_0603").reference_text.place };
    let footprint = PlacedFootprint {
        reference_place: Some(above),
        value_place: Some(hidden),
        ..placed(chip("R_0603"), 0, Side::Front)
    };
    let texts: Vec<_> = footprint.texts().collect();
    assert_eq!(texts.len(), 1);
    assert!(Bounds::around(&texts[0].1).unwrap().min.y > 59_000_000);
}
