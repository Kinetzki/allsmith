//! T-KICAD-03: what allsmith has no place for on a board is left out and listed, with its number and the first line.

use super::support::read;

const SQUARE: &str = "(polygon (pts (xy 110 110) (xy 120 110) (xy 120 120) (xy 110 120)))";
const FONT: &str = "(font (size 1 1) (thickness 0.15))";
const BANS: &str = "(keepout (tracks not_allowed))";

fn zone(contents: &str) -> String {
    format!("(zone (net \"GND\") (layer \"F.Cu\") {contents} {SQUARE})")
}

fn via(contents: &str) -> String {
    format!("(via {contents} (at 110 110) (size 0.6) (drill 0.3) (layers \"F.Cu\" \"B.Cu\") (net \"GND\"))")
}

fn footprint(contents: &str) -> String {
    format!("(footprint \"F\" (layer \"F.Cu\") (at 110 110) {contents})")
}

#[test]
fn t_kicad_03_unknown_contents_of_boards_are_listed() {
    let pad = |number: &str, net: &str| {
        format!("(pad \"{number}\" smd rect (at 0 0) (size 1 1) (layers \"F.Cu\") (net \"{net}\"))")
    };
    let four_layers = "(layers (0 \"F.Cu\" signal) (4 \"In1.Cu\" signal) (6 \"In2.Cu\" signal) (2 \"B.Cu\" signal))";
    let cases = [
        (zone("(attr (teardrop (type padvia)))"), "teardrops"),
        (via("(teardrops (enabled yes))"), "teardrops"),
        ("(dimension (type aligned) (layer \"Dwgs.User\") (pts (xy 0 0) (xy 1 0)) (height 1))".into(), "dimensions"),
        ("(image (at 0 0) (layer \"F.SilkS\") (data \"aGVsbG8=\"))".into(), "pictures"),
        (zone("(fill yes (mode hatch) (hatch_thickness 1) (hatch_gap 1))"), "hatched areas"),
        (
            "(gr_rect (start 0 0) (end 1 1) (stroke (width 0.1)) (fill cross_hatch) (layer \"F.SilkS\"))".into(),
            "hatched areas",
        ),
        (
            "(gr_text \"x\" (at 0 0) (layer \"F.SilkS\") (effects (font (face \"Arial\") (size 1 1))))".into(),
            "other fonts",
        ),
        ("(group \"\" (members \"00000000-0000-4000-8000-000000000001\"))".into(), "groups"),
        ("(generated (type tuning_pattern) (layer \"F.Cu\"))".into(), "patterns for tuned lengths"),
        ("(table (column_count 1) (layer \"F.SilkS\"))".into(), "tables"),
        ("(barcode (at 0 0) (layer \"F.SilkS\") (text \"x\"))".into(), "barcodes"),
        ("(point (at 0 0) (size 1) (layer \"F.SilkS\"))".into(), "points"),
        ("(target plus (at 0 0) (size 1) (width 0.1) (layer \"Edge.Cuts\"))".into(), "targets"),
        ("(variants (variant (name \"A\")))".into(), "variants"),
        ("(embedded_fonts yes)".into(), "embedded fonts"),
        ("(embedded_files (file (name \"a.png\") (type other)))".into(), "embedded files"),
        ("(title_block (title \"Example\"))".into(), "title blocks"),
        ("(property \"CLIENT\" \"Example\")".into(), "variables of the board"),
        ("(layers (0 \"F.Cu\" signal \"Top\") (2 \"B.Cu\" signal))".into(), "names of layers"),
        ("(layers (0 \"F.Cu\" signal) (2 \"B.Cu\" power))".into(), "kinds of copper layers"),
        ("(general (thickness 0))".into(), "thicknesses that are not above 0"),
        ("(setup (stackup (dielectric_constraints no)))".into(), "materials and thicknesses of single layers"),
        ("(setup (solder_mask_min_width 0.1))".into(), "smallest widths of solder mask"),
        ("(setup (allow_soldermask_bridges_in_footprints yes))".into(), "marks for bridges in the solder mask"),
        ("(setup (covering (front yes) (back no)))".into(), "covering of vias"),
        ("(setup (plugging (front no) (back yes)))".into(), "plugging of vias"),
        ("(setup (capping yes))".into(), "capping of vias"),
        ("(setup (filling yes))".into(), "filling of vias"),
        (via("(tenting (front no) (back no))"), "tenting of single vias"),
        (via("(plugging (front yes) (back none))"), "plugging of single vias"),
        (via("(filling yes)"), "filling of single vias"),
        (via("micro"), "marks for microvias"),
        (via("(free yes)"), "marks for vias that keep their net"),
        (four_layers.to_owned() + &via("(start_end_only yes)"), "vias without rings where inner layers are joined"),
        (via("(padstack (mode front_inner_back) (layer \"B.Cu\" (size 1)))"), "vias that differ from layer to layer"),
        (via("(backdrill (size 0.4) (layers \"B.Cu\" \"F.Cu\"))"), "holes drilled a second time"),
        (via("(front_post_machining countersink (size 1) (angle 90))"), "countersunk holes"),
        (via("(locked yes)"), "locks of anything but footprints"),
        (zone("(locked yes)"), "locks of anything but footprints"),
        (
            format!("(gr_text \"x\" (at 110 110) (layer \"Edge.Cuts\") (effects {FONT} (justify mirror)))"),
            "mirrored texts",
        ),
        (
            "(gr_text_box \"x\" (start 110 110) (end 120 120) (layer \"Edge.Cuts\") (border yes))".into(),
            "borders of texts on the edge",
        ),
        (zone("(fill yes (smoothing fillet) (radius 1))"), "smoothed corners of areas"),
        (zone("(fill yes (island_removal_mode 2) (island_area_min 10))"), "sizes from which islands in areas stay"),
        (zone("(property (layer \"F.Cu\") (hatch_position (xy 1 1)))"), "areas that differ from layer to layer"),
        (zone("(keepout (tracks allowed)) (placement (enabled yes) (sheetname \"A\"))"), "placement areas"),
        (zone("(keepout (tracks allowed) (vias allowed))"), "rule areas without a ban"),
        (format!("(zone (net 0) (layer \"F.SilkS\") {SQUARE})"), "areas on layers without copper"),
        (
            "(segment (start 110 110) (end 120 110) (width 0.2) (layer \"F.SilkS\") (net \"\"))".into(),
            "tracks on layers without copper",
        ),
        (
            "(segment (start 110 110) (end 120 110) (width 0.2) (layers \"F.Cu\" \"F.Mask\") (net \"\"))".into(),
            "openings in the solder mask along tracks",
        ),
        ("(gr_text \"${WEATHER}\" (at 110 110) (layer \"F.SilkS\"))".into(), "text variables"),
        ("(gr_text \"x\" (at 110 110) (layer \"F.SilkS\" knockout))".into(), "texts cut out of their background"),
        (
            "(gr_line (start 110 110) (end 120 110) (stroke (width 0.1) (type dash)) (layer \"F.SilkS\"))".into(),
            "line patterns",
        ),
        ("(gr_line (start 110 110) (end 120 110) (width 0.1) (layer \"Rescue\"))".into(), "unknown layers"),
        (
            "(setup (pad_to_mask_clearance -0.1)) (gr_rect (start 110 110) (end 120 120) (stroke (width 0)) (fill yes) \
             (layers \"F.Cu\" \"F.Mask\"))"
                .into(),
            "openings that are smaller than their copper",
        ),
        (footprint(&zone("")), "copper areas that belong to a footprint"),
        (footprint(&zone(&format!("{BANS} (name \"antenna\")"))), "names of areas"),
        (footprint(&zone(&format!("{BANS} (polygon (pts (xy 111 111) (xy 112 111) (xy 112 112)))"))), "holes in areas"),
        (footprint(&(pad("1", "A") + &pad("1", "B"))), "pads with one number on different nets"),
        (footprint(&(pad("", "A") + &pad("", "B"))), "nets of pads without a number"),
        (
            footprint(&format!(
                "(property \"Reference\" \"R1\" (at 0 0) (layer \"F.SilkS\") (effects {FONT} (justify mirror)))"
            )),
            "mirrored texts",
        ),
        (footprint("(property \"Maker\" \"Example\" (at 0 0) (layer \"F.Fab\") (hide yes))"), "additional fields"),
        (footprint("(path \"/1\") (property \"Maker\" \"Example\" (at 0 0) (layer \"F.Fab\"))"), "additional fields"),
        (
            footprint(&format!("(fp_text user \"x\" (at 0 0 180 unlocked) (layer \"F.SilkS\") (effects {FONT}))")),
            "texts that stand on their head",
        ),
        (footprint("(model \"${KICAD10_3DMODEL_DIR}/a.step\" (hide yes) (offset (xyz 0 0 0)))"), "hidden 3D shapes"),
        ("(news (of 2027))".into(), "unknown contents `news`"),
        (footprint("(news)"), "unknown contents `news`"),
        (footprint(&format!("(descr \"{}\")", "a".repeat(1_001))), "ends of long descriptions"),
        (via("(news 1)"), "unknown contents `news`"),
    ];
    for (contents, what) in &cases {
        assert_eq!(read(contents).summary(), [(*what, 1, 2)], "{contents}");
        assert_eq!(read(&format!("\n\n{contents}\n{contents}")).summary(), [(*what, 2, 4)], "{contents}");
    }
}

