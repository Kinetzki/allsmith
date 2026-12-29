//! What holds for the whole board.

use allsmith_electronics_model::{CopperThickness, Length, Openings, Point};

use super::{closing::Closing, stackup};
use crate::{KicadError, left_out::LeftOuts, measures::Editor, reader::List};

const EDITOR: Editor = Editor::Footprints;

pub struct Setup {
    pub thickness: Length,
    pub copper_thickness: CopperThickness,
    pub openings: Openings,
    pub closing: Closing,
    /// Where files for factories have their origin, on the sheet. None unless someone has chosen a place.
    pub origin: Option<Point>,
}

impl Setup {
    /// As KiCad has it when a file says nothing.
    pub fn new(thickness: Length) -> Self {
        let openings = Openings::default();
        let closing = Closing { is_tented: openings.covers_vias, ..Closing::NONE };
        Self { thickness, copper_thickness: CopperThickness::USUAL, openings, closing, origin: None }
    }

    /// `(general (thickness 1.6) ...)`
    pub fn read_general(&mut self, list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<(), KicadError> {
        while let Some(mut item) = list.next_list()? {
            match item.name() {
                "thickness" => match item.length(EDITOR)? {
                    thickness if thickness > Length::ZERO => self.thickness = thickness,
                    _ => left_out.add("thicknesses that are not above 0", &item),
                },
                "legacy_teardrops" => {}
                _ => left_out.add_unknown(&item),
            }
        }
        Ok(())
    }

    pub fn read(
        &mut self,
        list: &mut List<'_, '_>,
        copper_layers: u8,
        left_out: &mut LeftOuts,
    ) -> Result<(), KicadError> {
        while let Some(mut item) = list.next_list()? {
            if self.closing.takes(&mut item, &Closing::NONE)? {
                continue;
            }
            match item.name() {
                "pad_to_mask_clearance" => self.openings.mask_margin = item.length(EDITOR)?,
                "pad_to_paste_clearance" => self.openings.paste_margin = item.length(EDITOR)?,
                "pad_to_paste_clearance_ratio" => self.openings.paste_ratio = item.ratio()?,
                "solder_mask_min_width" => {
                    if item.length(EDITOR)? > Length::ZERO {
                        left_out.add("smallest widths of solder mask", &item);
                    }
                }
                "allow_soldermask_bridges_in_footprints" => {
                    left_out.add_if_set("marks for bridges in the solder mask", &mut item)?;
                }
                "aux_axis_origin" => self.origin = Some(item.sheet_point()?).filter(|at| *at != Point::ORIGIN),
                "pcbplotparams" => self.read_plot_settings(&mut item)?,
                "stackup" => self.copper_thickness = stackup::read(&mut item, copper_layers, left_out)?,
                "grid_origin" | "zone_defaults" => {}
                _ => left_out.add_unknown(&item),
            }
        }
        let tenting = self.closing.is_tented;
        self.openings.covers_vias = tenting;
        self.closing.note(&Closing { is_tented: tenting, ..Closing::NONE }, "vias", list, left_out);
        Ok(())
    }

    /// KiCad 8 has the tenting of vias here.
    fn read_plot_settings(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        while let Some(mut item) = list.next_list()? {
            if item.name() == "viasonmask" {
                self.closing.is_tented = [!item.yes()?; 2];
            }
        }
        Ok(())
    }
}
