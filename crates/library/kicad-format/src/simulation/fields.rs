//! The fields in which KiCad keeps how a part behaves.

pub const PINS: &str = "Sim.Pins";

/// Their texts. An empty one says nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fields {
    /// In capital letters, such as `NPN`.
    pub device: String,
    /// Of the device, in capital letters, such as `VDMOS`.
    pub kind: String,
    /// The file with the model.
    pub library: String,
    /// Of the model in it.
    pub name: String,
    /// Which pin of the symbol is which of the model, such as `1=K 2=A`.
    pub pins: String,
    /// The numbers of the model, such as `is=1n rs=0.1`.
    pub params: String,
}

impl Fields {
    pub fn is_one(name: &str) -> bool {
        Self::default().place(name).is_some()
    }

    /// Takes over what a field says, unless one before it has said it already.
    pub fn take(&mut self, name: &str, text: &str) {
        let text = text.trim();
        let Some(place) = self.place(name).filter(|place| place.is_empty()) else { return };
        *place = if matches!(name, "Sim.Device" | "Sim.Type") { text.to_uppercase() } else { text.to_owned() };
    }

    fn place(&mut self, name: &str) -> Option<&mut String> {
        Some(match name {
            "Sim.Device" => &mut self.device,
            "Sim.Type" => &mut self.kind,
            "Sim.Library" => &mut self.library,
            "Sim.Name" => &mut self.name,
            PINS => &mut self.pins,
            "Sim.Params" => &mut self.params,
            _ => return None,
        })
    }
}
