use std::collections::BTreeMap;

use allsmith_copper_geometry::CopperShape;
use allsmith_electronics_model::{Patch, Point};

use crate::{
    grid::{Um, steps_up},
    ground::Ground,
    labels::Label,
    lists::Lists,
    surfaces::{Surface, surfaces},
};

/// The shapes of pads and laid vias on each layer. Equal ones are shared, because the router looks through all of them
/// for every pad.
#[derive(Default)]
pub struct Padstacks {
    names: BTreeMap<String, Label>,
}

impl Padstacks {
    /// `at` is where tracks end.
    pub fn name(&mut self, ground: &Ground, shape: &CopperShape, at: Point) -> Label {
        let seen =
            |patches: &[Patch]| -> Vec<Surface> { patches.iter().flat_map(|patch| surfaces(patch, at)).collect() };
        let copper = seen(&shape.patches);
        let hole = ground.plated_hole(shape.item);
        // The wall of a hole also conducts where the pad has no copper.
        let wall = hole.map_or_else(Vec::new, |hole| seen(std::slice::from_ref(&hole.patch)));
        let mut content = Lists::default();
        for index in 0..ground.layers.len() {
            let is_drilled = hole.is_some_and(|hole| ground.is_on(hole.layers, index));
            let on_layer = match ground.is_on(shape.layers, index) {
                true => &copper,
                false if is_drilled => &wall,
                false => continue,
            };
            for surface in on_layer {
                content.add(format_args!("shape ({})", surface.on(Label::Layer(index))));
            }
        }
        content.add("attach off");
        // Without a word about it, the router would guess a hole. Of a slot it knows only the width.
        let drill = hole.map_or(0, |hole| 2 * hole.patch.radius);
        content.add(format_args!("freerouting_drill_diameter {}", Um(steps_up(drill))));
        let next = Label::Padstack(self.names.len());
        *self.names.entry(content.into_text()).or_insert(next)
    }

    pub fn write(&self, library: &mut Lists) {
        for (content, name) in &self.names {
            library.around(format_args!("padstack {name}"), |padstack| padstack.append(content));
        }
    }
}
