//! 3D shapes of footprints: where they come from, how they are corrected, and how they are kept.

use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{
    apply::corrected_footprint,
    files,
    limits::{MAX_ORIGIN_CHARS, MAX_SHAPES},
    testing::Sample,
    *,
};
use serde_json::json;

const SWITCH: &str = "Button_Switch.3dshapes/SW_Push.step";

fn um(um: i64) -> Length {
    Length::from_um(um)
}

fn from_file(source: &str, license: &str) -> ComponentModel {
    let origin = ShapeOrigin::File { source: source.into(), license: license.into() };
    let offset = [um(0), um(5_080), um(-1_800)];
    ComponentModel {
        copy: Some("0123.step".into()),
        origin: Some(origin),
        offset,
        ..ComponentModel::new("socket.step")
    }
}

fn with_shapes(models: Vec<ComponentModel>) -> Footprint {
    Footprint { models, ..Footprint::clone(Sample::new().footprint("Pins_1x02")) }
}

fn moved() -> ShapePlace {
    let rotation = [Angle::from_degrees(90), Angle::ZERO, Angle::from_degrees(270)];
    ShapePlace { offset: [um(100), um(-2_540), um(50)], rotation, ..ShapePlace::default() }
}

#[test]
fn t_elec_35_one_shape_is_placed_anew_or_removed_and_the_other_stays() {
    let known = with_shapes(vec![ComponentModel::new(SWITCH), from_file("", "")]);
    let [switch, socket] = [&known.models[0], &known.models[1]];
    let after = |edits: &[FootprintEdit]| corrected_footprint(&known, edits).unwrap();
    let with = |models: Vec<ComponentModel>| Footprint { models, ..known.clone() };

    let place = FootprintEdit::PlaceShape { index: 1, place: moved() };
    let placed = socket.clone().placed(&moved());
    assert_eq!(placed.place(), moved());
    assert_eq!(after(&[place]), with(vec![switch.clone(), placed.clone()]));

    let remove = FootprintEdit::RemoveShape { index: 0 };
    assert_eq!(after(std::slice::from_ref(&remove)), with(vec![socket.clone()]));
    let then_first = FootprintEdit::PlaceShape { index: 0, place: moved() };
    assert_eq!(after(&[remove, then_first]), with(vec![placed]), "counted as the edit before has left them");
}

#[test]
fn t_elec_35_what_cannot_be_is_refused_and_named() {
    let known = with_shapes(vec![ComponentModel::new(SWITCH), from_file("", "")]);
    let refused = |edit: FootprintEdit| {
        let edits = [FootprintEdit::SetHeight { height: Some(um(1_000)) }, edit];
        corrected_footprint(&known, &edits).unwrap_err()
    };
    let missing = DocError::NotFound { what: "3D shape", id: "2".into() };
    assert_eq!(refused(FootprintEdit::PlaceShape { index: 2, place: moved() }), missing);
    assert_eq!(refused(FootprintEdit::RemoveShape { index: 2 }), missing);

    let flat = ShapePlace { scale: [Ratio::ONE, Ratio::ZERO, Ratio::ONE], ..moved() };
    let far = ShapePlace { offset: [um(0), um(0), um(1_000_001)], ..moved() };
    for (place, expected) in [(flat, "edits[1].place.scale"), (far, "edits[1].place.offset")] {
        let error = refused(FootprintEdit::PlaceShape { index: 0, place });
        assert!(matches!(&error, DocError::InvalidArgs { field, .. } if field == expected), "{error}");
    }
    let no_length = json!({ "type": "place_shape", "index": 0, "place": { "offset": [1e12, 0, 0] } });
    let error = serde_json::from_value::<FootprintEdit>(no_length).unwrap_err();
    assert!(error.to_string().contains("ordinary size"), "{error}");
}

#[test]
fn t_elec_35_a_footprint_has_room_for_ten_shapes() {
    let add = || FootprintEdit::AddShape { shape: from_file("", "") };
    let known = with_shapes(vec![ComponentModel::new(SWITCH); MAX_SHAPES - 1]);
    let full = corrected_footprint(&known, &[add()]).unwrap();
    assert_eq!((full.models.len(), full.models.last()), (10, Some(&from_file("", ""))));
    let too_many = DocError::LimitReached { what: "3D shapes on a footprint", limit: 10 };
    assert_eq!(corrected_footprint(&full, &[add()]), Err(too_many));

    // KiCad knows no limit, and what a project has already is never refused.
    let crowded = with_shapes(vec![ComponentModel::new(SWITCH); 12]);
    assert_eq!(files::read("footprint.json", &files::write(&crowded)), Ok(crowded.clone()));
    let after = corrected_footprint(&crowded, &[FootprintEdit::RemoveShape { index: 11 }]).unwrap();
    assert_eq!(after.models.len(), 11);
}

