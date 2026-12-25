use std::collections::BTreeMap;

use allsmith_electronics_state::FootprintOwner;

use crate::{
    grid::{At, Spot},
    labels::Label,
    lists::Lists,
};

/// Everything that tracks can lead to and that is neither a track nor a via.
#[derive(Default)]
pub struct Components {
    pins: Vec<Vec<Pin>>,
    of_footprints: BTreeMap<FootprintOwner, usize>,
}

pub struct Pin {
    pub padstack: Label,
    pub at: Spot,
    pub distance: Label,
    pub nets: Vec<usize>,
}

impl Components {
    /// The router lets pins of one component touch each other, so those of a footprint stay together. What belongs to
    /// none becomes a component of its own.
    pub fn add(&mut self, footprint: Option<FootprintOwner>, pin: Pin) {
        let next = self.pins.len();
        let index = footprint.map_or(next, |footprint| *self.of_footprints.entry(footprint).or_insert(next));
        if index == next {
            self.pins.push(Vec::new());
        }
        self.pins[index].push(pin);
    }

    /// All of them stand at the origin and do not move, because their pins have their places on the board already.
    pub fn write_places(&self, placement: &mut Lists) {
        for (index, pins) in self.pins.iter().enumerate() {
            placement.around(format_args!("component {}", Label::Image(index)), |component| {
                component.around(format_args!("place {} 0 0 front 0", Label::Component(index)), |place| {
                    place.add("lock_type position");
                    for (index, pin) in pins.iter().enumerate() {
                        place.add(format_args!("pin {} (clearance_class {})", Label::Pin(index), pin.distance));
                    }
                });
            });
        }
    }

    pub fn write_images(&self, library: &mut Lists) {
        for (index, pins) in self.pins.iter().enumerate() {
            library.around(format_args!("image {}", Label::Image(index)), |image| {
                for (index, pin) in pins.iter().enumerate() {
                    image.add(format_args!("pin {} {} {}", pin.padstack, Label::Pin(index), At(pin.at)));
                }
            });
        }
    }

    pub fn write_nets(&self, network: &mut Lists, count: usize) {
        let mut members = vec![String::new(); count];
        for (component, pins) in self.pins.iter().enumerate() {
            for (index, pin) in pins.iter().enumerate() {
                for net in &pin.nets {
                    members[*net].push_str(&format!(" {}-{}", Label::Component(component), Label::Pin(index)));
                }
            }
        }
        for (index, pins) in members.iter().enumerate() {
            match pins.is_empty() {
                true => network.add(format_args!("net {}", Label::Net(index))),
                false => network.add(format_args!("net {} (pins{pins})", Label::Net(index))),
            }
        }
    }
}
