//! T-LIB-25 to T-LIB-27: the 3D shapes of similar footprints.

use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

use allsmith_electronics_model::{Footprint, LibraryRef, ShapeOrigin};
use allsmith_part_library::{KicadShapes, PartLibrary, PartSource, Places, SimilarPart};

use crate::support::{Kicad, places, symbol, symbols_file};

/// A chip with four pins on each side. Lengths are in millimetres, and y points down as in KiCad's files.
#[derive(Clone, Copy)]
struct Chip<'a> {
    name: &'a str,
    /// Of its 3D shape.
    file: &'a str,
    width: f64,
    /// Of the pad below, which is as deep as it is wide.
    below: Option<f64>,
    /// How far pin 2 is off its place in the row.
    off: f64,
    /// By how many quarters it is drawn turned, and where its middle is then.
    turns: usize,
    middle: [f64; 2],
    /// Whether the pins count the other way round.
    is_mirrored: bool,
}

const PLAIN: Chip<'static> = Chip {
    name: "SO-8",
    file: "Pack.3dshapes/SO-8.step",
    width: 4.0,
    below: None,
    off: 0.0,
    turns: 0,
    middle: [0.0, 0.0],
    is_mirrored: false,
};
const WITH_PAD: Chip<'static> =
    Chip { name: "SO-8-1EP_EP2mm", file: "Pack.3dshapes/SO-8-1EP_EP2mm.step", below: Some(2.0), ..PLAIN };

