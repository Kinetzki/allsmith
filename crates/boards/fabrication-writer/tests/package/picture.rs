use std::{collections::HashMap, fmt, io::BufReader};

use gerber_parser::gerber_types::{
    Aperture, ApertureAttribute, ApertureFunction, AttributeDeletionCriterion, Command, Coordinates, DCode,
    ExtendedCode, FileAttribute, FileFunction, FilePolarity, FunctionCode, GCode, MacroContent, Net, ObjectAttribute,
    Operation, Pin,
};

/// In millimetres.
pub type Place = [f64; 2];

/// What a Gerber file shows, read with the crate `gerber_parser`.
pub struct Picture {
    pub file_attributes: Vec<FileAttribute>,
    pub objects: Vec<Object>,
}

pub struct Object {
    pub form: Form,
    pub function: Option<ApertureFunction>,
    pub net: Option<Net>,
    pub pin: Option<Pin>,
    pub component: Option<String>,
}

pub enum Form {
    Flash { at: Place, stamp: Stamp },
    Stroke { from: Place, to: Place, width: f64 },
    Region(Vec<Place>),
}

#[derive(Clone)]
pub enum Stamp {
    Circle(f64),
    Rectangle(Place),
    Obround(Place),
    Parts(Vec<MacroContent>),
}

/// What the commands so far have set.
#[derive(Default)]
struct Reading {
    objects: Vec<Object>,
    file_attributes: Vec<FileAttribute>,
    macros: HashMap<String, Vec<MacroContent>>,
    apertures: HashMap<i32, (Stamp, Option<ApertureFunction>)>,
    current: Option<i32>,
    at: Option<Place>,
    region: Option<Vec<Place>>,
    function: Option<ApertureFunction>,
    net: Option<Net>,
    pin: Option<Pin>,
    component: Option<String>,
}

impl Picture {
    /// Fails when the file has a mistake.
    pub fn read(text: &str) -> Self {
        let document = gerber_parser::parse(BufReader::new(text.as_bytes())).map_err(|(_, error)| error).unwrap();
        assert!(document.errors().is_empty(), "{:?}", document.errors());
        let mut reading = Reading::default();
        for command in document.into_commands() {
            reading.follow(command);
        }
        Self { file_attributes: reading.file_attributes, objects: reading.objects }
    }

    pub fn shows(&self) -> &FileFunction {
        let function = self.file_attributes.iter().find_map(|attribute| match attribute {
            FileAttribute::FileFunction(function) => Some(function),
            _ => None,
        });
        function.unwrap()
    }

    pub fn polarity(&self) -> FilePolarity {
        let polarity = self.file_attributes.iter().find_map(|attribute| match attribute {
            FileAttribute::FilePolarity(polarity) => Some(*polarity),
            _ => None,
        });
        polarity.unwrap()
    }

    pub fn described(&self) -> Vec<String> {
        self.objects.iter().map(Object::to_string).collect()
    }
}

impl Object {
    /// The corners of a region.
    pub fn border(&self) -> &[Place] {
        match &self.form {
            Form::Region(border) => border,
            _ => panic!("{self} is not a region"),
        }
    }
}

