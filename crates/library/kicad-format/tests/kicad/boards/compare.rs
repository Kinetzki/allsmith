//! Names everything in which a board that we have read differs from what KiCad finds on it.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Debug,
};

use super::measured::{
    At, Count, Edges, MeasuredArea, MeasuredBoard, MeasuredFootprint, MeasuredPad, TrackLength, surface,
};

/// Of places in footprints that are turned, which KiCad and we both round.
const ROUNDING: i64 = 2;
/// Between a curve and the straight pieces that stand for it (A126).
const CURVE_ERROR: i64 = 5_000;
/// Of the length of all tracks of a net on a layer.
const LENGTH_ERROR: f64 = 0.0001;
/// Of the surface of a board, in square nanometres: 1 mm² (T-KICAD-13).
const SURFACE_ERROR: f64 = 1e12;

pub fn differences(kicad: &MeasuredBoard, ours: &MeasuredBoard) -> Vec<String> {
    let mut found = Differences { found: Vec::new(), shared_nets: shared_nets(kicad) };
    found.compare("the number of copper layers", &kicad.copper_layers, &ours.copper_layers);
    found.compare("the thickness", &kicad.thickness, &ours.thickness);
    if let (Some(kicad), Some(ours)) = (&kicad.stackup, &ours.stackup) {
        found.compare("the thickness of the copper", &thinnest(&kicad.copper), &thinnest(&ours.copper));
    }
    found.compare_places(
        "the origin",
        &kicad.origin.unwrap_or_default(),
        &ours.origin.unwrap_or_default(),
        CURVE_ERROR,
    );
    found.compare_outlines(&kicad.outline, &ours.outline);
    if found.compare("the number of footprints", &kicad.footprints.len(), &ours.footprints.len()) {
        for (kicad, ours) in kicad.footprints.iter().zip(&ours.footprints) {
            found.compare_footprints(kicad, ours);
        }
    }
    if found.compare("the number of vias", &kicad.vias.len(), &ours.vias.len()) {
        for (kicad, ours) in kicad.vias.iter().zip(&ours.vias) {
            let net = found.net_of_ours(&kicad.net);
            let is_same = (&kicad.at, kicad.diameter, kicad.hole, &kicad.layers, &kicad.rings, net.as_str())
                == (&ours.at, ours.diameter, ours.hole, &ours.layers, &ours.rings, ours.net.as_str());
            found.expect(is_same, "a via", kicad, ours);
        }
    }
    found.compare_tracks(kicad, ours);
    found.compare_areas(&kicad.areas, &ours.areas);
    found.compare_counts("texts on the board", &kicad.texts, &ours.texts);
    found.compare_counts("drawings on the board", &kicad.drawings, &ours.drawings);
    found.found
}

/// Of the copper outside and of that inside, because only the thinnest counts (D122).
fn thinnest(copper: &[i64]) -> [Option<&i64>; 2] {
    let is_outer = |index: usize| index == 0 || index == copper.len() - 1;
    let layers = |outer: bool| copper.iter().enumerate().filter(move |(index, _)| is_outer(*index) == outer);
    [true, false].map(|outer| layers(outer).map(|(_, thickness)| thickness).min())
}

/// Those at pads with different numbers.
fn shared_nets(kicad: &MeasuredBoard) -> BTreeSet<String> {
    let mut pads: BTreeMap<&str, BTreeSet<(usize, &str)>> = BTreeMap::new();
    for (index, footprint) in kicad.footprints.iter().enumerate() {
        for pad in &footprint.pads {
            pads.entry(&pad.net).or_default().insert((index, &pad.number));
        }
    }
    pads.into_iter().filter(|(_, pads)| pads.len() > 1).map(|(net, _)| net.to_owned()).collect()
}

/// What allsmith calls a net of KiCad's: nothing for one that leads nowhere, and without the `/` of the top sheet.
pub fn net_of_ours(name: &str) -> String {
    if name.starts_with("unconnected-(") { String::new() } else { name_of_ours(name) }
}

fn name_of_ours(name: &str) -> String {
    let is_on_top_sheet = name.matches('/').count() == 1;
    let name = name.strip_prefix('/').filter(|_| is_on_top_sheet).unwrap_or(name);
    let escapes = [("{slash}", "/"), ("{backslash}", "\\"), ("{space}", " "), ("{lt}", "<"), ("{gt}", ">")];
    escapes.iter().fold(name.to_owned(), |name, (escape, letter)| name.replace(escape, letter))
}

struct Differences {
    found: Vec<String>,
    /// Of KiCad's. One of them leads somewhere even if KiCad calls it unconnected.
    shared_nets: BTreeSet<String>,
}

impl Differences {
    fn net_of_ours(&self, name: &str) -> String {
        if self.shared_nets.contains(name) { name_of_ours(name) } else { net_of_ours(name) }
    }

