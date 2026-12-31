//! What a footprint holds, in a library and on a board alike.

mod keepout;
mod model;
mod pad;

use std::collections::BTreeMap;

use allsmith_electronics_model::{
    Angle, Footprint, Keepout, Layer, LayerText, Length, Mount, Point, Presence, REFERENCE, Side, TextPlace, TextStyle,
    VALUE,
};

pub(super) use keepout::{bans, hatching};
pub(super) use pad::PadLink;

use super::{grid::Grid, ids::derived, list::Lists, shape::Owner, shapes::ShapeFolder, text::in_footprint};
use crate::{escapes, footprint::contents::pads_of_group, shape_fields};

/// Fields that every footprint of KiCad has besides reference and value.
pub(super) const DATASHEET: &str = "Datasheet";
pub(super) const DESCRIPTION: &str = "Description";
/// Where KiCad puts them, on the layer that shows the body.
const FIELD_PLACE: TextPlace = TextPlace {
    at: Point::ORIGIN,
    angle: Angle::ZERO,
    style: TextStyle::plain(Length::from_um(1270), Length::from_um(150)),
    hidden: true,
};

/// What ties a footprint to a component of the schematic. Empty for one that stands for none.
#[derive(Debug, Clone, Default)]
pub(super) struct Link {
    /// The ids of the sheets above one of its symbols, and that of the symbol.
    pub path: String,
    /// The names of those sheets, with a `/` around each, and the file of the last one.
    pub sheet: String,
    pub file: String,
    /// Names and texts of all fields but reference and value, as they are shown.
    pub fields: Vec<(String, String)>,
    /// The names of its units and the numbers of their pins.
    pub units: Vec<(String, Vec<String>)>,
}

/// A footprint ready to be written.
pub(super) struct Body<'a> {
    /// As it lies there: turned over if it is on the back, with its own places for reference and value.
    pub footprint: &'a Footprint,
    pub keywords: &'a str,
    pub reference: &'a str,
    pub value: &'a str,
    /// All ids in it are derived from this.
    pub seed: &'a str,
    pub side: Side,
    /// Texts and pads name their angles from the board's point of view.
    pub turned_by: Angle,
    /// Seen from `keepout_grid`, unlike everything else.
    pub keepouts: &'a [Keepout],
    pub keepout_grid: Grid,
    pub presence: Presence,
    pub is_fitted: bool,
    /// Whether no schematic has it on purpose.
    pub only_on_board: bool,
    pub link: &'a Link,
    /// For each pad, or none at all.
    pub pads: &'a [PadLink],
    /// Where KiCad finds the 3D shapes that are not its own.
    pub shapes: &'a ShapeFolder,
}

fn id_of(seed: &str, what: &str, index: usize) -> String {
    derived(&format!("{seed}:{what}:{index}"))
}

/// Of a pad of the footprint that has this seed.
pub(super) fn pad_id(seed: &str, index: usize) -> String {
    id_of(seed, "pad", index)
}

