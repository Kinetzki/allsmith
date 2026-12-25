//! Tracks and vias.

use allsmith_electronics_model::{CopperLayer, Layer, NetName, Track, Via};

use crate::write::{list::Lists, nets::NetNames};

impl Lists {
    /// Copper without a net says so with an empty name.
    pub fn net(&mut self, net: Option<&NetName>, names: &NetNames) {
        self.named("net", &net.map(|net| names.written(net)).unwrap_or_default());
    }
}

pub fn write_track(lists: &mut Lists, track: &Track, names: &NetNames) {
    lists.list("segment", |lists| {
        lists.placed("start", track.from);
        lists.placed("end", track.to);
        lists.measured("width", track.width);
        lists.layer(Layer::Copper(track.layer));
        lists.net(track.net.as_ref(), names);
        lists.id(&track.id.to_string());
    });
}

pub fn write_via(lists: &mut Lists, via: &Via, names: &NetNames) {
    let reaches = [via.from, via.to].map(|layer| [CopperLayer::FRONT, CopperLayer::BACK].contains(&layer));
    lists.list("via", |lists| {
        match reaches {
            [true, true] => {}
            [false, false] => lists.word("buried"),
            _ => lists.word("blind"),
        }
        lists.placed("at", via.at);
        lists.measured("size", via.diameter);
        lists.measured("drill", via.hole);
        lists.list("layers", |lists| [via.from, via.to].iter().for_each(|layer| lists.text(&layer.to_string())));
        lists.net(via.net.as_ref(), names);
        lists.id(&via.id.to_string());
    });
}
