//! Where everything of a case goes.

use allsmith_sketch_outline::Loop;
use serde::Serialize;
use ts_rs::TS;

use super::{
    BoardComponent, BoardShape, CaseChoices, CaseSizes, FREE, NeededPart,
    edge::{Edge, places_around},
    numbers::Numbers,
    openings::{Cut, Opening, Room, rooms},
    screws::{Post, needed, posts},
    walls::Walls,
};
use crate::{TemplateError, refused};

/// On fewer posts a board can tip, so it gets a ledge as well (A903).
const ENOUGH_POSTS: usize = 3;
/// What the references of plugs, sockets and switches begin with.
const FOR_PEOPLE: [&str; 9] = ["J", "P", "X", "CN", "CON", "USB", "S", "SW", "BTN"];

/// A case as it will be, with a value for everything that can be chosen.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct CasePlan {
    pub sizes: CaseSizes,
    pub follows_outline: bool,
    pub screws: bool,
    /// For everything that reaches the edge of the board.
    pub openings: Vec<CaseOpening>,
    /// What it takes to screw it together.
    pub parts: Vec<NeededPart>,
    /// What is left out, or only a guess, in whole sentences.
    pub not_done: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct CaseOpening {
    /// The reference of the component.
    pub component: String,
    pub is_open: bool,
}

/// What the steps are made of.
pub struct Layout<'a> {
    pub numbers: Numbers<'a>,
    /// Of what the walls go around.
    pub outline: Loop,
    pub posts: Vec<Post>,
    pub cuts: Vec<Cut>,
    pub rooms: Vec<Room>,
    pub has_ledge: bool,
}

/// What does not depend on the heights.
struct Ground {
    outline: Loop,
    edge: Edge,
    posts: Vec<Post>,
    without_screw: Vec<String>,
}

impl Ground {
    fn new(board: &BoardShape, sizes: &CaseSizes, follows: bool, has_screws: bool) -> Result<Self, TemplateError> {
        let outline = if follows { board.outline.clone() } else { board.around() };
        let numbers = Numbers::new("case", board.thickness, sizes);
        let walls = Walls { outline: &outline, numbers: &numbers };
        walls.check()?;
        let edge = Edge::of(&outline);
        let (posts, without_screw) = if has_screws { posts(board, &edge, sizes.gap) } else { Default::default() };
        if posts.len() < ENOUGH_POSTS {
            walls.check_ledge()?;
        }
        Ok(Self { outline, edge, posts, without_screw })
    }
}

/// Fills in what nobody has chosen, and finds a place for everything.
pub fn laid_out<'a>(
    board: &BoardShape,
    choices: &CaseChoices,
    prefix: &'a str,
) -> Result<(Layout<'a>, CasePlan), TemplateError> {
    let mut sizes = CaseSizes::of(board, choices);
    sizes.check(board.thickness)?;
    let has_screws = choices.screws.unwrap_or(!board.holes.is_empty());
    let ground = |follows_outline| Ground::new(board, &sizes, follows_outline, has_screws);
    let follows_outline = choices.follows_outline.unwrap_or_else(|| ground(true).is_ok());
    let Ground { outline, edge, posts, without_screw } = ground(follows_outline)?;
    if choices.screws == Some(true) && posts.is_empty() {
        let no_holes = || "The board has no holes for them.".to_owned();
        let reasons = if without_screw.is_empty() { no_holes() } else { without_screw.join(" ") };
        return Err(refused("screws", format!("cannot be used. {reasons}")));
    }
    sizes.suit(&posts, board.thickness, choices);
    sizes.check_room(board, &posts)?;

    let mut not_done = Vec::new();
    if !follows_outline && !board.is_rectangle() {
        not_done.push("The case is a box around the board and does not follow its outline.".to_owned());
    }
    not_done.extend(without_screw);
    if posts.is_empty() && choices.screws != Some(false) {
        not_done.push("Without screws nothing but its lip holds the lid.".to_owned());
    }
    let (offered, open) = chosen(board, &edge, choices, &sizes)?;
    check_walls(board, &edge, &open, &sizes)?;
    let numbers = Numbers::new(prefix, board.thickness, &sizes);
    let mut cuts: Vec<(&str, Cut)> = Vec::new();
    for opening in open {
        let (name, cut) = (opening.component.name.as_str(), opening.cut(&numbers, &sizes));
        if opening.is_in_wall(sizes.gap) {
            not_done.push(format!(
                "The opening for {name} goes up to the lid, because {name} stands out from the board. It could not be \
                 put into the case otherwise."
            ));
        }
        match cuts.iter().find(|(_, other)| cut.is_within(other)) {
            Some((other, _)) => {
                not_done.push(format!("{name} has no opening of its own, but shares that for {other}."))
            }
            None => cuts.push((name, cut)),
        }
    }
    let (parts, without_length) = needed(&posts, board.thickness, &sizes);
    not_done.extend(without_length);
    not_done.extend(guesses(board));

    let has_ledge = posts.len() < ENOUGH_POSTS;
    let rooms = if has_ledge { rooms(board, &edge, &sizes) } else { Vec::new() };
    let cuts = cuts.into_iter().map(|(_, cut)| cut).collect();
    let plan = CasePlan { sizes, follows_outline, screws: !posts.is_empty(), openings: offered, parts, not_done };
    Ok((Layout { numbers, outline, posts, cuts, rooms, has_ledge }, plan))
}

