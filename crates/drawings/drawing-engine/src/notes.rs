//! Texts and surface marks, with the leaders to what they point to.

use allsmith_doc_model::{DisplayUnits, Note, NoteKind, Removal};
use allsmith_lettering::Font;
use allsmith_sheet_model::{DIMENSION_TEXT_HEIGHT, Leader, LeaderEnd, NoteRow, PaperCircle, ROW_PITCH, RenderedNote};
use glam::{DVec2, dvec2};

use crate::{annotate::PaperView, area::Area, number::format_number, pointing::Aim, render::PlacedPart};

const HEIGHT: f64 = DIMENSION_TEXT_HEIGHT;
/// Between a text and the leader that begins beside it.
const GAP: f64 = 1.0;
/// A leader first runs level, this far.
const LANDING: f64 = 3.0;
/// The leader of a note whose edge or face is gone.
const LOST_LEADER: f64 = 10.0;
/// A leader is this much longer before it runs through its own note.
const DETOUR: f64 = 1000.0;

/// ISO 1302 for letters of 3.5 mm. Both legs rise at 60°, to these heights.
const SHORT_LEG: f64 = 5.0;
const LONG_LEG: f64 = 10.5;
/// How far a leg rises for each millimetre to the side.
const RISE: f64 = 1.732_050_807_568_877_2;
/// The left end of the baseline of what the mark says, seen from its tip.
const WORDS_AT: DVec2 = dvec2(6.3, 6.0);
/// A mark stands on this level line when it has a leader: from behind its tip to where the leader goes on.
const STAND: [f64; 2] = [3.0, 5.0];
/// This close to its line, a mark stands right on it.
const TOUCHING: f64 = 2.0;

/// What the view of a note shows.
pub struct Scene<'a> {
    pub parts: &'a [PlacedPart<'a>],
    pub paper: &'a PaperView,
    pub centre: DVec2,
}

/// A note without its leader.
struct Body {
    rows: Vec<Row>,
    strokes: Vec<[DVec2; 2]>,
    circle: Option<PaperCircle>,
    /// Where its leader may begin: from the first point level to the second.
    starts: Vec<[DVec2; 2]>,
    /// What the leader should not run through.
    areas: Vec<Area>,
}

struct Row {
    /// The left end of the baseline.
    at: DVec2,
    width: f64,
    text: String,
}

/// `scene` is `None` for a note on the sheet, which belongs to no view.
pub fn render_note(note: &Note, scene: Option<&Scene<'_>>, units: DisplayUnits, font: &Font) -> RenderedNote {
    let mut at = scene.map_or(DVec2::ZERO, |scene| scene.centre) + DVec2::from_array(note.at);
    let target = scene.and_then(|scene| Some((scene, Aim::at(note.on.as_ref()?, scene.parts, scene.paper))));
    let mut stands_on_it = false;
    if let (NoteKind::Surface { .. }, Some((_, Ok(aim)))) = (&note.kind, &target)
        && let Some(place) = aim.line_near(at, TOUCHING)
    {
        (at, stands_on_it) = (place, true);
    }
    let body = match &note.kind {
        NoteKind::Text { text } => Body::text(at, text, font),
        NoteKind::Surface { removal, ra } => Body::mark(at, *removal, &roughness(*ra, units), font),
    };
    let (leader, problem) = match target {
        Some((_, Ok(aim))) => (body.leader(&aim).filter(|_| !stands_on_it), None),
        Some((scene, Err(reason))) => (body.lost_leader(scene.centre), Some(reason)),
        None => (None, None),
    };
    let texts: Vec<&str> = body.rows.iter().map(|row| row.text.trim()).filter(|text| !text.is_empty()).collect();
    RenderedNote {
        id: note.id,
        at: at.to_array(),
        text: texts.join(" "),
        strokes: body.strokes.iter().map(|ends| ends.map(|end| end.to_array())).collect(),
        circle: body.circle,
        leader,
        problem,
        rows: body.rows.into_iter().map(|row| NoteRow { at: row.at.to_array(), text: row.text }).collect(),
    }
}

