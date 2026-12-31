//! Collects what a footprint holds, list by list.

use allsmith_electronics_model::{
    Angle, CopperLayer, Footprint, FootprintId, Layer, LayerDrawing, LayerSet, LayerText, Mount, PadRules, Presence,
    REFERENCE, Side, VALUE, check,
    limits::{MAX_MARKS, MAX_PINS},
};

use super::{
    EDITOR,
    drawing::Drawn,
    keepout,
    model::{self, Found},
    pad, pad_rules,
    text::{ON_ITS_HEAD, Standing, TextBox, read_words},
};
use crate::{
    KicadError, LibraryPart, OtherShape, Reading, SymbolSimulation,
    escapes::{has_variables, unguarded},
    geometry::Places,
    left_out::{LeftOuts, PRIVATE},
    reader::{List, Word},
    shape_fields::Origins,
    source_words,
};

const FRONT: Layer = Layer::Copper(CopperLayer::FRONT);
const PRINT: Layer = Layer::Print(Side::Front);
const BODY: Layer = Layer::Body(Side::Front);

/// What a footprint can hold and allsmith has no place for.
const UNKNOWN: [(&str, &str); 11] = [
    ("barcode", "barcodes"),
    ("component_classes", "component classes"),
    ("dimension", "dimensions"),
    ("embedded_files", "embedded files"),
    ("group", "groups"),
    ("image", "pictures"),
    ("jumper_pad_groups", "pads joined inside a part"),
    ("point", "points"),
    ("stackup", "layers that only this footprint has"),
    ("table", "tables"),
    ("variant", "variants"),
];

pub(crate) struct Contents<'v> {
    pub footprint: Footprint,
    keywords: String,
    /// Texts and pads name their angles from the board's point of view.
    pub turned_by: Angle,
    /// For the pads that set none of their own.
    rules: PadRules,
    private_layers: LayerSet,
    other_shapes: Vec<OtherShape>,
    origins: Origins,
    pub left_out: LeftOuts,
    fill_in: &'v dyn Fn(&str) -> String,
}

impl<'v> Contents<'v> {
    /// `fill_in` puts into a text what its variables stand for, as far as that is known where the footprint is.
    pub fn new(name: String, fill_in: &'v dyn Fn(&str) -> String) -> Self {
        let field = |layer: Layer, text: &str| Standing::on(layer).with(text.to_owned());
        let footprint = Footprint {
            id: FootprintId::new(),
            name,
            source: None,
            description: String::new(),
            mount: Mount::Other,
            presence: Presence::default(),
            height: None,
            models: Vec::new(),
            reference_text: field(PRINT, REFERENCE),
            value_text: field(BODY, VALUE),
            pads: Vec::new(),
            drawings: Vec::new(),
            texts: Vec::new(),
            keepouts: Vec::new(),
            net_ties: Vec::new(),
        };
        Self {
            footprint,
            keywords: String::new(),
            turned_by: Angle::ZERO,
            rules: PadRules::default(),
            private_layers: LayerSet::default(),
            other_shapes: Vec::new(),
            origins: Origins::default(),
            left_out: LeftOuts::default(),
            fill_in,
        }
    }

    pub fn complete(self, root: &List<'_, '_>) -> Result<Reading<LibraryPart<Footprint>>, KicadError> {
        let Self { footprint: part, keywords, mut other_shapes, origins, left_out, .. } = self.finish();
        check::footprint(&part).map_err(|error| root.error(error.to_string()))?;
        for OtherShape { shape, .. } in &mut other_shapes {
            // Another program can have written more than ours keep.
            let origin = Some(origins.of(&shape.file)).filter(|origin| check::shape_origin(origin).is_ok());
            shape.origin = origin.or(shape.origin.take());
        }
        let item = LibraryPart { part, keywords, simulation: SymbolSimulation::default(), other_shapes };
        Ok(Reading { item, left_out: left_out.into_list() })
    }

    /// To be called once everything is read, because what holds for all pads may stand behind them.
    pub fn finish(mut self) -> Self {
        for pad in &mut self.footprint.pads {
            pad.rules = pad_rules::with_defaults(pad.rules, &self.rules);
        }
        if let (words, Some(source)) = source_words::split(&self.keywords) {
            self.footprint.source = Some(source);
            self.keywords = words.to_owned();
        }
        self
    }

