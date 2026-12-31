//! A footprint on the board: what every copy of it has, and what belongs to this one.

use std::collections::BTreeMap;

use allsmith_electronics_model::{
    Angle, AreaKind, Footprint, Frame, Keepout, LayerText, Length, LibraryRef, LooseFootprint, LooseId, NetName,
    PadKind, Point, Presence, Side,
    limits::{MAX_MARKS, MAX_TEXT_CHARS},
};

use super::{
    Link,
    area::{self, Zone},
    common::Common,
    drawing::open_mask,
    flip::flipped,
    items::{Found, Items, Placed},
    nets::leads_nowhere,
    variables::Variables,
};
use crate::{
    KicadError, escapes,
    footprint::{contents::Contents, text::read_words},
    left_out::LeftOuts,
    reader::{List, Word},
};

const FIELDS: &str = "additional fields";
/// For a footprint that someone left without a name. Ours need one.
const NAMELESS: &str = "unnamed";

/// What KiCad makes of the empty value of a component when it brings a board up to date.
pub(crate) const NO_VALUE: &str = "~";

struct Reading<'v> {
    contents: Contents<'v>,
    loose: LooseFootprint,
    link: Link,
    /// The net of every pad that can have one, in the order of the file.
    nets: Vec<(String, Option<NetName>)>,
    /// Those that nobody sees. A schematic has them, too, if the footprint stands for something in it.
    hidden_fields: LeftOuts,
}

pub fn read(
    list: &mut List<'_, '_>,
    format: u32,
    variables: &Variables<'_>,
    common: &mut Common,
    items: &mut Items,
) -> Result<(), KicadError> {
    let line = list.line();
    let (source, name) = read_name(list.word()?);
    let fill_in = |text: &str| variables.fill_in(text);
    let mut reading = Reading::new(Contents::new(name, &fill_in));
    reading.link.library.clone_from(&source);
    reading.contents.footprint.source = source.filter(|_| !common.is_ours);
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "zone" => {
                let zone = area::read(&mut item, common)?;
                reading.take_zone(zone, &item, common, items)?;
            }
            "pad" => reading.read_pad(&mut item, format, common)?,
            _ => reading.read(&mut item, format, common.setup.openings.mask_margin)?,
        }
    }
    let value = variables.fill_in(&reading.loose.value);
    common.left_out.add_variables(&value, &[], list);
    reading.loose.value = escapes::unguarded(&value);
    if !reading.link.path.is_empty() && reading.loose.value == NO_VALUE {
        reading.loose.value.clear();
    }
    let item = reading.complete(list, common);
    items.footprints.push(Found { item, line });
    Ok(())
}

/// `Library:Name`, or only the name.
fn read_name(word: Word<'_>) -> (Option<LibraryRef>, String) {
    let written = escapes::without_backslashes(word.raw());
    let library = written.split_once(':').map(|(library, _)| escapes::item_name(library));
    let name = Some(word.item_name()).filter(|name| !name.trim().is_empty());
    let source = library.filter(|library| !library.trim().is_empty()).zip(name.clone());
    (source.map(|(library, name)| LibraryRef { library, name }), name.unwrap_or_else(|| NAMELESS.to_owned()))
}

impl<'v> Reading<'v> {
    fn new(contents: Contents<'v>) -> Self {
        let loose = LooseFootprint {
            id: LooseId::new(),
            reference: String::new(),
            value: String::new(),
            footprint: contents.footprint.id,
            at: Point::ORIGIN,
            angle: Angle::ZERO,
            side: Side::Front,
            locked: false,
            fitted: true,
            presence: Presence::default(),
            pads: BTreeMap::new(),
            reference_text: None,
            value_text: None,
        };
        let link = Link { path: String::new(), only_on_board: false, library: None };
        Self { contents, loose, link, nets: Vec::new(), hidden_fields: LeftOuts::default() }
    }

    fn read(&mut self, list: &mut List<'_, '_>, format: u32, mask_margin: Length) -> Result<(), KicadError> {
        match list.name() {
            "at" => {
                (self.loose.at, self.loose.angle) = (list.sheet_point()?, list.angle()?);
                self.contents.turned_by = self.loose.angle;
            }
            "layer" => self.loose.side = if list.word()?.raw() == "B.Cu" { Side::Back } else { Side::Front },
            "locked" => self.loose.locked = list.yes()?,
            "path" => self.link.path = list.word()?.raw().to_owned(),
            "attr" => {
                while let Some(word) = list.next_word()? {
                    match word.raw() {
                        "board_only" => self.link.only_on_board = true,
                        "dnp" => self.loose.fitted = false,
                        _ => self.contents.mark(word, list),
                    }
                }
            }
            "property" => self.read_field(list)?,
            "fp_text" => {
                let (kind, text) = (list.word()?, read_words(list)?);
                match kind.raw() {
                    "reference" => self.read_reference(&text, list)?,
                    "value" => self.read_value(&text, list)?,
                    _ => self.contents.read_free_text(&text, list)?,
                }
            }
            _ => self.read_part(list, format, mask_margin)?,
        }
        Ok(())
    }

    /// What a footprint of a library can hold as well. `mask_margin` is that of the board, which drawn copper has unless
    /// it names one of its own.
    fn read_part(&mut self, list: &mut List<'_, '_>, format: u32, mask_margin: Length) -> Result<(), KicadError> {
        let contents = &mut self.contents;
        let known = contents.footprint.drawings.len();
        contents.read(list, format)?;
        if !list.text_so_far().contains("(solder_mask_margin ") {
            open_mask(&mut contents.footprint.drawings[known..], mask_margin, list, &mut contents.left_out);
        }
        Ok(())
    }

