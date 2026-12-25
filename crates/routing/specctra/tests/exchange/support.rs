use std::{collections::BTreeSet, fmt, str, sync::Arc};

use allsmith_copper_geometry::testing::{Scene, rectangle};
use allsmith_electronics_model::{Length, NetName, Point};
use allsmith_electronics_state::{BoardState, FilledArea};
use allsmith_specctra::{BadResult, Routed, RouterInput, count_open, read, write};

/// 40 x 30 mm around the origin, so that places on it are the same in the file.
pub fn board(copper_layers: u8) -> Scene {
    let mut scene = Scene::new(copper_layers);
    scene.edge(&rectangle([-20.0, -15.0], [20.0, 15.0]), &[]);
    scene
}

pub fn state(scene: &Scene, areas: Vec<Arc<FilledArea>>) -> BoardState {
    BoardState {
        board: Arc::new(scene.board.clone()),
        outline: scene.outline.clone(),
        footprints: scene.footprints.clone(),
        open_connections: Vec::new(),
        areas,
        bare_vias: scene.copper().bare_vias().clone(),
        problems: Vec::new(),
        is_settled: true,
    }
}

/// Nothing here fills areas, so tests that need their copper bring it along.
pub fn input_with(scene: &Scene, areas: Vec<Arc<FilledArea>>, nets: Option<&[&str]>) -> RouterInput {
    let state = state(scene, areas);
    let copper = scene.copper().with_areas(&state.areas);
    let nets: Option<BTreeSet<NetName>> = nets.map(|nets| nets.iter().map(|net| (*net).into()).collect());
    let input = write(&state, &copper, nets.as_ref()).unwrap();
    assert_eq!(count_open(&state, &copper, nets.as_ref()), Ok(input.open));
    input
}

pub fn input(scene: &Scene, nets: &[&str]) -> RouterInput {
    input_with(scene, Vec::new(), Some(nets))
}

pub fn file(scene: &Scene, nets: &[&str]) -> List {
    List::read(&input(scene, nets).file)
}

/// What the router writes when it laid this.
pub fn result(nets: &str) -> String {
    format!(
        "(session board.ses
  (base_design board.dsn)
  (placement
    (resolution um 10)
    (component I1
      (place C1 0 0 front 0 (lock_type position))
    )
  )
  (was_is
  )
  (routes
    (resolution um 10)
    (parser
      (host_cad allsmith)
      (host_version v1)
    )
    (library_out
      (padstack V1
        (shape
          (circle L1 6000 0 0)
        )
        (attach off)
      )
    )
    (network_out
      {nets}
    )
  )
)
"
    )
}

pub fn routed(input: &RouterInput, nets: &str) -> Result<Routed, BadResult> {
    read(result(nets).as_bytes(), &input.names)
}

/// The net that a name in the file stands for. None when it is not to be routed.
pub fn net_of(input: &RouterInput, name: &str) -> Option<NetName> {
    let routed = routed(input, &format!("(net {name} (wire (path L1 2000 0 0 10000 0) (type protect)))"));
    routed.ok()?.tracks.into_iter().next()?.net
}

/// A list in a file for the router. The crate only writes such files, so the tests have a reader of their own.
#[derive(Debug, Default)]
pub struct List {
    words: Vec<String>,
    lists: Vec<List>,
}

/// A pad as the router sees it.
#[derive(Debug, PartialEq)]
pub struct Pin<'a> {
    /// Where tracks end, in micrometres.
    pub at: String,
    pub copper: Padstack,
    /// The class of its distances.
    pub distance: &'a str,
}

#[derive(Debug, PartialEq)]
pub struct Padstack {
    pub shapes: Vec<String>,
    /// How wide its hole is.
    pub hole: Length,
}

impl List {
    pub fn read(file: &[u8]) -> Self {
        let text = str::from_utf8(file).unwrap().replace('(', " ( ").replace(')', " ) ");
        let mut tokens = text.split_ascii_whitespace();
        assert_eq!(tokens.next(), Some("("));
        let file = Self::rest(&mut tokens);
        assert_eq!(tokens.next(), None);
        file
    }