/// The openings that can be chosen, and those that are.
fn chosen<'b>(
    board: &'b BoardShape,
    edge: &Edge,
    choices: &CaseChoices,
    sizes: &CaseSizes,
) -> Result<(Vec<CaseOpening>, Vec<Opening<'b>>), TemplateError> {
    let all: Vec<Opening> = board.components.iter().filter_map(|component| Opening::new(component, edge)).collect();
    let is_known = |name: &&String| all.iter().any(|opening| opening.component.name == **name);
    if let Some(name) = choices.openings.iter().flatten().find(|name| !is_known(name)) {
        return Err(refused("openings", format!("cannot be made for {name}, which does not stand on the board")));
    }
    let is_open = |opening: &Opening| {
        let name = &opening.component.name;
        let suits = || opening.is_at_edge() && (opening.is_in_wall(sizes.gap) || is_for_people(name));
        choices.openings.as_ref().map_or_else(suits, |names| names.contains(name))
    };
    let mut offered: Vec<CaseOpening> = Vec::new();
    for opening in &all {
        let (component, is_open) = (opening.component.name.clone(), is_open(opening));
        let is_new = offered.iter().all(|other| other.component != component);
        if is_new && (is_open || opening.is_at_edge()) {
            offered.push(CaseOpening { component, is_open });
        }
    }
    Ok((offered, all.into_iter().filter(is_open).collect()))
}

/// Whether the name is one of something that is plugged in, pressed or turned from outside.
fn is_for_people(name: &str) -> bool {
    let letters = name.split(|letter: char| !letter.is_ascii_alphabetic()).next();
    letters.is_some_and(|letters| FOR_PEOPLE.iter().any(|known| known.eq_ignore_ascii_case(letters)))
}

/// Refuses something that would stand in a wall and has no opening there.
fn check_walls(board: &BoardShape, edge: &Edge, openings: &[Opening], sizes: &CaseSizes) -> Result<(), TemplateError> {
    for component in &board.components {
        let own = openings.iter().find(|opening| std::ptr::eq(opening.component, component));
        let is_in_wall = |place| {
            let has_room = own.is_some_and(|opening| opening.has_room_at(place, sizes.opening));
            !has_room && edge.outside(place) > sizes.gap - FREE
        };
        let mut boxes = component.above.iter().chain(&component.below);
        if boxes.any(|bulk| places_around(component.corners(bulk, 0.0)).any(is_in_wall)) {
            let name = &component.name;
            let reason = match own {
                None => format!("have to have one for {name}, or the wall would run through it"),
                Some(_) => format!("cannot make way for {name}, which stands out from the board on more than one side"),
            };
            return Err(refused("openings", reason));
        }
    }
    Ok(())
}

/// Names those of which nobody knows how high they are, the highest ones first.
fn guesses(board: &BoardShape) -> Option<String> {
    let mut guesses: Vec<&BoardComponent> = board.components.iter().filter(|component| component.is_guess).collect();
    let height = |component: &BoardComponent| {
        [component.above, component.below].into_iter().flatten().map(|bulk| bulk.height).fold(0.0, f64::max)
    };
    guesses.sort_by(|one, other| height(other).total_cmp(&height(one)));
    let names: Vec<&str> = guesses.iter().map(|component| component.name.as_str()).collect();
    Some(match &names[..] {
        [] => return None,
        [name] => format!("The height of {name} is a guess."),
        [names @ .., last] if names.len() < 6 => format!("The heights of {} and {last} are guesses.", names.join(", ")),
        names => format!("The heights of {} and {} others are guesses.", names[..5].join(", "), names.len() - 5),
    })
}