#[test]
fn t_kicad_03_what_the_model_refuses_is_listed_with_its_reason() {
    let track = |start: &str, width: &str| {
        format!("(segment (start {start}) (end 110 110) (width {width}) (layer \"F.Cu\") (net \"\"))")
    };
    let cases = [
        (track("100 100", "0"), "tracks: "),
        (track("1100.1 100", "0.2"), "tracks: "),
        ("(via (at 100 1100.1) (size 0.6) (drill 0.3) (layers \"F.Cu\" \"B.Cu\") (net \"\"))".into(), "vias: "),
        ("(via (at 100 100) (size 0.6) (drill 0.6) (layers \"F.Cu\" \"B.Cu\") (net \"\"))".into(), "vias: "),
        ("(zone (net \"\") (layer \"F.Cu\") (polygon (pts (xy 1 1) (xy 2 2))))".into(), "areas: "),
        (footprint("(at 9000 9000)"), "footprints: "),
        ("(gr_circle (center 5000 100) (end 5001 100) (width 0.1) (layer \"F.SilkS\"))".into(), "drawings: "),
        ("(gr_line (start 5000 100) (end 5001 100) (width 0.1) (layer \"Edge.Cuts\"))".into(), "pieces of the edge: "),
        ("(gr_text \"x\" (at 100 -1000) (layer \"F.SilkS\"))".into(), "texts: "),
    ];
    for (contents, expected) in cases {
        let read = read(&contents);
        let [(what, 1, 2)] = read.summary()[..] else { panic!("{contents}: {:?}", read.left_out) };
        assert!(what.starts_with(expected), "{contents}: {what}");
        let board = read.board;
        assert_eq!((board.tracks.len(), board.vias.len(), board.areas.len()), (0, 0, 0), "{contents}");
        assert_eq!((board.loose.len(), board.drawings.len(), board.texts.len()), (0, 0, 0), "{contents}");
    }
}