    /// Says whether both are the same.
    fn compare<T: Debug + PartialEq + ?Sized>(&mut self, what: &str, kicad: &T, ours: &T) -> bool {
        self.expect(kicad == ours, what, kicad, ours)
    }

    fn compare_places(&mut self, what: &str, kicad: &[i64], ours: &[i64], error: i64) {
        self.expect(are_near(kicad, ours, error), what, kicad, ours);
    }

    /// Ours are kept in millionths of a degree.
    fn compare_angles(&mut self, what: &str, kicad: f64, ours: f64) {
        let between = (kicad - ours).rem_euclid(360.0);
        self.expect(between.min(360.0 - between) < 2e-6, what, kicad, ours);
    }

    fn expect(&mut self, is_right: bool, what: &str, kicad: impl Debug, ours: impl Debug) -> bool {
        if !is_right {
            self.found.push(format!("{what}: KiCad has {kicad:?}, we have {ours:?}"));
        }
        is_right
    }

    fn compare_outlines(&mut self, kicad: &[Vec<f64>], ours: &[Vec<f64>]) {
        let sorted = |outlines: &[Vec<f64>]| {
            let mut outlines = outlines.to_vec();
            outlines.iter_mut().for_each(|outline| outline[1..].sort_by(f64::total_cmp));
            outlines
        };
        let (kicad, ours) = (sorted(kicad), sorted(ours));
        let is_near = |(a, b): (&f64, &f64)| (a - b).abs() < SURFACE_ERROR;
        let is_same = kicad.len() == 1
            && ours.len() == 1
            && kicad[0].len() == ours[0].len()
            && kicad[0].iter().zip(&ours[0]).all(is_near)
            && is_near((&without_cutouts(&kicad[0]), &without_cutouts(&ours[0])));
        self.expect(is_same, "the surfaces of outline and cut-outs", kicad, ours);
    }

    fn compare_footprints(&mut self, kicad: &MeasuredFootprint, ours: &MeasuredFootprint) {
        let name = format!("{} at {:?}", kicad.reference, kicad.at);
        self.compare(&format!("{name}: reference"), &kicad.reference, &ours.reference);
        self.compare(&format!("{name}: place"), &kicad.at, &ours.at);
        self.compare(&format!("{name}: whether it is on the back"), &kicad.is_on_back, &ours.is_on_back);
        self.compare_angles(&format!("{name}: angle"), kicad.angle, ours.angle);
        let what = format!("{name}: place of the reference");
        self.compare_places(&what, &kicad.reference_at, &ours.reference_at, ROUNDING);
        self.compare_angles(
            &format!("{name}: angle of the reference"),
            upright(kicad.reference_angle),
            ours.reference_angle,
        );
        self.compare_counts(&format!("{name}: texts"), &kicad.texts, &ours.texts);
        self.compare_counts(&format!("{name}: drawings"), &kicad.drawings, &ours.drawings);
        self.compare_all_pads(&name, &kicad.pads, &ours.pads);
    }

    /// KiCad sorts pads by where they lie on the board, so that copies of a footprint have them in different orders.
    fn compare_all_pads(&mut self, name: &str, kicad: &[MeasuredPad], ours: &[MeasuredPad]) {
        let mut left: Vec<&MeasuredPad> = ours.iter().collect();
        for pad in kicad {
            // KiCad writes some letters as words, and shows them again.
            let number = pad.number.replace("{brace}", "{");
            let is_there = |ours: &&&MeasuredPad| ours.number == number && are_near(&ours.at, &pad.at, ROUNDING);
            let nearest = |ours: &&&MeasuredPad| ours.copper.keys().ne(pad.copper.keys());
            let counterpart = left.iter().filter(is_there).min_by_key(nearest).copied();
            match counterpart {
                Some(ours) => {
                    left.retain(|other| !std::ptr::eq(*other, ours));
                    self.compare_pads(&format!("{name}: pad {}", pad.number), pad, ours);
                }
                None => self.found.push(format!("{name}: a pad that only KiCad has: {pad:?}")),
            }
        }
        self.found.extend(left.into_iter().map(|pad| format!("{name}: a pad that only we have: {pad:?}")));
    }

    fn compare_pads(&mut self, name: &str, kicad: &MeasuredPad, ours: &MeasuredPad) {
        self.compare(&format!("{name}: net"), &self.net_of_ours(&kicad.net), &ours.net);
        self.compare_angles(&format!("{name}: angle"), kicad.angle, ours.angle);
        let is_same_hole = match (kicad.hole, ours.hole) {
            // A slot can be named from either end.
            (Some(kicad), Some([ax, ay, bx, by, width])) => {
                [[ax, ay, bx, by, width], [bx, by, ax, ay, width]].iter().any(|ours| are_near(&kicad, ours, ROUNDING))
            }
            (kicad, ours) => kicad == ours,
        };
        self.expect(is_same_hole, &format!("{name}: hole"), kicad.hole, ours.hole);
        let (kicad, ours) = (&kicad.copper, &ours.copper);
        let is_same_copper = kicad.keys().eq(ours.keys())
            && kicad.values().zip(ours.values()).all(|(kicad, ours)| are_near(kicad, ours, CURVE_ERROR));
        self.expect(is_same_copper, &format!("{name}: copper"), kicad, ours);
    }

