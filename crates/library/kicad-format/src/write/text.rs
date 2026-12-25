//! How texts stand and look.

use allsmith_electronics_model::{
    Angle, Horizontal, Layer, LayerText, Length, Side, Size, TextPlace, TextStyle, Vertical,
};

use super::list::Lists;
use crate::{effects::usual_pen, escapes, measures::Editor};

/// KiCad moves the sizes of all letters into this range.
const SMALLEST: Length = Length::from_um(1);
const LARGEST: Length = Length::from_um(250_000);
/// KiCad puts the reference or value of a component in for these, wherever they stand in a text on a board.
const SHORT_VARIABLES: [&str; 2] = ["%R", "%V"];

/// The place of a text in a footprint that is turned by this angle. KiCad leaves none of them on its head, and neither
/// do we, but only ours keep their anchor on the same side then.
pub(super) fn in_footprint(place: &TextPlace, turned_by: Angle) -> TextPlace {
    let place = TextPlace { angle: place.angle + turned_by, ..*place };
    if place.angle.is_on_its_head() { place.turned_around() } else { place }
}

impl Lists {
    /// A text that people read. Of the variables in it, only `known` ones stay some.
    pub fn shown(&mut self, text: &str, known: &[&str]) {
        self.text(&escapes::written(text, known));
    }

    /// The same for a text on a layer.
    pub fn drawn(&mut self, text: &str, known: &[&str]) {
        if SHORT_VARIABLES.iter().any(|variable| text.contains(variable)) {
            self.leave_out("percent signs that KiCad takes for variables");
        }
        if escapes::has_guarded(text, known) {
            self.leave_out("backslashes in front of variables");
        }
        self.shown(text, known);
    }

    /// What follows the words of a text on a layer: `(at 0 0 90) (layer "F.SilkS") (hide yes) (uuid "…") (effects …)`
    pub fn standing(&mut self, layer: Layer, place: &TextPlace, id: &str) {
        self.text_place(place);
        self.layer(layer);
        if place.hidden {
            self.flag("hide", true);
        }
        self.id(id);
        // Seen from the front, a text that reads right from the back is mirrored.
        self.effects(&place.style, layer.side() == Some(Side::Back));
    }

    /// `(property "Value" "10k" …)`
    pub fn field(&mut self, name: &str, text: &LayerText, id: &str) {
        self.list("property", |lists| {
            lists.text(name);
            lists.shown(&text.text, &[]);
            lists.standing(text.layer, &text.place, id);
        });
    }

    pub fn effects(&mut self, style: &TextStyle, is_mirrored: bool) {
        self.styled(style, is_mirrored, None);
    }

    /// The same on a page or in a symbol, where most texts leave the pen to KiCad.
    pub fn page_effects(&mut self, style: &TextStyle) {
        self.styled(style, false, Some(usual_pen(style.size, Editor::Symbols)));
    }

    fn styled(&mut self, style: &TextStyle, is_mirrored: bool, usual_pen: Option<Length>) {
        let Size { width, height } = style.size;
        let size = Size::new(width.clamp(SMALLEST, LARGEST), height.clamp(SMALLEST, LARGEST));
        if size != style.size {
            self.leave_out("sizes of letters that KiCad does not allow");
        }
        let pen = if Some(style.pen) == usual_pen { None } else { Some(self.pen(style.pen, size)) };
        self.list("effects", |lists| {
            lists.list("font", |lists| {
                lists.list("size", |lists| lists.size(Size::new(size.height, size.width)));
                if let Some(pen) = pen {
                    lists.measured("thickness", pen);
                }
                if style.italic {
                    lists.flag("italic", true);
                }
            });
            lists.anchor(style, is_mirrored);
        });
    }

    /// The nearest width that KiCad writes a text with.
    fn pen(&mut self, wanted: Length, size: Size) -> Length {
        let widest = Length::from_nm((size.smaller().nm() as f64 / 4.0).round() as i64);
        // A single step stands for the usual width.
        let thinnest = self.step() + self.step();
        let pen = wanted.clamp(thinnest, widest.max(thinnest));
        if pen != wanted {
            self.leave_out("pens that are too thin or too wide for their letters");
        }
        pen
    }

    fn anchor(&mut self, style: &TextStyle, is_mirrored: bool) {
        let horizontal = match style.horizontal {
            Horizontal::Left => Some("left"),
            Horizontal::Center => None,
            Horizontal::Right => Some("right"),
        };
        let vertical = match style.vertical {
            Vertical::Top => Some("top"),
            Vertical::Center => None,
            Vertical::Bottom => Some("bottom"),
        };
        let words: Vec<&str> = [horizontal, vertical, is_mirrored.then_some("mirror")].into_iter().flatten().collect();
        if !words.is_empty() {
            self.list("justify", |lists| words.into_iter().for_each(|word| lists.word(word)));
        }
    }
}