#[test]
fn t_elec_37_where_a_shape_from_a_file_comes_from_can_be_said_later() {
    let known = with_shapes(vec![ComponentModel::new(SWITCH), from_file("", "")]);
    let described = |index: usize, source: &str, license: &str| {
        let edit = FootprintEdit::DescribeShape { index, source: source.into(), license: license.into() };
        corrected_footprint(&known, &[edit])
    };
    let models = vec![known.models[0].clone(), from_file("https://example.org/socket", "CC0")];
    let expected = Footprint { models, ..known.clone() };
    assert_eq!(described(1, "https://example.org/socket", "CC0"), Ok(expected));

    let missing = DocError::NotFound { what: "3D shape", id: "2".into() };
    assert_eq!(described(2, "", ""), Err(missing));
    let long = "x".repeat(MAX_ORIGIN_CHARS + 1);
    // KiCad's own say in the library where they are from.
    for (index, source, license, expected) in
        [(0, "", "", "edits[0].index"), (1, &*long, "", "edits[0].source"), (1, "", &*long, "edits[0].license")]
    {
        let error = described(index, source, license).unwrap_err();
        assert!(matches!(&error, DocError::InvalidArgs { field, .. } if field == expected), "{error}");
    }
}

#[test]
fn nobody_outside_can_name_a_copy_as_a_new_shape() {
    let edit = json!({ "type": "add_shape", "shape": { "file": "socket.step", "copy": "0123.step" } });
    let error = serde_json::from_value::<FootprintEdit>(edit).unwrap_err();
    assert!(error.to_string().contains("unknown variant `add_shape`"), "{error}");
}

#[test]
fn t_elec_36_shapes_come_back_from_their_file_with_where_they_are_from() {
    let similar = ShapeOrigin::Similar { instead_of: "Package_DFN_QFN.3dshapes/QFN-24_EP2.6mm.step".into() };
    let similar =
        ComponentModel { origin: Some(similar), ..ComponentModel::new("Package_DFN_QFN.3dshapes/QFN-24.step") };
    let letters = "ß".repeat(MAX_ORIGIN_CHARS);
    let models = vec![ComponentModel::new(SWITCH), from_file("", ""), from_file(&letters, &letters), similar];
    let footprint = with_shapes(models);
    let text = files::write(&footprint);
    let again: Footprint = files::read("footprint.json", &text).unwrap();
    assert_eq!(again, footprint);
    assert_eq!(files::write(&again), text);
}

#[test]
fn t_elec_36_a_footprint_with_nothing_but_shapes_of_kicad_is_written_as_before() {
    let turned = ComponentModel {
        copy: Some("4857.step".into()),
        offset: [um(0), um(1_270), um(-50)],
        rotation: [Angle::ZERO, Angle::ZERO, Angle::from_degrees(90)],
        ..ComponentModel::new(SWITCH)
    };
    let text = files::write(&with_shapes(vec![ComponentModel::new(SWITCH), turned]));
    let expected = r#"
  "models": [
    {"file": "Button_Switch.3dshapes/SW_Push.step", "copy": null, "offset": [0.0, 0.0, 0.0], "rotation": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
    {"file": "Button_Switch.3dshapes/SW_Push.step", "copy": "4857.step", "offset": [0.0, 1.27, -0.05], "rotation": [0.0, 0.0, 90.0], "scale": [1.0, 1.0, 1.0]}
  ],
"#;
    assert!(text.contains(expected), "{text}");
}

#[test]
fn t_elec_36_words_that_are_too_long_or_unknown_are_refused_and_named() {
    let long = "x".repeat(MAX_ORIGIN_CHARS + 1);
    let refused = |text: &str| files::read::<Footprint>("footprint.json", text).unwrap_err().to_string();
    for (shape, field) in [(from_file(&long, ""), "source"), (from_file("", &long), "license")] {
        let error = refused(&files::write(&with_shapes(vec![shape])));
        assert!(error.contains(&format!("models[0].origin.{field}: must be at most 500 characters")), "{error}");
    }
    let text = files::write(&with_shapes(vec![from_file("", "")]));
    let error = refused(&text.replace(r#""type": "file""#, r#""type": "found""#));
    assert!(error.contains("unknown variant `found`, expected `similar` or `file`"), "{error}");
}
