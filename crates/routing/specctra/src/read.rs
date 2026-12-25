use std::collections::BTreeMap;

use allsmith_electronics_model::{
    CopperLayer, Length, Point, Track, TrackId, Via, ViaId, ViaRings,
    limits::{MAX_DISTANCE, MAX_TRACKS, MAX_VIAS},
};
use thiserror::Error;

use crate::{
    Names,
    grid::STEP,
    labels::Label,
    names::{Line, Routed as RoutedNet, line},
    tokens::Tokens,
};

/// A board with as many tracks and vias as there can be stays below.
const MAX_BYTES: usize = 50_000_000;

/// What the router laid in addition to what was there.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Routed {
    pub tracks: Vec<Track>,
    pub vias: Vec<Via>,
}

/// Why nothing of a result can be used.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BadResult {
    #[error("the result has more than {} MB", MAX_BYTES / 1_000_000)]
    TooLarge,
    #[error("the result ends too early")]
    CutOff,
    #[error("this is not a result of the router")]
    Unreadable,
    #[error("the result has another unit than the board")]
    UnknownUnit,
    #[error("the result has copper of a net that was not to be routed")]
    UnknownNet,
    #[error("the result has copper on a layer that the board does not have")]
    UnknownLayer,
    #[error("the result has a via of a kind that the board does not have")]
    UnknownVia,
    #[error("the result has copper outside the board")]
    OutsideBoard,
    #[error("the result has a track without a sensible width")]
    BadWidth,
    #[error("the result has more than {MAX_TRACKS} tracks")]
    TooManyTracks,
    #[error("the result has more than {MAX_VIAS} vias")]
    TooManyVias,
}

/// Reads a file in Specctra's SES format. The router may have written it, but it is not trusted.
pub fn read(result: &[u8], names: &Names) -> Result<Routed, BadResult> {
    if result.len() > MAX_BYTES {
        return Err(BadResult::TooLarge);
    }
    // The names of files in it can have any encoding. They are not looked at.
    let text = String::from_utf8_lossy(result);
    let mut tokens = Tokens::new(&text);
    let mut laid = Laid { names, tracks: BTreeMap::new(), vias: BTreeMap::new() };
    if tokens.next_list()? != Some("session") {
        return Err(BadResult::Unreadable);
    }
    let mut has_routes = false;
    while let Some(list) = tokens.next_list()? {
        match list {
            "routes" => {
                laid.add_routes(&mut tokens)?;
                has_routes = true;
            }
            _ => tokens.leave()?,
        }
    }
    if has_routes && tokens.is_at_end() { Ok(laid.routed()) } else { Err(BadResult::Unreadable) }
}

/// What was read so far. Each piece is there once, whatever the result says.
struct Laid<'a> {
    names: &'a Names,
    /// The width of each track by the position of its net and its place.
    tracks: BTreeMap<(usize, Line), i64>,
    /// The kind of each via.
    vias: BTreeMap<(usize, Point), usize>,
}

impl<'a> Laid<'a> {
    fn add_routes(&mut self, tokens: &mut Tokens) -> Result<(), BadResult> {
        let mut has_unit = false;
        while let Some(list) = tokens.next_list()? {
            match list {
                "resolution" => {
                    let is_known = tokens.word()? == "um" && tokens.word()? == "10" && tokens.next_word()?.is_none();
                    if !is_known {
                        return Err(BadResult::UnknownUnit);
                    }
                    has_unit = true;
                }
                "network_out" => {
                    while let Some(list) = tokens.next_list()? {
                        match list {
                            "net" => self.add_net(tokens)?,
                            _ => tokens.leave()?,
                        }
                    }
                }
                _ => tokens.leave()?,
            }
        }
        if has_unit { Ok(()) } else { Err(BadResult::UnknownUnit) }
    }

    fn add_net(&mut self, tokens: &mut Tokens) -> Result<(), BadResult> {
        let position = Names::position(tokens.word()?, Label::Net);
        let net = position.and_then(|position| Some((position, self.names.nets.get(position)?)));
        while let Some(list) = tokens.next_list()? {
            match list {
                "wire" => self.add_wire(tokens, net)?,
                "via" => self.add_via(tokens, net)?,
                _ => tokens.leave()?,
            }
        }
        Ok(())
    }

