//! Fields of symbols and sheets.

use allsmith_electronics_model::TextPlace;

use super::list::Lists;

/// Names and texts are given as they stand in the file.
impl Lists {
    /// Of a symbol in a library: `(property "Value" "R" (at 0 0 0) (show_name no) (do_not_autoplace no) ...)`
    pub fn symbol_field(&mut self, name: &str, text: &str, place: &TextPlace) {
        self.placed_field(name, text, place, |lists| {
            lists.field_marks();
            lists.hide(place);
        });
    }

    /// Of something that stands on a page, which has the same in another order.
    pub fn page_field(&mut self, name: &str, text: &str, place: &TextPlace) {
        self.placed_field(name, text, place, |lists| {
            lists.hide(place);
            lists.field_marks();
        });
    }

    /// `(at 0 0 90)`
    pub fn text_place(&mut self, place: &TextPlace) {
        self.list("at", |lists| {
            lists.point(place.at);
            lists.angle(place.angle);
        });
    }

    fn placed_field(&mut self, name: &str, text: &str, place: &TextPlace, marks: impl FnOnce(&mut Self)) {
        self.list("property", |lists| {
            lists.text(name);
            lists.text(text);
            lists.text_place(place);
            marks(lists);
            lists.page_effects(&place.style);
        });
    }

    fn field_marks(&mut self) {
        self.flag("show_name", false);
        self.flag("do_not_autoplace", false);
    }

    fn hide(&mut self, place: &TextPlace) {
        if place.hidden {
            self.flag("hide", true);
        }
    }
}