    fn compare_tracks(&mut self, kicad: &MeasuredBoard, ours: &MeasuredBoard) {
        let by_place = |board: &MeasuredBoard, net_name: &dyn Fn(&str) -> String| {
            let mut lengths = BTreeMap::new();
            for (net, layers) in &board.tracks {
                for (layer, length) in layers {
                    let TrackLength(whole, missing) = lengths.entry((net_name(net), layer.clone())).or_default();
                    *whole += length.0;
                    *missing += length.1;
                }
            }
            lengths
        };
        let (kicad, ours) = (by_place(kicad, &|net| self.net_of_ours(net)), by_place(ours, &str::to_owned));
        let places: BTreeSet<_> = kicad.keys().chain(ours.keys()).collect();
        for place in places {
            let (kicad, ours) = (kicad.get(place), ours.get(place));
            let is_same = kicad.zip(ours).is_some_and(|(TrackLength(kicad, missing), TrackLength(ours, _))| {
                (kicad - ours).abs() <= kicad * LENGTH_ERROR + missing
            });
            self.expect(is_same, &format!("length of the tracks of {place:?}"), kicad, ours);
        }
    }

    /// They come in different orders, because KiCad keeps some of them with their footprints.
    fn compare_areas(&mut self, kicad: &[MeasuredArea], ours: &[MeasuredArea]) {
        let mut left: Vec<&MeasuredArea> = ours.iter().collect();
        for area in kicad {
            match left.iter().position(|ours| is_same_area(area, ours)) {
                Some(index) => drop(left.swap_remove(index)),
                None => self.found.push(format!("an area that only KiCad has: {area:?}")),
            }
        }
        self.found.extend(left.into_iter().map(|area| format!("an area that only we have: {area:?}")));
    }

    fn compare_counts(&mut self, what: &str, kicad: &Count, ours: &Count) {
        let some = |count: &Count| -> Count {
            count.iter().filter(|(_, number)| **number > 0).map(|(layer, number)| (layer.clone(), *number)).collect()
        };
        self.compare(&format!("the number of {what} by layer"), &some(kicad), &some(ours));
    }
}

/// A text of a footprint can stand on its head in KiCad if someone wants it to. Ours never does, which is listed.
fn upright(angle: f64) -> f64 {
    let angle = angle.rem_euclid(360.0);
    if angle > 90.0 && angle <= 270.0 { angle - 180.0 } else { angle }
}

fn is_same_area(kicad: &MeasuredArea, ours: &MeasuredArea) -> bool {
    let is_same = if kicad.has_curves { is_same_curve } else { is_same_outline };
    net_of_ours(&kicad.net) == ours.net
        && kicad.layers == ours.layers
        && kicad.priority == ours.priority
        && kicad.bans == ours.bans
        && kicad.corners.len() == ours.corners.len()
        && kicad.corners.iter().zip(&ours.corners).all(|(kicad, ours)| is_same(kicad, ours))
}

fn is_same_outline(kicad: &[At], ours: &[At]) -> bool {
    let (kicad, ours) = (without_repeated(kicad), without_repeated(ours));
    kicad.len() == ours.len() && kicad.iter().zip(&ours).all(|(kicad, ours)| are_near(kicad, ours, ROUNDING))
}

/// Each has straight pieces of its own for the same curves.
fn is_same_curve(kicad: &[At], ours: &[At]) -> bool {
    let along = |side: &[At]| ((side[0][0] - side[1][0]) as f64).hypot((side[0][1] - side[1][1]) as f64);
    let length: f64 = kicad.windows(2).map(along).sum();
    are_near(&edges(kicad), &edges(ours), CURVE_ERROR)
        && (surface(kicad) - surface(ours)).abs() <= length * CURVE_ERROR as f64
}

fn edges(corners: &[At]) -> Edges {
    let least = |axis: usize| corners.iter().map(|corner| corner[axis]).min().unwrap_or_default();
    let most = |axis: usize| corners.iter().map(|corner| corner[axis]).max().unwrap_or_default();
    [least(0), least(1), most(0), most(1)]
}

fn without_repeated(corners: &[At]) -> Vec<At> {
    let mut corners = corners.to_vec();
    corners.dedup();
    if corners.len() > 1 && corners.first() == corners.last() {
        corners.pop();
    }
    corners
}

fn without_cutouts(outline: &[f64]) -> f64 {
    outline[0] - outline[1..].iter().sum::<f64>()
}

fn are_near(a: &[i64], b: &[i64], error: i64) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() <= error)
}