#[test]
fn t_kicad_03_what_changes_nothing_is_not_listed() {
    let read = read(
        r#"(generator "pcbnew") (generator_version "10.0") (paper "A4") (embedded_fonts no)
        (general (thickness 1.6) (legacy_teardrops no))
        (setup (pad_to_mask_clearance 0) (solder_mask_min_width 0) (allow_soldermask_bridges_in_footprints no)
            (tenting (front yes) (back yes)) (covering (front no) (back no)) (plugging (front no) (back no))
            (capping no) (filling no) (grid_origin 100 100) (pcbplotparams (viasonmask no) (mode 1)))
        (layers (0 "F.Cu" signal) (2 "B.Cu" signal) (9 "F.Adhes" user "F.Adhesive") (5 "F.SilkS" user "F.Silkscreen")
            (17 "Dwgs.User" user "User.Drawings") (31 "F.CrtYd" user "F.Courtyard") (39 "User.1" user))
        (via (at 110 110) (size 0.6) (drill 0.3) (layers "F.Cu" "B.Cu") (tenting none) (remove_unused_layers no)
            (free no) (zone_layer_connections) (net "GND") (uuid "00000000-0000-4000-8000-000000000001"))
        (via (at 112 110) (size 0.6) (drill 0.3) (layers "F.Cu" "B.Cu") (tenting (front none) (back yes))
            (remove_unused_layers yes) (keep_end_layers yes) (zone_layer_connections "F.Cu" "B.Cu") (net "GND"))
        (via (at 114 110) (size 0.6) (drill 0.3) (layers "F.Cu" "B.Cu") (start_end_only yes) (net "GND"))
        (segment (start 110 110) (end 120 110) (width 0.2) (locked no) (layer "F.Cu") (net "GND")
            (uuid "00000000-0000-4000-8000-000000000002"))
        (zone (net "GND") (net_name "GND") (layers "F.Cu" "B.Cu") (uuid "00000000-0000-4000-8000-000000000003")
            (hatch edge 0.5) (connect_pads (clearance 0.5)) (min_thickness 0.25) (filled_areas_thickness no)
            (fill yes (thermal_gap 0.5) (thermal_bridge_width 0.5) (island_removal_mode 0))
            (polygon (pts (xy 110 110) (xy 120 110) (xy 120 120)))
            (filled_polygon (layer "F.Cu") (island) (pts (xy 110 110) (xy 120 110) (xy 120 120))))
        (footprint "F" (locked yes) (placed yes) (layer "F.Cu") (uuid "00000000-0000-4000-8000-000000000004")
            (at 110 110) (path "/1") (sheetname "/") (sheetfile "a.kicad_sch") (units (unit (name "A") (pins "1")))
            (property "Reference" "R1" (at 0 0 0) (layer "F.SilkS"))
            (property "Maker" "Example" (at 0 0 0) (layer "F.Fab") (hide yes))
            (property "Datasheet" "" (at 0 0 0) (layer "F.Fab"))
            (property ki_fp_filters "R_*"))"#,
    );
    assert_eq!(read.summary(), []);
}