impl Body<'_> {
    pub fn write(&self, lists: &mut Lists) {
        let Self { footprint, link, .. } = self;
        if !footprint.description.is_empty() {
            lists.named("descr", &escapes::protected(&footprint.description));
        }
        if !self.keywords.is_empty() {
            lists.named("tags", &escapes::protected(self.keywords));
        }
        self.write_fields(lists);
        if !link.path.is_empty() {
            lists.named("path", &link.path);
            lists.named("sheetname", &link.sheet);
            lists.named("sheetfile", &link.file);
            self.write_units(lists);
        }
        self.write_marks(lists);
        self.write_net_ties(lists);
        lists.flag("duplicate_pad_numbers_are_jumpers", false);
        self.write_drawings(lists);
        for (index, pad) in footprint.pads.iter().enumerate() {
            pad::write(lists, pad, self.pads.get(index), self.turned_by, &pad_id(self.seed, index));
        }
        lists.within(self.keepout_grid, |lists| {
            for (index, keepout) in self.keepouts.iter().enumerate() {
                keepout::write(lists, keepout, &self.id("keepout", index));
            }
        });
        if footprint.height.is_some() {
            lists.leave_out("heights of components");
        }
        lists.flag("embedded_fonts", false);
        footprint.models.iter().for_each(|model| model::write(lists, model, self.shapes));
    }

    fn id(&self, what: &str, index: usize) -> String {
        id_of(self.seed, what, index)
    }

    fn write_fields(&self, lists: &mut Lists) {
        let footprint = self.footprint;
        for (name, own, text, variable) in [
            ("Reference", &footprint.reference_text, self.reference, REFERENCE),
            ("Value", &footprint.value_text, self.value, VALUE),
        ] {
            if own.text != variable {
                lists.leave_out("words around references and values");
            }
            let place = in_footprint(&own.place, self.turned_by);
            lists.field(name, &LayerText { layer: own.layer, text: text.to_owned(), place }, &self.id(name, 0));
        }
        let usual = [DATASHEET, DESCRIPTION].map(|name| (name.to_owned(), String::new()));
        let fields = if self.link.fields.is_empty() { &usual[..] } else { &self.link.fields };
        let mut write = |what: &str, index: usize, (name, text): &(String, String)| {
            let place = in_footprint(&FIELD_PLACE, self.turned_by);
            let text = LayerText { layer: Layer::Body(self.side), text: text.clone(), place };
            lists.field(&escapes::protected(name), &text, &self.id(what, index));
        };
        fields.iter().enumerate().for_each(|(index, field)| write("field", index, field));
        // KiCad has one field for a name, so of two shapes with the same file the first one counts.
        let of_shape = |shape| Some(shape_fields::of(shape, self.shapes.file_of(shape)?));
        let about_shapes: BTreeMap<String, String> =
            footprint.models.iter().rev().filter_map(of_shape).flatten().collect();
        about_shapes.into_iter().enumerate().for_each(|(index, field)| write("shape field", index, &field));
    }

    fn write_units(&self, lists: &mut Lists) {
        lists.list("units", |lists| {
            for (name, pins) in &self.link.units {
                lists.list("unit", |lists| {
                    lists.named("name", name);
                    lists.list("pins", |lists| pins.iter().for_each(|pin| lists.text(&escapes::protected(pin))));
                });
            }
        });
    }

    fn write_marks(&self, lists: &mut Lists) {
        let mount = match self.footprint.mount {
            Mount::Surface => Some("smd"),
            Mount::ThroughHole => Some("through_hole"),
            Mount::Other => None,
        };
        let marks = [
            ("board_only", self.only_on_board),
            ("exclude_from_pos_files", !self.presence.in_placement),
            ("exclude_from_bom", !self.presence.in_bill),
            ("dnp", !self.is_fitted),
        ];
        let marks = marks.into_iter().filter(|(_, is_set)| *is_set).map(|(mark, _)| mark);
        let words: Vec<&str> = mount.into_iter().chain(marks).collect();
        if !words.is_empty() {
            lists.list("attr", |lists| words.into_iter().for_each(|word| lists.word(word)));
        }
    }

    fn write_net_ties(&self, lists: &mut Lists) {
        let groups = &self.footprint.net_ties;
        if groups.is_empty() {
            return;
        }
        lists.list("net_tie_pad_groups", |lists| {
            for group in groups {
                let pads: Vec<String> = group.iter().map(|pad| pad.replace('\\', "\\\\").replace(',', "\\,")).collect();
                let written = pads.join(", ");
                if pads_of_group(&written) != *group {
                    lists.leave_out("blanks at the ends of the numbers of pads that join nets");
                }
                lists.text(&escapes::protected(&written));
            }
        });
    }

    fn write_drawings(&self, lists: &mut Lists) {
        for (index, drawing) in self.footprint.drawings.iter().enumerate() {
            let id = |piece: usize| self.id(&format!("drawing:{index}"), piece);
            lists.drawing(Owner::Footprint, drawing, None, id);
        }
        for (index, text) in self.footprint.texts.iter().enumerate() {
            lists.list("fp_text", |lists| {
                lists.word("user");
                lists.drawn(&text.text, &[REFERENCE, VALUE]);
                lists.standing(text.layer, &in_footprint(&text.place, self.turned_by), &self.id("text", index));
            });
        }
    }
}
