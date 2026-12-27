//! Symbols as they stand on a sheet.

use allsmith_electronics_model::{Frame, Presence, TextPlace, Turn};

use super::{
    places::rounded,
    sheet::Sheet,
    standing::{About, Standing},
};
use crate::{
    escapes::{protected, written_field, written_setting},
    simulation::Fields,
    write::{
        ids::derived,
        list::Lists,
        names::Names,
        symbol::{HIDDEN, pins_once},
    },
};

impl Standing<'_> {
    pub fn write(&self, lists: &mut Lists, sheet: &Sheet, names: &Names) {
        let About { presence, is_fitted, is_out_of_simulation, .. } = &*self.about;
        let Presence { in_bill, on_board, in_placement } = *presence;
        lists.list("symbol", |lists| {
            lists.named("lib_id", &names.symbol(self.symbol.id));
            self.write_place(lists);
            lists.list("unit", |lists| lists.count(self.place.unit.into()));
            lists.list("body_style", |lists| lists.count(1));
            lists.flag("exclude_from_sim", *is_out_of_simulation);
            lists.flag("in_bom", in_bill);
            lists.flag("on_board", on_board);
            lists.flag("in_pos_files", in_placement);
            lists.flag("dnp", !is_fitted);
            lists.id(&self.id);
            self.write_fields(lists);
            self.write_pins(lists);
            lists.list("instances", |lists| {
                lists.list("project", |lists| {
                    lists.text(&names.project);
                    lists.list("path", |lists| {
                        lists.text(&sheet.path);
                        lists.named("reference", &written_field(&self.about.reference));
                        lists.list("unit", |lists| lists.count(self.place.unit.into()));
                    });
                });
            });
        });
    }

    /// KiCad writes a mirrored symbol that is turned as one that is upside down after another half turn, which is the
    /// same.
    fn write_place(&self, lists: &mut Lists) {
        let place = &self.place;
        let is_flat = place.turn == Turn::None;
        let turn = if place.mirrored && !is_flat { place.turn + Turn::Half } else { place.turn };
        lists.list("at", |lists| {
            lists.point(place.at);
            lists.angle(turn.into());
        });
        if place.mirrored {
            lists.list("mirror", |lists| lists.word(if is_flat { "y" } else { "x" }));
        }
    }

    fn write_fields(&self, lists: &mut Lists) {
        let about = &self.about;
        let frame = Frame::on_page(self.place.at, self.place.turn, self.place.mirrored);
        let [reference, value] = self.texts().map(|text| TextPlace { at: rounded(frame.point(text.at)), ..text });
        let hidden = TextPlace { at: self.place.at, ..HIDDEN };
        lists.page_field("Reference", &written_field(&about.reference), &reference);
        lists.page_field("Value", &written_field(&about.value), &value);
        lists.page_field("Footprint", &written_field(&about.footprint), &hidden);
        for (name, text) in &about.fields {
            let text = if Fields::is_one(name) { written_setting(text) } else { written_field(text) };
            lists.page_field(&protected(name), &text, &hidden);
        }
    }

    /// KiCad lists the pins of all units at each of them.
    fn write_pins(&self, lists: &mut Lists) {
        for (index, pin) in pins_once(self.symbol).enumerate() {
            lists.list("pin", |lists| {
                lists.text(&protected(&pin.number));
                lists.id(&derived(&format!("{}:pin:{index}", self.id)));
            });
        }
    }
}
