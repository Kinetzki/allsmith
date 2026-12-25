//! Pins of symbols.

use allsmith_electronics_model::{Length, Pin, Size};

use crate::{effects::USUAL_SIZE, escapes, kinds::Kind, symbol::stands_for_others, write::list::Lists};

impl Lists {
    pub(super) fn pin(&mut self, pin: &Pin) {
        if stands_for_others(&pin.number) {
            self.leave_out("numbers of pins that KiCad takes for several");
        }
        self.list("pin", |lists| {
            lists.word(pin.kind.word());
            lists.word(pin.shape.word());
            lists.list("at", |lists| {
                lists.point(pin.at);
                lists.angle(pin.turn.into());
            });
            lists.measured("length", pin.length.max(Length::ZERO));
            if pin.hidden {
                lists.flag("hide", true);
            }
            lists.pin_label("name", &pin.name);
            lists.pin_label("number", &pin.number);
        });
    }

    fn pin_label(&mut self, name: &'static str, text: &str) {
        self.list(name, |lists| {
            lists.text(&escapes::protected(text));
            lists.list("effects", |lists| {
                lists.list("font", |lists| lists.list("size", |lists| lists.size(Size::square(USUAL_SIZE))));
            });
        });
    }
}
