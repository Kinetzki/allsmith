//! What holds for the whole board, as far as its file says it. The rest stands in the settings of the project.

use allsmith_electronics_model::{Board, Length, Openings, Point, Ratio};

use super::stackup;
use crate::write::list::Lists;

/// How KiCad makes files for factories. These are its own choices for a new board, except that places are counted from
/// our origin.
const PLOTTING: [(&str, &str); 31] = [
    ("layerselection", "0x00000000_00000000_55555555_5755f5ff"),
    ("plot_on_all_layers_selection", "0x00000000_00000000_00000000_00000000"),
    ("disableapertmacros", "no"),
    ("usegerberextensions", "no"),
    ("usegerberattributes", "yes"),
    ("usegerberadvancedattributes", "yes"),
    ("creategerberjobfile", "yes"),
    ("dashed_line_dash_ratio", "12"),
    ("dashed_line_gap_ratio", "3"),
    ("svgprecision", "4"),
    ("plotframeref", "no"),
    ("mode", "1"),
    ("useauxorigin", "yes"),
    ("pdf_front_fp_property_popups", "yes"),
    ("pdf_back_fp_property_popups", "yes"),
    ("pdf_metadata", "yes"),
    ("pdf_single_document", "no"),
    ("dxfpolygonmode", "yes"),
    ("dxfimperialunits", "yes"),
    ("dxfusepcbnewfont", "yes"),
    ("psnegative", "no"),
    ("psa4output", "no"),
    ("plot_black_and_white", "yes"),
    ("sketchpadsonfab", "no"),
    ("plotpadnumbers", "no"),
    ("hidednponfab", "no"),
    ("sketchdnponfab", "yes"),
    ("crossoutdnponfab", "yes"),
    ("subtractmaskfromsilk", "no"),
    ("outputformat", "1"),
    ("mirror", "no"),
];

pub fn write_general(lists: &mut Lists, thickness: Length) {
    lists.list("general", |lists| {
        lists.measured("thickness", thickness);
        lists.flag("legacy_teardrops", false);
    });
}

pub fn write(lists: &mut Lists, board: &Board) {
    let Openings { mask_margin, paste_margin, paste_ratio, covers_vias } = board.openings;
    lists.list("setup", |lists| {
        stackup::write(lists, board);
        lists.measured("pad_to_mask_clearance", mask_margin);
        if paste_margin != Length::ZERO {
            lists.measured("pad_to_paste_clearance", paste_margin);
        }
        if paste_ratio != Ratio::ZERO {
            lists.list("pad_to_paste_clearance_ratio", |lists| lists.ratio(paste_ratio));
        }
        lists.flag("allow_soldermask_bridges_in_footprints", false);
        let sides = [("tenting", covers_vias), ("covering", [false; 2]), ("plugging", [false; 2])];
        for (name, [front, back]) in sides {
            lists.list(name, |lists| {
                lists.flag("front", front);
                lists.flag("back", back);
            });
        }
        lists.flag("capping", false);
        lists.flag("filling", false);
        lists.placed("aux_axis_origin", Point::ORIGIN);
        lists.placed("grid_origin", Point::ORIGIN);
        lists.list("pcbplotparams", |lists| {
            for (name, value) in PLOTTING {
                lists.list(name, |lists| lists.word(value));
            }
            for name in ["drillshape", "scaleselection"] {
                lists.list(name, |lists| lists.count(1));
            }
            lists.named("outputdirectory", "");
        });
    });
}