    fn read_reference(&mut self, text: &str, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        self.loose.reference = escapes::unguarded(text);
        self.contents.read_reference(list)
    }

    fn read_value(&mut self, text: &str, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        text.clone_into(&mut self.loose.value);
        self.contents.read_value(list)
    }

    fn read_field(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        let (name, text) = (list.text()?, list.text()?);
        match &*name {
            "Reference" => self.read_reference(&text, list)?,
            "Value" => self.read_value(&text, list)?,
            // Which footprints the symbol wants is told in the schematic.
            "ki_fp_filters" => {}
            _ if self.contents.is_known_already(&name, &text) => {}
            _ if self.contents.is_about_shape(&name, &text) => drop(self.contents.read_other_field(&text, list)?),
            _ => {
                let is_visible = self.contents.read_other_field(&text, list)?;
                let losses = if is_visible { &mut self.contents.left_out } else { &mut self.hidden_fields };
                losses.add(FIELDS, list);
            }
        }
        Ok(())
    }

    fn read_pad(&mut self, list: &mut List<'_, '_>, format: u32, common: &mut Common) -> Result<(), KicadError> {
        let mut net = None;
        self.contents.read_pad(list, format, &mut |list| {
            net = common.nets.read(list)?;
            Ok(())
        })?;
        let Some(pad) = self.contents.footprint.pads.last() else { return Ok(()) };
        if pad.kind != PadKind::Hole && pad.layers.iter().any(|layer| layer.copper().is_some()) {
            self.nets.push((pad.number.clone(), net));
        }
        Ok(())
    }

    /// Unlike everything else in a footprint, its zones are seen from the board.
    fn take_zone(
        &mut self,
        zone: Zone,
        list: &List<'_, '_>,
        common: &mut Common,
        items: &mut Items,
    ) -> Result<(), KicadError> {
        let line = list.line();
        zone.drawings.into_iter().for_each(|drawing| items.add_drawing(drawing, None, line));
        let Some(area) = zone.area else { return Ok(()) };
        let AreaKind::Keepout { forbids } = area.kind else {
            common.left_out.add("copper areas that belong to a footprint", list);
            items.areas.push(Found { item: area, line });
            return Ok(());
        };
        if !area.name.is_empty() {
            common.left_out.add("names of areas", list);
        }
        if !area.cutouts.is_empty() {
            common.left_out.add("holes in areas", list);
        }
        let turned_back = Frame::new(Point::ORIGIN, -self.loose.angle);
        let outline = area.outline.into_iter().map(|corner| turned_back.point(corner - self.loose.at)).collect();
        let keepouts = &mut self.contents.footprint.keepouts;
        keepouts.push(Keepout { layers: area.layers, outline, forbids });
        list.at_most(MAX_MARKS, keepouts.len(), "keep-out areas")
    }

    fn complete(mut self, list: &List<'_, '_>, common: &mut Common) -> Placed {
        self.assign_nets(list);
        let Self { contents, mut loose, link, hidden_fields, .. } = self;
        let Contents { mut footprint, left_out, .. } = contents.finish();
        common.left_out.append(&left_out);
        if let Some((end, _)) = footprint.description.char_indices().nth(MAX_TEXT_CHARS) {
            // The model would refuse the whole footprint for it.
            footprint.description.truncate(end);
            common.left_out.add("ends of long descriptions", list);
        }
        if link.path.is_empty() {
            common.left_out.append(&hidden_fields);
        }
        let footprint = match loose.side {
            Side::Front => footprint,
            Side::Back => flipped(footprint, common.copper_layers),
        };
        loose.presence = footprint.presence;
        Placed { loose, footprint: upright(footprint), link }
    }

    /// Ours know the net of a pad by its number.
    fn assign_nets(&mut self, list: &List<'_, '_>) {
        let mut nets: BTreeMap<&str, Vec<&Option<NetName>>> = BTreeMap::new();
        for (number, net) in &self.nets {
            nets.entry(number).or_default().push(net);
        }
        for (number, nets) in nets {
            let leading: Vec<_> = nets.iter().map(|net| net.as_ref().filter(|net| !leads_nowhere(net))).collect();
            let are_same = leading.windows(2).all(|pair| pair[0] == pair[1]);
            let has_number = !number.is_empty();
            if !are_same {
                let what =
                    if has_number { "pads with one number on different nets" } else { "nets of pads without a number" };
                self.contents.left_out.add(what, list);
            }
            let net = leading.into_iter().flatten().next().or_else(|| nets.into_iter().flatten().next());
            if let Some(net) = net.filter(|_| are_same || has_number) {
                self.loose.pads.insert(number.to_owned(), net.clone());
            }
        }
    }
}

/// Texts never stand on their head on our boards, so one that does within the footprint is the same as its opposite.
fn upright(footprint: Footprint) -> Footprint {
    let upright = |text: LayerText| LayerText { place: text.place.upright(), ..text };
    Footprint {
        reference_text: upright(footprint.reference_text),
        value_text: upright(footprint.value_text),
        texts: footprint.texts.into_iter().map(upright).collect(),
        ..footprint
    }
}