/// Always in micrometres, which a project in inches says.
fn roughness(ra: f64, units: DisplayUnits) -> String {
    let unit = if units == DisplayUnits::Inches { " µm" } else { "" };
    format!("Ra {}{unit}", format_number(ra, 3))
}

impl Body {
    /// `at` is its upper left corner.
    fn text(at: DVec2, text: &str, font: &Font) -> Self {
        let mut rows = Vec::new();
        for (index, line) in text.lines().enumerate() {
            let line = line.replace(char::is_control, " ");
            let text = line.trim();
            if !text.is_empty() {
                let indent = font.width(&line[..line.len() - line.trim_start().len()], HEIGHT);
                let at = at + dvec2(indent, -HEIGHT - ROW_PITCH * index as f64);
                rows.push(Row { at, width: font.width(text, HEIGHT), text: text.to_owned() });
            }
        }
        let beside = |row: &Row| {
            let left = row.at + dvec2(-GAP, HEIGHT / 2.0);
            let right = left + dvec2(row.width + 2.0 * GAP, 0.0);
            [[left, left - dvec2(LANDING, 0.0)], [right, right + dvec2(LANDING, 0.0)]]
        };
        let starts = rows.first().into_iter().chain(rows.last()).flat_map(beside).collect();
        let areas = rows.iter().map(|row| Area::new(row.at, dvec2(row.width, HEIGHT)).widened(GAP / 2.0)).collect();
        Self { rows, strokes: Vec::new(), circle: None, starts, areas }
    }

    /// `at` is its tip.
    fn mark(at: DVec2, removal: Removal, words: &str, font: &Font) -> Self {
        let leg = |side: f64, height: f64| at + dvec2(side * height / RISE, height);
        let (short, long) = (leg(-1.0, SHORT_LEG), leg(1.0, LONG_LEG));
        let row = Row { at: at + WORDS_AT, width: font.width(words, HEIGHT), text: words.to_owned() };
        let end = dvec2(row.at.x + row.width + GAP, long.y);
        let mut strokes = vec![[at, short], [at, long], [long, end]];
        if removal == Removal::Required {
            strokes.push([short, leg(1.0, SHORT_LEG)]);
        }
        // Touches both legs and is as high as the short one.
        let radius = SHORT_LEG / 3.0;
        let center = (at + dvec2(0.0, 2.0 * radius)).to_array();
        let circle = (removal == Removal::NotAllowed).then_some(PaperCircle { center, radius });
        let starts = [1.0, -1.0].map(|side| [-STAND[0], STAND[1]].map(|along| at + dvec2(side * along, 0.0)));
        let area = Area { low: dvec2(short.x, at.y + GAP / 2.0), high: end };
        Self { rows: vec![row], strokes, circle, starts: starts.to_vec(), areas: vec![area] }
    }

    /// The shortest one that does not run through the note. There is none where the note covers its target.
    fn leader(&self, aim: &Aim) -> Option<Leader> {
        let found = self.starts.iter().map(|start| {
            let (target, end) = aim.seen_from(start[1]);
            let is_covering = self.areas.iter().any(|area| area.is_crossed([start[1], target]));
            let length = start[0].distance(start[1]) + start[1].distance(target);
            (if is_covering { length + DETOUR } else { length }, [start[0], start[1], target], end)
        });
        let (_, line, end) = found.min_by(|a, b| a.0.total_cmp(&b.0))?;
        let is_covered = self.areas.iter().any(|area| area.distance(line[2]) <= GAP);
        (!is_covered).then(|| Leader { line: line.map(|point| point.to_array()).to_vec(), end })
    }

    /// Nothing is left to point at, so a short line leads towards the view and ends at a question mark.
    fn lost_leader(&self, toward: DVec2) -> Option<Leader> {
        let from = self.starts.iter().min_by(|a, b| a[1].distance(toward).total_cmp(&b[1].distance(toward)))?;
        let way = (toward - from[1]).normalize_or(DVec2::NEG_Y);
        let end = from[1] + way * LOST_LEADER;
        let mark_at = (end + way * HEIGHT).to_array();
        let line = [from[0], from[1], end].map(|point| point.to_array()).to_vec();
        Some(Leader { line, end: LeaderEnd::Lost { mark_at } })
    }
}