impl Chip<'_> {
    fn text(&self) -> String {
        let pin = |index: usize| {
            let (row, is_left) = if index < 4 { (index, true) } else { (7 - index, false) };
            let y = -1.905 + 1.27 * row as f64 + if index == 1 { self.off } else { 0.0 };
            let number = if self.is_mirrored { 8 - index } else { index + 1 };
            self.pad(number, [if is_left { -2.7 } else { 2.7 }, y], [1.5, 0.6])
        };
        let below = self.below.map(|size| self.pad(9, [0.0, 0.0], [size, size]));
        let pads: String = (0..8).map(pin).chain(below).collect();
        let [from, to] = [[-self.width / 2.0, -2.5], [self.width / 2.0, 2.5]].map(|corner| self.placed(corner));
        format!(
            "(footprint \"{}\" (version 20260206) (generator \"test\") {pads}
                (fp_rect (start {from}) (end {to}) (stroke (width 0.1) (type solid)) (fill no) (layer \"F.Fab\"))
                (model \"${{KICAD10_3DMODEL_DIR}}/{}\" (offset (xyz 0 0 0)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 0))))",
            self.name, self.file
        )
    }

    fn pad(&self, number: usize, at: [f64; 2], [width, height]: [f64; 2]) -> String {
        let [width, height] = if self.turns.is_multiple_of(2) { [width, height] } else { [height, width] };
        let at = self.placed(at);
        format!("(pad \"{number}\" smd rect (at {at}) (size {width} {height}) (layers \"F.Cu\" \"F.Mask\"))")
    }

    fn placed(&self, at: [f64; 2]) -> String {
        let [x, y] = (0..self.turns).fold(at, |[x, y], _| [y, -x]);
        format!("{:.4} {:.4}", x + self.middle[0], y + self.middle[1])
    }
}

/// KiCad with these footprints, and with the 3D shapes that are named.
fn library(chips: &[Chip<'_>], shapes: &[&str]) -> (Kicad, PartLibrary) {
    let kicad = Kicad::new();
    kicad.write("symbols/Lib.kicad_sym", &symbols_file(&symbol("R", "", "", &["1"])));
    for chip in chips {
        kicad.write(&format!("footprints/Pack.pretty/{}.kicad_mod", chip.name), &chip.text());
    }
    for shape in shapes {
        kicad.write(&format!("shapes/{shape}"), "STEP");
    }
    fs::write(kicad.packed(), kicad.pack().unwrap().file).unwrap();
    let shapes = KicadShapes::from_folder(kicad.packed().with_file_name("shapes"));
    let library = PartLibrary::new(Places { shapes, ..places(&kicad.packed()) });
    (kicad, library)
}

fn footprint(library: &PartLibrary, name: &str) -> Footprint {
    library.footprint(&LibraryRef::new("Pack", name)).unwrap()
}

fn similar(library: &PartLibrary, name: &str) -> Vec<SimilarPart> {
    library.similar(&footprint(library, name)).unwrap()
}

fn names(similar: &[SimilarPart]) -> Vec<&str> {
    similar.iter().map(|part| part.name.name.as_str()).collect()
}

#[test]
fn t_lib_25_the_shape_of_one_without_the_pad_below_stands_in() {
    let (_kicad, library) = library(&[PLAIN, WITH_PAD], &[PLAIN.file]);
    let [found] = &similar(&library, WITH_PAD.name)[..] else { panic!("one fits") };
    assert_eq!((found.name.to_string().as_str(), found.has_same_body, found.is_same_kind), ("Pack:SO-8", true, true));
    assert_eq!(found.shape.file, PLAIN.file);
    assert_eq!(found.shape.origin, Some(ShapeOrigin::Similar { instead_of: WITH_PAD.file.into() }));
    assert_eq!((found.shape.offset, found.shape.rotation), Default::default());
}

#[test]
fn t_lib_25_the_nearest_size_of_the_pad_below_comes_first() {
    let small = Chip { name: "SO-8-1EP_EP1mm", file: "Pack.3dshapes/SO-8-1EP_EP1mm.step", below: Some(1.0), ..PLAIN };
    let near =
        Chip { name: "SO-8-1EP_EP2.2mm", file: "Pack.3dshapes/SO-8-1EP_EP2.2mm.step", below: Some(2.2), ..PLAIN };
    let (_kicad, library) = library(&[PLAIN, WITH_PAD, small, near], &[PLAIN.file, small.file, near.file]);
    assert_eq!(names(&similar(&library, WITH_PAD.name)), [near.name, small.name, PLAIN.name]);
}

#[test]
fn t_lib_25_nothing_else_stands_in() {
    let wrong_mark = "Package_DFN_QFN.3dshapes/TDFN-8_1.4x1.6mm_P0.4mm.step";
    for (other, reason) in [
        (Chip { width: 4.2, ..PLAIN }, "another body"),
        (Chip { off: 0.1, ..PLAIN }, "a pad off its row"),
        (Chip { is_mirrored: true, ..PLAIN }, "pins in the other direction"),
        (Chip { file: wrong_mark, ..PLAIN }, "a mark for pin 1 in the wrong corner"),
    ] {
        let (_kicad, library) = library(&[other, WITH_PAD], &[other.file]);
        assert_eq!(names(&similar(&library, WITH_PAD.name)), [""; 0], "{reason}");
    }
    let (_kicad, library) = library(&[PLAIN, WITH_PAD], &[]);
    assert_eq!(names(&similar(&library, WITH_PAD.name)), [""; 0], "KiCad is not installed");
}

#[test]
fn t_lib_26_another_kind_with_the_same_pads_has_to_be_chosen() {
    let other = Chip { name: "DIP-8", file: "Pack.3dshapes/DIP-8.step", ..PLAIN };
    let kin = Chip { name: "SO-8L", file: "Pack.3dshapes/SO-8L.step", ..PLAIN };
    let (_kicad, library) = library(&[other, kin, WITH_PAD], &[other.file, kin.file]);
    let found = similar(&library, WITH_PAD.name);
    let said: Vec<_> = found.iter().map(|part| (&*part.name.name, part.has_same_body, part.is_same_kind)).collect();
    assert_eq!(said, [("SO-8L", false, true), ("DIP-8", false, false)]);
}

#[test]
fn t_lib_26_a_shape_is_turned_until_the_pads_lie_on_each_other() {
    for turns in 0..4 {
        let turned = Chip { turns, middle: [1.5, -0.7], ..PLAIN };
        let (_kicad, library) = library(&[turned, WITH_PAD], &[turned.file]);
        let [found] = &similar(&library, WITH_PAD.name)[..] else { panic!("{turns} quarters") };
        let [own, other] = [WITH_PAD.name, turned.name].map(|name| footprint(&library, name));
        let place = found.shape.place();
        let (sin, cos) = (-place.rotation[2].degrees()).to_radians().sin_cos();
        for (own, other) in own.pads.iter().zip(&other.pads) {
            let ([x, y], [to_x, to_y]) = (other.at.mm(), own.at.mm());
            let [right, up, _] = place.offset.map(|along| along.mm());
            let is_there = (cos * x - sin * y + right - to_x).hypot(sin * x + cos * y + up - to_y) < 1e-6;
            assert!(is_there, "pad {} after {turns} quarters", own.number);
        }
    }
}

#[test]
fn t_lib_26_ten_are_offered_and_no_shape_twice() {
    let numbered: Vec<_> =
        (0..12).map(|number| (format!("SO-8V{number}"), format!("Pack.3dshapes/V{number}.step"))).collect();
    let mut chips: Vec<_> = numbered.iter().map(|(name, file)| Chip { name, file, ..PLAIN }).collect();
    chips.push(Chip { name: "SO-8V0_again", file: &numbered[0].1, ..PLAIN });
    chips.push(WITH_PAD);
    let files: Vec<_> = numbered.iter().map(|(_, file)| file.as_str()).collect();
    let (_kicad, library) = library(&chips, &files);
    let found = similar(&library, WITH_PAD.name);
    let mut shapes: Vec<_> = found.iter().map(|part| &part.shape.file).collect();
    shapes.sort();
    shapes.dedup();
    assert_eq!((found.len(), shapes.len()), (10, 10));
}

#[test]
fn t_lib_26_a_footprint_of_ones_own_gets_offers_as_well() {
    let (_kicad, library) = library(&[PLAIN, WITH_PAD], &[PLAIN.file]);
    let own = Footprint { name: "Mine".into(), source: None, models: Vec::new(), ..footprint(&library, WITH_PAD.name) };
    let [found] = &library.similar(&own).unwrap()[..] else { panic!("one fits") };
    assert_eq!((found.has_same_body, found.is_same_kind), (false, false));
    assert_eq!(found.shape.origin, Some(ShapeOrigin::Similar { instead_of: String::new() }));
    let without_body = Footprint { drawings: Vec::new(), ..own };
    assert_eq!(library.similar(&without_body).unwrap(), []);
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_lib_27_similar_ones_are_found_at_once() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.deps/library/kicad.parts");
    let library = PartLibrary::new(Places { shapes: KicadShapes::installed(), ..places(&file) });
    let read = |name: &str| library.footprint(&name.parse().unwrap()).unwrap();
    // The file is opened with the first one.
    let resistor = read("Resistor_SMD:R_0603_1608Metric");
    let grid = read("Package_BGA:Xilinx_FFG1156");
    assert!(grid.pads.len() > 1_000);
    for footprint in [resistor, grid] {
        let started = Instant::now();
        let found = library.similar(&footprint).unwrap();
        let taken = started.elapsed();
        assert!(taken < Duration::from_millis(200), "{} in {taken:?}", footprint.name);
        assert!(found.len() <= 10);
    }
}