    pub fn read(&mut self, list: &mut List<'_, '_>, format: u32) -> Result<(), KicadError> {
        if pad::takes_rule(&mut self.rules, list, format)? {
            return Ok(());
        }
        let left_out = &mut self.left_out;
        let footprint = &mut self.footprint;
        match list.name() {
            "descr" => footprint.description = list.text()?.into_owned(),
            "tags" => self.keywords = list.text()?.into_owned(),
            "attr" => self.read_marks(list)?,
            "property" => self.read_property(list)?,
            "fp_text" => self.read_text(list)?,
            "fp_text_box" => self.read_text_box(list)?,
            "fp_arc" | "fp_circle" | "fp_curve" | "fp_line" | "fp_poly" | "fp_rect" => {
                if let Some(drawn) = Drawn::read(list, left_out)? {
                    let drawings = drawn.on_layers(FRONT, list)?;
                    self.add_drawings(drawings, list)?;
                }
            }
            "pad" => self.read_pad(list, format, &mut |_| Ok(()))?,
            "zone" => {
                footprint.keepouts.extend(keepout::read(list, left_out)?);
                list.at_most(MAX_MARKS, footprint.keepouts.len(), "keep-out areas")?;
            }
            "model" => {
                match model::read(list, left_out)? {
                    Some(Found::InKicadsFolder(shape)) => footprint.models.push(shape),
                    Some(Found::Elsewhere(path, shape)) => {
                        self.other_shapes.push(OtherShape { path, shape, after: footprint.models.len() });
                    }
                    None => {}
                }
                list.at_most(MAX_MARKS, footprint.models.len() + self.other_shapes.len(), "3D shapes")?;
            }
            "net_tie_pad_groups" => {
                while let Some(word) = list.next_word()? {
                    footprint.net_ties.push(pads_of_group(&word.text()));
                }
            }
            "at" => {
                list.point(EDITOR)?;
                self.turned_by = list.angle()?;
            }
            "layer" => {
                if !list.word()?.raw().starts_with("F.") {
                    left_out.add("sides of footprints", list);
                }
            }
            "private_layers" => self.private_layers = list.layers(left_out)?,
            "embedded_fonts" => left_out.add_if_set("embedded fonts", list)?,
            "duplicate_pad_numbers_are_jumpers" => left_out.add_if_set("pads joined inside a part", list)?,
            "uuid" | "tstamp" | "tedit" | "path" | "sheetname" | "sheetfile" | "units" | "locked" | "placed"
            | "autoplace_cost90" | "autoplace_cost180" => {}
            name => match UNKNOWN.iter().find(|(unknown, _)| *unknown == name) {
                Some((_, what)) => left_out.add(what, list),
                None => left_out.add_unknown(list),
            },
        }
        Ok(())
    }

    /// `on_net` gets the net of the pad.
    pub fn read_pad(
        &mut self,
        list: &mut List<'_, '_>,
        format: u32,
        on_net: &mut dyn FnMut(&mut List<'_, '_>) -> Result<(), KicadError>,
    ) -> Result<(), KicadError> {
        self.footprint.pads.push(pad::read(list, format, self.turned_by, &mut self.left_out, on_net)?);
        list.at_most(MAX_PINS, self.footprint.pads.len(), "pads")
    }

    fn read_marks(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        while let Some(word) = list.next_word()? {
            self.mark(word, list);
        }
        Ok(())
    }

    pub fn mark(&mut self, word: Word<'_>, list: &List<'_, '_>) {
        let footprint = &mut self.footprint;
        match word.raw() {
            "smd" => footprint.mount = Mount::Surface,
            "through_hole" => footprint.mount = Mount::ThroughHole,
            "exclude_from_pos_files" => footprint.presence.in_placement = false,
            "exclude_from_bom" => footprint.presence.in_bill = false,
            "board_only" => self.left_out.add("marks for parts outside the schematic", list),
            "dnp" => self.left_out.add("marks for parts that are not fitted", list),
            "allow_missing_courtyard" => self.left_out.add("marks for a missing courtyard", list),
            "allow_soldermask_bridges" => self.left_out.add("marks for bridges in the solder mask", list),
            _ => self.left_out.add("unknown marks", list),
        }
    }

    fn read_property(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        let (name, text) = (list.text()?, list.text()?);
        match &*name {
            "Reference" => self.read_reference(list),
            "Value" => self.read_value(list),
            _ if self.is_known_already(&name, &text) => Ok(()),
            _ if self.is_about_shape(&name, &text) => self.read_other_field(&text, list).map(drop),
            _ => {
                self.left_out.add("additional fields", list);
                self.read_other_field(&text, list).map(drop)
            }
        }
    }

    /// Whether a field says where a 3D shape has come from.
    pub fn is_about_shape(&mut self, name: &str, text: &str) -> bool {
        self.origins.takes(name, text)
    }

    /// Whether a field repeats what the footprint says elsewhere, or where it comes from.
    pub fn is_known_already(&self, name: &str, text: &str) -> bool {
        match name {
            "Footprint" | "Sheetname" | "Sheetfile" | "KiLib_Generator" => true,
            "Description" => text.is_empty() || text == self.footprint.description,
            _ => text.is_empty(),
        }
    }

