use std::{fs, path::Path};

use super::*;
use allsmith_electronics_model::LayerSet;

/// All layers as KiCad's list shows them.
fn listed() -> Vec<Layer> {
    let on_both_sides = |kind: fn(Side) -> Layer| [kind(Side::Front), kind(Side::Back)];
    let above: [fn(Side) -> Layer; 4] = [Layer::Adhesive, Layer::Paste, Layer::Print, Layer::Mask];
    let single = [Layer::Drawings, Layer::Comments, Layer::Eco(1), Layer::Eco(2), Layer::Edge, Layer::Margin];
    let below: [fn(Side) -> Layer; 2] = [Layer::Courtyard, Layer::Body];
    let copper = CopperLayer::stack(CopperLayer::MAX_COUNT).map(Layer::Copper);
    copper
        .chain(above.into_iter().flat_map(on_both_sides))
        .chain(single)
        .chain(below.into_iter().flat_map(on_both_sides))
        .chain((1..=45).map(Layer::User))
        .collect()
}

fn css([red, green, blue, alpha]: Color) -> String {
    let opaque = format!("#{red:02x}{green:02x}{blue:02x}");
    if alpha == 255 { opaque } else { format!("{opaque}{alpha:02x}") }
}

#[test]
fn layers_have_the_colors_of_kicads_default_theme() {
    let cases = [
        ("F.Cu", "#c83434"),
        ("In1.Cu", "#7fc87f"),
        ("In9.Cu", "#8dcb81"),
        ("In10.Cu", "#ed7c33"),
        ("In16.Cu", "#f2eda1"),
        ("In17.Cu", "#ed7c33"),
        ("In30.Cu", "#f2eda1"),
        ("B.Cu", "#4d7fc4"),
        ("F.Paste", "#b4a09ae6"),
        ("B.SilkS", "#e8b2a7"),
        ("F.Mask", "#d864ff66"),
        ("Edge.Cuts", "#d0d2cd"),
        ("Eco2.User", "#d8c852"),
        ("User.1", "#c2c2c2"),
        ("User.4", "#d8c852"),
        ("User.9", "#e8b2a7"),
        ("User.45", "#c2c2c2"),
    ];
    for (name, expected) in cases {
        assert_eq!(css(layer(name.parse().unwrap())), expected, "{name}");
    }
}

/// The window's list of layers takes its colours and its order from this file.
#[test]
fn exports_the_layer_colors() {
    let layers = listed();
    assert_eq!(LayerSet::from_iter(layers.iter().copied()).iter().count(), 32 + 12 + 6 + 45, "a layer is missing");
    let entries = layers.into_iter().map(|each| (each.to_string(), layer(each)));
    let lines: Vec<String> = entries
        .chain([("background".to_owned(), BOARD)])
        .map(|(name, color)| format!("  \"{name}\": \"{}\"", css(color)))
        .collect();
    let content = format!("{{\n{}\n}}\n", lines.join(",\n"));

    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../apps/desktop/src/generated");
    let file = folder.join("layerColors.json");
    if fs::read_to_string(&file).ok().as_ref() != Some(&content) {
        let written = fs::create_dir_all(&folder).and_then(|()| fs::write(&file, content));
        written.expect("the generated files can be written");
    }
}
