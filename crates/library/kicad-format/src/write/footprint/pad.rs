//! Pads.

use allsmith_electronics_model::{Angle, Length, Pad, PadBase, PadKind, PadRules, PadShape, Point, Ratio, Size};

use crate::{
    escapes,
    kinds::Kind,
    write::{list::Lists, shape::pieces},
};

/// What a pad gets from the schematic. Net and pin are as they stand in files.
#[derive(Debug, Clone, Default)]
pub(in crate::write) struct PadLink {
    pub net: Option<String>,
    /// Name and kind of the pin.
    pub pin: Option<(String, String)>,
}

pub(super) fn write(lists: &mut Lists, pad: &Pad, link: Option<&PadLink>, turned_by: Angle, id: &str) {
    let has_copper = pad.layers.iter().any(|layer| layer.copper().is_some());
    let can_have_number = has_copper && pad.kind != PadKind::Hole;
    if !can_have_number && !pad.number.is_empty() {
        lists.leave_out("numbers of holes and openings");
    }
    let number = if can_have_number { &*pad.number } else { "" };
    let (shape, size) = outline(&pad.shape);
    lists.list("pad", |lists| {
        lists.text(&escapes::protected(number));
        lists.word(pad.kind.word());
        lists.word(shape);
        lists.list("at", |lists| {
            lists.point(pad.at);
            let angle = pad.angle + turned_by;
            if angle != Angle::ZERO {
                lists.angle(angle);
            }
        });
        lists.list("size", |lists| lists.size(size));
        write_hole(lists, pad.hole, pad.offset);
        lists.layers(pad.layers);
        if pad.kind == PadKind::Through {
            lists.flag("remove_unused_layers", false);
        }
        if let PadShape::Rounded { size, radius } = &pad.shape
            && *radius > Length::ZERO
        {
            let ratio = radius.nm() as f64 / size.smaller().nm() as f64;
            lists.list("roundrect_rratio", |lists| lists.fraction(ratio));
        }
        let PadLink { net, pin } = link.cloned().unwrap_or_default();
        if let Some(net) = net {
            lists.named("net", &net);
        }
        if let Some((name, kind)) = pin {
            if !name.is_empty() {
                lists.named("pinfunction", &name);
            }
            lists.named("pintype", &kind);
        }
        if has_copper {
            write_rules(lists, &pad.rules);
        }
        if let PadShape::Custom { base, drawings, .. } = &pad.shape {
            let base = match base {
                PadBase::Circle => "circle",
                PadBase::Rectangle => "rect",
            };
            lists.list("options", |lists| {
                lists.list("clearance", |lists| lists.word("outline"));
                lists.list("anchor", |lists| lists.word(base));
            });
            let drawings = drawings.iter().flat_map(|drawing| pieces(&drawing.shape, drawing.width, drawing.filled));
            lists.list("primitives", |lists| drawings.for_each(|piece| lists.pad_drawing(&piece)));
        }
        lists.id(id);
    });
}

fn outline(shape: &PadShape) -> (&'static str, Size) {
    match shape {
        PadShape::Circle { diameter } => ("circle", Size::square(*diameter)),
        PadShape::Oval { size } => ("oval", *size),
        PadShape::Rounded { size, radius } if *radius > Length::ZERO => ("roundrect", *size),
        PadShape::Rectangle { size } | PadShape::Rounded { size, .. } => ("rect", *size),
        PadShape::Custom { size, .. } => ("custom", *size),
    }
}

/// KiCad keeps the offset of the copper here, also of a pad without a hole.
fn write_hole(lists: &mut Lists, hole: Option<Size>, offset: Point) {
    if hole.is_none() && offset == Point::ORIGIN {
        return;
    }
    lists.list("drill", |lists| {
        if let Some(Size { width, height }) = hole {
            if width != height {
                lists.word("oval");
            }
            lists.length(width);
            if width != height {
                lists.length(height);
            }
        }
        if offset != Point::ORIGIN {
            lists.placed("offset", offset);
        }
    });
}

fn write_rules(lists: &mut Lists, rules: &PadRules) {
    let PadRules { clearance, mask_margin, paste_margin, paste_ratio, area, spoke_width, spoke_gap } = *rules;
    let measured = |lists: &mut Lists, name: &'static str, length: Option<Length>| {
        length.into_iter().for_each(|length| lists.measured(name, length));
    };
    measured(lists, "solder_mask_margin", mask_margin);
    measured(lists, "solder_paste_margin", paste_margin);
    if let Some(ratio) = paste_ratio {
        write_ratio(lists, "solder_paste_margin_ratio", ratio);
    }
    measured(lists, "clearance", clearance);
    if let Some(join) = area {
        lists.list("zone_connect", |lists| lists.word(join.word()));
    }
    measured(lists, "thermal_bridge_width", spoke_width);
    measured(lists, "thermal_gap", spoke_gap);
}

fn write_ratio(lists: &mut Lists, name: &'static str, ratio: Ratio) {
    lists.list(name, |lists| lists.ratio(ratio));
}