    fn rest<'a>(tokens: &mut impl Iterator<Item = &'a str>) -> Self {
        let mut list = Self::default();
        loop {
            match tokens.next().expect("every list ends") {
                "(" => list.lists.push(Self::rest(tokens)),
                ")" => return list,
                word => list.words.push(word.to_owned()),
            }
        }
    }

    pub fn word(&self, index: usize) -> &str {
        &self.words[index]
    }

    /// Those that a path such as "structure layer" leads to.
    pub fn all(&self, path: &str) -> Vec<&Self> {
        path.split(' ').fold(vec![self], |lists, name| {
            lists.into_iter().flat_map(|list| &list.lists).filter(|list| list.word(0) == name).collect()
        })
    }

    pub fn one(&self, path: &str) -> &Self {
        let found = self.all(path);
        let [only] = found[..] else { panic!("{} times {path}", found.len()) };
        only
    }

    /// The one with this name at that position.
    fn named(&self, path: &str, position: usize, name: &str) -> &Self {
        let found = self.all(path).into_iter().find(|list| list.word(position) == name);
        found.unwrap_or_else(|| panic!("there is no {path} {name}"))
    }

    pub fn texts(&self, path: &str) -> Vec<String> {
        self.all(path).iter().map(ToString::to_string).collect()
    }

    /// Of the polygon in this list, beginning with the leftmost one.
    pub fn corners(&self) -> Vec<Point> {
        let polygon = self.one("polygon");
        assert_eq!(polygon.word(2), "0", "the width of the pen");
        let (places, _) = polygon.words[3..].as_chunks::<2>();
        let mut corners: Vec<_> = places.iter().map(|[x, y]| Point::nm(nm(x), nm(y))).collect();
        let first = (0..corners.len()).min_by_key(|index| corners[*index]).unwrap();
        corners.rotate_left(first);
        corners
    }

    /// The class of its distances.
    pub fn distance(&self) -> &str {
        self.one("clearance_class").word(1)
    }

    /// How far things of these classes stay apart.
    pub fn apart(&self, a: &str, b: &str) -> Length {
        let pairs = [format!("{a}_{b}"), format!("{b}_{a}")];
        let rules = self.all("structure rule clearance").into_iter();
        let of_both: Vec<_> = rules
            .filter(|rule| rule.all("type").iter().any(|kind| pairs.iter().any(|pair| kind.word(1) == pair)))
            .collect();
        let [rule] = of_both[..] else { panic!("{} rules for {a} and {b}", of_both.len()) };
        Length::from_nm(nm(rule.word(1)))
    }

    /// The rules of a net to route.
    pub fn class_of(&self, net: &str) -> &Self {
        let mut classes = self.all("network class").into_iter();
        classes.find(|class| class.words[2..].iter().any(|name| name == net)).unwrap()
    }

    /// What the router lays for a net, and the class of its distances.
    pub fn via_of(&self, net: &str) -> (Padstack, &str) {
        let rule = self.named("network via_rule", 1, self.class_of(net).one("via_rule").word(1));
        let via = self.named("network via", 1, rule.word(2));
        (self.padstack(via.word(2)), via.word(3))
    }

    pub fn padstack(&self, name: &str) -> Padstack {
        let padstack = self.named("library padstack", 1, name);
        let shapes = padstack.all("shape").iter().map(|shape| shape.lists[0].to_string()).collect();
        Padstack { shapes, hole: Length::from_nm(nm(padstack.one("freerouting_drill_diameter").word(1))) }
    }

    /// The pins of a net, each as the component's name and its own.
    pub fn pins(&self, net: &str) -> Vec<&str> {
        let lists = self.named("network net", 1, net).all("pins");
        lists.iter().flat_map(|pins| &pins.words[1..]).map(String::as_str).collect()
    }

    pub fn pin(&self, name: &str) -> Pin<'_> {
        let (component, pin) = name.split_once('-').unwrap();
        let mut components = self.all("placement component").into_iter();
        let component = components.find(|list| list.one("place").word(1) == component).unwrap();
        let drawn = self.named("library image", 1, component.word(1)).named("pin", 2, pin);
        Pin {
            at: drawn.words[3..].join(" "),
            copper: self.padstack(drawn.word(1)),
            distance: component.named("place pin", 1, pin).distance(),
        }
    }
}

/// Without the brackets around it.
impl fmt::Display for List {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.words.join(" "))?;
        self.lists.iter().try_for_each(|list| write!(f, " ({list})"))
    }
}

/// Of a number in micrometres.
fn nm(um: &str) -> i64 {
    (um.parse::<f64>().unwrap() * 1000.0).round() as i64
}