impl Reading {
    fn follow(&mut self, command: Command) {
        match command {
            Command::FunctionCode(FunctionCode::DCode(DCode::SelectAperture(code))) => self.current = Some(code),
            Command::FunctionCode(FunctionCode::DCode(DCode::Operation(operation))) => self.operate(operation),
            Command::FunctionCode(FunctionCode::GCode(GCode::RegionMode(is_on))) => {
                if is_on {
                    self.region = Some(Vec::new());
                } else {
                    let mut border = self.region.take().unwrap();
                    assert_eq!(border.first(), border.last(), "a region must be closed");
                    border.pop();
                    let function = self.function.clone();
                    self.add(Form::Region(border), function);
                }
            }
            Command::ExtendedCode(ExtendedCode::ApertureMacro(shape)) => {
                self.macros.insert(shape.name, shape.content);
            }
            Command::ExtendedCode(ExtendedCode::ApertureDefinition(definition)) => {
                let stamp = match definition.aperture {
                    Aperture::Circle(circle) => Stamp::Circle(circle.diameter),
                    Aperture::Rectangle(size) => Stamp::Rectangle([size.x, size.y]),
                    Aperture::Obround(size) => Stamp::Obround([size.x, size.y]),
                    Aperture::Macro(name, _) => Stamp::Parts(self.macros[&name].clone()),
                    Aperture::Polygon(_) => panic!("nothing asks for regular polygons"),
                };
                self.apertures.insert(definition.code, (stamp, self.function.clone()));
            }
            Command::ExtendedCode(ExtendedCode::FileAttribute(attribute)) => self.file_attributes.push(attribute),
            Command::ExtendedCode(ExtendedCode::ApertureAttribute(ApertureAttribute::ApertureFunction(function))) => {
                self.function = Some(function);
            }
            Command::ExtendedCode(ExtendedCode::ObjectAttribute(attribute)) => match attribute {
                ObjectAttribute::Net(net) => self.net = Some(net),
                ObjectAttribute::Pin(pin) => self.pin = Some(pin),
                ObjectAttribute::Component(reference) => self.component = Some(reference),
                other => panic!("{other:?} is not expected"),
            },
            Command::ExtendedCode(ExtendedCode::DeleteAttribute(which)) => {
                let (AttributeDeletionCriterion::SingleApertureAttribute(name)
                | AttributeDeletionCriterion::SingleObjectAttribute(name)) = which
                else {
                    panic!("nothing deletes all attributes at once")
                };
                match name.as_str() {
                    ".AperFunction" => self.function = None,
                    ".N" => self.net = None,
                    ".P" => self.pin = None,
                    ".C" => self.component = None,
                    other => panic!("{other} is not expected"),
                }
            }
            _ => {}
        }
    }

    fn operate(&mut self, operation: Operation) {
        match operation {
            Operation::Move(to) => {
                let to = place(to);
                self.at = Some(to);
                self.region.iter_mut().for_each(|border| border.push(to));
            }
            Operation::Interpolate(to, _) => {
                let (from, to) = (self.at.expect("a line starts somewhere"), place(to));
                self.at = Some(to);
                if let Some(border) = &mut self.region {
                    border.push(to);
                    return;
                }
                let (stamp, function) = self.apertures[&self.current.unwrap()].clone();
                let Stamp::Circle(width) = stamp else { panic!("lines are drawn with round apertures") };
                self.add(Form::Stroke { from, to, width }, function);
            }
            Operation::Flash(at) => {
                let (stamp, function) = self.apertures[&self.current.unwrap()].clone();
                let at = place(at);
                self.at = Some(at);
                self.add(Form::Flash { at, stamp }, function);
            }
        }
    }

    fn add(&mut self, form: Form, function: Option<ApertureFunction>) {
        let (net, pin, component) = (self.net.clone(), self.pin.clone(), self.component.clone());
        self.objects.push(Object { form, function, net, pin, component });
    }
}

fn place(coordinates: Option<Coordinates>) -> Place {
    let coordinates = coordinates.expect("every command names its place");
    [coordinates.x, coordinates.y].map(|number| number.expect("both numbers are given").into())
}

/// Such as `ViaPad: circle 0.6 at 14,20; net SDA`.
impl fmt::Display for Object {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.function {
            Some(function) => write!(f, "{function:?}: ")?,
            None => write!(f, "without function: ")?,
        }
        match &self.form {
            Form::Flash { at: [x, y], stamp } => {
                match stamp {
                    Stamp::Circle(diameter) => write!(f, "circle {diameter}")?,
                    Stamp::Rectangle([width, height]) => write!(f, "rectangle {width}x{height}")?,
                    Stamp::Obround([width, height]) => write!(f, "obround {width}x{height}")?,
                    Stamp::Parts(_) => write!(f, "shape")?,
                }
                write!(f, " at {x},{y}")?;
            }
            Form::Stroke { from, to, width } => {
                write!(f, "line {width} from {},{} to {},{}", from[0], from[1], to[0], to[1])?;
            }
            Form::Region(border) => write!(f, "region with {} corners", border.len())?,
        }
        match &self.net {
            Some(Net::None) => write!(f, "; no net")?,
            Some(Net::NotConnected) => write!(f, "; not connected")?,
            Some(Net::Connected(names)) => write!(f, "; net {}", names.join("+"))?,
            None => {}
        }
        if let Some(pin) = &self.pin {
            write!(f, "; pin {}.{}", pin.refdes, pin.name)?;
        }
        match &self.component {
            Some(reference) => write!(f, "; of {reference}"),
            None => Ok(()),
        }
    }
}