    pub fn read_reference(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        self.footprint.reference_text = self.read_field(PRINT, REFERENCE, list)?;
        Ok(())
    }

    pub fn read_value(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        self.footprint.value_text = self.read_field(BODY, VALUE, list)?;
        Ok(())
    }

    /// The text itself is that of a component. In a library, only an example stands there.
    fn read_field(&mut self, layer: Layer, text: &str, list: &mut List<'_, '_>) -> Result<LayerText, KicadError> {
        let standing = Standing::read(layer, self.turned_by, list, &mut self.left_out)?;
        if !standing.reads_right() && !standing.is_hidden() {
            self.left_out.add("mirrored texts", list);
        }
        Ok(standing.with(text.to_owned()))
    }

    /// Writes the text of a field if it is to be seen, and says whether it is.
    pub fn read_other_field(&mut self, text: &str, list: &mut List<'_, '_>) -> Result<bool, KicadError> {
        let standing = Standing::read(BODY, self.turned_by, list, &mut self.left_out)?;
        if !standing.is_hidden() {
            self.write(standing, (self.fill_in)(text), list)?;
        }
        Ok(!standing.is_hidden())
    }

    fn read_text(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        let kind = list.word()?;
        let text = read_words(list)?;
        match kind.raw() {
            "reference" => self.read_reference(list),
            "value" => self.read_value(list),
            _ => self.read_free_text(&text, list),
        }
    }

    /// What follows the words of a text that is no field.
    pub fn read_free_text(&mut self, text: &str, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        let standing = Standing::read(BODY, self.turned_by, list, &mut self.left_out)?;
        self.write(standing, (self.fill_in)(&text.replace("%R", REFERENCE).replace("%V", VALUE)), list)
    }

    fn read_text_box(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        let text = (self.fill_in)(&read_words(list)?);
        let mut places = Places::default();
        let text_box = TextBox::read(list, &mut self.left_out, &mut |item| places.takes(item, EDITOR))?;
        let corners = places.into_corners(list)?;
        let laid_out = text_box.lay_out(&text, &corners, list)?;
        self.add_drawings(text_box.border(corners).into_iter().collect(), list)?;
        let Some((standing, text)) = laid_out else { return Ok(()) };
        if (standing.angle + self.turned_by).is_on_its_head() {
            self.left_out.add(ON_ITS_HEAD, list);
        }
        self.write(standing, text, list)
    }

    /// Ours always read right from their side of the board. One that does not is drawn instead, if it is the same in
    /// every component, so that it looks as it should.
    fn write(&mut self, standing: Standing, text: String, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        if !standing.reads_right() && !standing.is_hidden() {
            // Lines on the edge would cut the board.
            if !has_variables(&text) && standing.layer != Layer::Edge {
                let drawings = standing.strokes(&unguarded(&text), list)?;
                return self.add_drawings(drawings, list);
            }
            self.left_out.add("mirrored texts", list);
        }
        if text.is_empty() {
            return Ok(());
        }
        if self.private_layers.contains(standing.layer) {
            self.left_out.add(PRIVATE, list);
            return Ok(());
        }
        self.left_out.add_variables(&text, &[REFERENCE, VALUE], list);
        self.footprint.texts.push(standing.with(unguarded(&text)));
        list.at_most(MAX_MARKS, self.footprint.texts.len(), "texts")
    }

    fn add_drawings(&mut self, drawings: Vec<LayerDrawing>, list: &List<'_, '_>) -> Result<(), KicadError> {
        let is_private = |drawing: &LayerDrawing| self.private_layers.contains(drawing.layer);
        if drawings.iter().any(is_private) {
            self.left_out.add(PRIVATE, list);
        }
        self.footprint.drawings.extend(drawings.into_iter().filter(|drawing| !is_private(drawing)));
        list.at_most(MAX_MARKS, self.footprint.drawings.len(), "drawings")
    }
}

/// `1, 2` names two pads. A backslash takes the meaning from the comma after it.
pub(crate) fn pads_of_group(group: &str) -> Vec<String> {
    let mut pads = vec![String::new()];
    let mut characters = group.chars();
    while let Some(character) = characters.next() {
        match (character, pads.last_mut()) {
            (',', _) => pads.push(String::new()),
            ('\\', Some(pad)) => pad.extend(characters.next()),
            (_, Some(pad)) => pad.push(character),
            (_, None) => {}
        }
    }
    pads.iter().map(|pad| pad.trim().to_owned()).filter(|pad| !pad.is_empty()).collect()
}