    fn add_wire(&mut self, tokens: &mut Tokens, net: Option<(usize, &'a RoutedNet)>) -> Result<(), BadResult> {
        let mut path = None;
        let mut is_new = true;
        while let Some(list) = tokens.next_list()? {
            match list {
                "path" => path = Some(self.path(tokens)?),
                "type" => is_new &= is_laid_by_router(tokens)?,
                // Such as the outline of an area, which is not the router's.
                _ => tokens.leave()?,
            }
        }
        let Some((layer, width, corners)) = path.filter(|_| is_new) else { return Ok(()) };
        let (position, net) = net.ok_or(BadResult::UnknownNet)?;
        let width = self.settled_width(width, net);
        let corners: Vec<Point> = corners.into_iter().map(|corner| self.settled(corner, net)).collect();
        for ends in corners.windows(2) {
            let line = line(layer, ends[0], ends[1]);
            if ends[0] != ends[1] && !net.tracks.contains(&line) {
                let known = self.tracks.entry((position, line)).or_insert(width);
                *known = width.max(*known);
            }
        }
        if self.tracks.len() > MAX_TRACKS { Err(BadResult::TooManyTracks) } else { Ok(()) }
    }

    fn add_via(&mut self, tokens: &mut Tokens, net: Option<(usize, &'a RoutedNet)>) -> Result<(), BadResult> {
        let kind = Names::position(tokens.word()?, Label::Via).filter(|kind| *kind < self.names.vias.len());
        let at = self.place(tokens.word()?, tokens.word()?)?;
        let mut is_new = true;
        while let Some(list) = tokens.next_list()? {
            match list {
                "type" => is_new &= is_laid_by_router(tokens)?,
                _ => tokens.leave()?,
            }
        }
        if !is_new {
            return Ok(());
        }
        let (position, net) = net.ok_or(BadResult::UnknownNet)?;
        let kind = kind.ok_or(BadResult::UnknownVia)?;
        let at = self.settled(at, net);
        if !net.vias.contains(&at) {
            self.vias.entry((position, at)).or_insert(kind);
        }
        if self.vias.len() > MAX_VIAS { Err(BadResult::TooManyVias) } else { Ok(()) }
    }

    /// The layer, the width and the corners.
    fn path(&self, tokens: &mut Tokens) -> Result<(CopperLayer, i64, Vec<Point>), BadResult> {
        let layer = Names::position(tokens.word()?, Label::Layer);
        let layer = layer.and_then(|layer| self.names.layers.get(layer)).ok_or(BadResult::UnknownLayer)?;
        let is_sensible = |width: &i64| (1..=MAX_DISTANCE.nm()).contains(width);
        let width = nanometres(tokens.word()?)?.filter(is_sensible).ok_or(BadResult::BadWidth)?;
        let mut corners = Vec::new();
        while let Some(x) = tokens.next_word()? {
            corners.push(self.place(x, tokens.word()?)?);
        }
        Ok((*layer, width, corners))
    }

    fn place(&self, x: &str, y: &str) -> Result<Point, BadResult> {
        let (Some(x), Some(y)) = (nanometres(x)?, nanometres(y)?) else { return Err(BadResult::OutsideBoard) };
        let place = self.names.origin + Point::nm(x, y);
        let is_on_board = self.names.bounds.grown(self.names.slack).contains(place);
        if is_on_board { Ok(place) } else { Err(BadResult::OutsideBoard) }
    }

    /// The router rounds the places it is given. Near the one place that it can mean, a piece ends exactly there.
    fn settled(&self, at: Point, net: &RoutedNet) -> Point {
        let slack = self.names.slack;
        let aside = Point::nm(slack, slack);
        let around = net.places.range(at - aside..=at + aside);
        let mut near = around.filter(|place| (place.y - at.y).abs() <= slack);
        match (near.next(), near.next()) {
            (Some(only), None) => *only,
            _ => at,
        }
    }

    /// The same for widths. Near pads, the router can make a track as narrow as the board allows.
    fn settled_width(&self, width: i64, net: &RoutedNet) -> i64 {
        let known = [net.width, self.names.least_width];
        known.into_iter().find(|known| (known - width).abs() <= self.names.slack).unwrap_or(width)
    }

    fn routed(self) -> Routed {
        let net = |position: usize| self.names.nets.get(position).map(|net| net.name.clone());
        let tracks = self.tracks.iter().map(|((position, (layer, from, to)), width)| Track {
            id: TrackId::new(),
            net: net(*position),
            layer: *layer,
            width: Length::from_nm(*width),
            from: *from,
            to: *to,
        });
        let vias = self.vias.iter().filter_map(|((position, at), kind)| {
            let kind = self.names.vias.get(*kind)?;
            Some(Via {
                id: ViaId::new(),
                net: net(*position),
                at: *at,
                diameter: Length::from_nm(kind.diameter),
                hole: Length::from_nm(kind.hole),
                from: CopperLayer::FRONT,
                to: CopperLayer::BACK,
                rings: ViaRings::All,
            })
        });
        Routed { tracks: tracks.collect(), vias: vias.collect() }
    }
}

/// What was fixed in the board's file is no news.
fn is_laid_by_router(tokens: &mut Tokens) -> Result<bool, BadResult> {
    let kind = tokens.word()?;
    tokens.leave()?;
    Ok(kind != "fix")
}

/// None when it is larger than any board.
fn nanometres(steps: &str) -> Result<Option<i64>, BadResult> {
    let steps: f64 = steps.parse().map_err(|_| BadResult::Unreadable)?;
    let nm = (steps * STEP as f64).round();
    Ok((nm.abs() <= 2.0 * MAX_DISTANCE.nm() as f64).then_some(nm as i64))
}
