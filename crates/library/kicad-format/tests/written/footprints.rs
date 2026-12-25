//! T-KICAD-05: footprints for libraries.

use allsmith_kicad_format::{SavedPart, Source, read_footprint, write_footprint};
use serde_json::json;

use super::{
    alike::assert_alike,
    everything::{HOSTILE, every_kind_of_thing},
    footprint_form::{footprint, place},
};
use allsmith_electronics_model::{
    Footprint, LayerText, Length,
    testing::{chip, header},
};

fn names(part: &SavedPart) -> Vec<(&str, u32)> {
    part.left_out.iter().map(|entry| (entry.what.as_str(), entry.count)).collect()
}

#[test]
fn t_kicad_05_a_footprint_reads_the_same_again() {
    let form = |item: &Footprint| {
        json!({
            "contents": footprint(item),
            "presence": item.presence,
            "reference": place(&item.reference_text.place),
            "value": place(&item.value_text.place),
        })
    };
    for (item, keywords) in [(chip("R_0603"), "resistor"), (header("Pins"), ""), (every_kind_of_thing(), HOSTILE)] {
        let written = write_footprint(&item, keywords);
        let read = read_footprint(Source { file: "part", text: &written.text }).unwrap();
        assert_eq!(read.left_out, [], "{}", item.name);
        assert_eq!(read.item.keywords, keywords);
        assert_alike(&item.name, &form(&item), &form(&read.item.part));
    }
}

#[test]
fn t_kicad_05_a_footprint_is_called_like_its_file() {
    for (name, file, listed) in [("R_0603", "R_0603", 0), ("1/4 W: {slash}", "1_4 W_ (slash)", 1), ("Aux.", "_Aux_", 1)]
    {
        let written = write_footprint(&header(name), "");
        assert_eq!((written.name.as_str(), names(&written).len()), (file, listed));
        let read = read_footprint(Source { file: "part", text: &written.text }).unwrap();
        assert_eq!(read.item.part.name, file);
    }
}

#[test]
fn t_kicad_05_a_footprint_names_what_kicad_cannot_keep() {
    assert_eq!(names(&write_footprint(&header("Pins"), "")), []);
    assert_eq!(names(&write_footprint(&chip("R_0603"), "")), [("heights of components", 1)]);

    let mut item = header("Pins");
    item.reference_text.text = "Part ${REFERENCE}".into();
    item.reference_text.place.style.pen = Length::ZERO;
    item.drawings[0].width = Length::ZERO;
    item.texts.push(LayerText { text: "\\${VALUE}".into(), ..item.value_text.clone() });
    let expected = [
        ("words around references and values", 1),
        ("pens that are too thin or too wide for their letters", 1),
        ("drawings without a line and without a filling", 1),
        ("backslashes in front of variables", 1),
    ];
    let written = write_footprint(&item, "");
    assert_eq!(names(&written), expected);
    assert!(written.left_out.iter().all(|entry| (entry.file.as_str(), entry.line) == ("Pins.kicad_mod", 0)));
}
