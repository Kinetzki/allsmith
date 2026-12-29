use std::collections::HashMap;

use allsmith_electronics_model::{Angle, Frame, Patch, Point};

use crate::{
    aperture::Aperture,
    attributes::{Function, Owner},
    contours::{contours, edges},
    package::{File, Shows},
};

/// Lower numbers have other meanings.
const FIRST_APERTURE: usize = 10;

/// One layer as a Gerber X2 file, in whole nanometres.
pub struct Gerber {
    shows: Shows,
    head: String,
    apertures: String,
    numbers: HashMap<(Aperture, Function), usize>,
    objects: String,
    current_aperture: usize,
    current_owner: [Option<String>; 3],
    /// Where the last stroke ended, if another one can go on from there.
    pen: Option<Point>,
}

impl Gerber {
    /// `content` and `polarity` as the attributes for them name what the file shows.
    pub fn new(content: String, polarity: &'static str) -> Self {
        let head = format!(
            "%TF.GenerationSoftware,allsmith,allsmith,{}*%\n\
             %TF.SameCoordinates*%\n\
             %TF.FileFunction,{content}*%\n\
             %TF.FilePolarity,{polarity}*%\n\
             %TF.Part,Single*%\n\
             %FSLAX46Y46*%\n\
             %MOMM*%\n\
             %LPD*%\n\
             G01*\n",
            env!("CARGO_PKG_VERSION")
        );
        Self {
            shows: Shows { function: content, polarity: Some(polarity), format: "Gerber" },
            head,
            apertures: String::new(),
            numbers: HashMap::new(),
            objects: String::new(),
            current_aperture: 0,
            current_owner: [None, None, None],
            pen: None,
        }
    }

    /// A pad, whose surface lies around its middle. Manufacturers find pads by this way of drawing them.
    pub fn pad(&mut self, middle: Point, surface: &[Patch], function: Function, owner: Owner) {
        if let Some(aperture) = Aperture::of(surface) {
            self.choose(aperture, function);
            self.belongs_to(owner);
            self.objects.push_str(&format!("{}D03*\n", place(middle)));
            self.pen = None;
        } else {
            let frame = Frame::new(middle, Angle::ZERO);
            let on_board: Vec<_> = surface.iter().map(|patch| patch.placed(&frame)).collect();
            self.drawing(&on_board, function, owner);
        }
    }

    /// Anything but a pad.
    pub fn drawing(&mut self, surface: &[Patch], function: Function, owner: Owner) {
        for Patch { core, radius } in surface {
            for border in contours(core) {
                self.region(&border, function, owner);
            }
            if *radius > 0 {
                self.choose(Aperture::Circle(2 * radius), function);
                self.belongs_to(owner);
                let dot = core.first().filter(|_| core.len() == 1).map(|dot| (*dot, *dot));
                for (from, to) in edges(core).chain(dot) {
                    self.stroke(from, to);
                }
            }
        }
    }

    /// Everything inside of a border that does not cross itself.
    pub fn region(&mut self, border: &[Point], function: Function, owner: Owner) {
        if border.len() < 3 {
            return;
        }
        self.belongs_to(owner);
        let mut corners = border.iter().chain(border.first()).map(|corner| place(*corner));
        let start = corners.next().unwrap_or_default();
        let lines: String = corners.map(|corner| format!("{corner}D01*\n")).collect();
        self.objects.push_str(&with_function(function, &format!("G36*\n{start}D02*\n{lines}G37*\n")));
        self.pen = None;
    }

    pub fn finish(self, name: String) -> File {
        let content = [self.head, self.apertures, self.objects, "M02*\n".to_owned()].concat();
        File { name, content, shows: Some(self.shows) }
    }

    fn choose(&mut self, aperture: Aperture, function: Function) {
        let next = FIRST_APERTURE + self.numbers.len();
        let number = *self.numbers.entry((aperture, function)).or_insert_with_key(|(aperture, _)| {
            let definition = aperture.definition(next);
            self.apertures.push_str(&with_function(function, &definition));
            next
        });
        if number != self.current_aperture {
            self.objects.push_str(&format!("D{number}*\n"));
            self.current_aperture = number;
            self.pen = None;
        }
    }

    /// Says what the following objects belong to, as far as it differs from what the file said last.
    fn belongs_to(&mut self, owner: Owner) {
        for (current, (name, value)) in self.current_owner.iter_mut().zip(owner.attributes()) {
            if *current != value {
                self.objects.push_str(&match &value {
                    Some(value) => format!("%TO{name},{value}*%\n"),
                    None => format!("%TD{name}*%\n"),
                });
                *current = value;
                self.pen = None;
            }
        }
    }

    fn stroke(&mut self, from: Point, to: Point) {
        if self.pen != Some(from) {
            self.objects.push_str(&format!("{}D02*\n", place(from)));
        }
        self.objects.push_str(&format!("{}D01*\n", place(to)));
        self.pen = Some(to);
    }
}

fn with_function(function: Function, commands: &str) -> String {
    format!("%TA.AperFunction,{}*%\n{commands}%TD.AperFunction*%\n", function.name())
}

fn place(point: Point) -> String {
    format!("X{}Y{}", point.x, point.y)
}
