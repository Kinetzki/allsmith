use allsmith_electronics_model::NetName;

/// What objects in a Gerber file are for. Manufacturers treat a pad other than a track of the same width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Function {
    SurfacePad,
    ComponentPad,
    ConnectorPad,
    WasherPad,
    ViaPad,
    Conductor,
    EtchedComponent,
    NonConductor,
    Profile,
    /// Everything on layers other than copper.
    Material,
}

impl Function {
    /// Of copper that is neither a pad, a via nor a track.
    pub fn of_surface(net: Option<&NetName>) -> Self {
        if net.is_some() { Self::Conductor } else { Self::NonConductor }
    }

    /// As the Gerber specification names it.
    pub fn name(self) -> &'static str {
        match self {
            Self::SurfacePad => "SMDPad,CuDef",
            Self::ComponentPad => "ComponentPad",
            Self::ConnectorPad => "ConnectorPad",
            Self::WasherPad => "WasherPad",
            Self::ViaPad => "ViaPad",
            Self::Conductor => "Conductor",
            Self::EtchedComponent => "EtchedComponent",
            Self::NonConductor => "NonConductor",
            Self::Profile => "Profile",
            Self::Material => "Material",
        }
    }
}

/// What an object in a Gerber file belongs to.
#[derive(Debug, Clone, Copy, Default)]
pub struct Owner<'a> {
    /// The reference of a component and the number of its pad.
    pub pin: Option<(&'a str, &'a str)>,
    /// An empty name says that there is no net, which is more than saying nothing.
    pub net: Option<&'a str>,
    /// The reference.
    pub component: Option<&'a str>,
}

impl<'a> Owner<'a> {
    /// The net of copper, or that it has none.
    pub fn net(name: Option<&'a NetName>) -> Self {
        Self { net: Some(name.map_or("", NetName::as_str)), ..Self::default() }
    }

    /// Nothing when the reference is empty.
    pub fn component(reference: &'a str) -> Self {
        Self { component: Some(reference).filter(|reference| !reference.is_empty()), ..Self::default() }
    }

    /// Names and values of the attributes that say this.
    pub fn attributes(&self) -> [(&'static str, Option<String>); 3] {
        let pin = self.pin.map(|(reference, number)| format!("{},{}", field(reference), field(number)));
        [(".P", pin), (".N", self.net.map(field)), (".C", self.component.map(field))]
    }
}

/// Text as a field of an attribute. Characters with a meaning in Gerber files and all beyond ASCII become numbers.
fn field(text: &str) -> String {
    let mut written = String::with_capacity(text.len());
    for letter in text.chars() {
        let is_plain = matches!(letter, ' '..='~') && !matches!(letter, '\\' | '%' | '*' | ',');
        match u32::from(letter) {
            _ if is_plain => written.push(letter),
            code @ ..=0xFFFF => written.push_str(&format!("\\u{code:04X}")),
            code => written.push_str(&format!("\\U{code:08X}")),
        }
    }
    written
}
