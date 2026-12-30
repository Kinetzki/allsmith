//! What is already on a sheet, so that numbers do not cover it.

use allsmith_doc_model::Point2;
use allsmith_lettering::Font;
use allsmith_sheet_model::{
    CUTTING_LABEL_HEIGHT, CuttingLine, DIMENSION_TEXT_HEIGHT, DimensionOutcome, PART_NUMBER_RADIUS, PartNumbers,
    Rectangle, RenderedDimension, RenderedNote, RenderedSheet, RenderedView, SheetFrame, ViewOutcome,
};
use glam::{DVec2, dvec2};

use crate::{
    annotate::TextBox,
    area::{Area, distance_to_line},
    text::Row,
};

/// Between a circle and anything else.
const CLEARANCE: f64 = 1.0;
/// Two circles have a little more between them than a circle and a line.
const APART: f64 = 2.0 * PART_NUMBER_RADIUS + 2.0;
/// From the lowest thing in a view down to the baseline of its name.
const NAME_BELOW: f64 = 8.5;
/// Differences below this many millimetres come from rounding.
const ROUNDING: f64 = 1e-6;
/// The corners of the area around a view are often empty.
const COVERING_A_VIEW: f64 = 50.0;
const COVERING_A_TEXT: f64 = 500.0;
/// Of the box that stands where a view cannot be drawn.
const FAILED_VIEW: DVec2 = dvec2(80.0, 40.0);

/// All of it on the paper, in millimetres.
#[derive(Debug, Clone, Default)]
pub struct Room {
    /// Nothing may lie outside of it.
    pub border: Area,
    pub views: Vec<Area>,
    /// With the title block and the parts list. Leaders keep clear of them, too.
    pub texts: Vec<Area>,
    pub lines: Vec<[DVec2; 2]>,
    /// The middles of numbers.
    pub circles: Vec<DVec2>,
    /// Of the view that gets numbers, where it stands without them. A circle further down pushes it down.
    pub name: Option<Area>,
}

/// Around all lines that a view draws of its model.
pub fn outline(view: &RenderedView) -> Option<Area> {
    let ViewOutcome::Drawn { visible, hidden, smooth, cut_faces, .. } = &view.outcome else { return None };
    let lines = visible.iter().chain(hidden).chain(smooth).chain(cut_faces.iter().flatten());
    Area::around(lines.flatten().map(|point| DVec2::from_array(*point)))
}

impl Room {
    /// What is on a sheet before the view at `own` has its numbers.
    pub fn of(sheet: &RenderedSheet, own: usize, font: &Font) -> Self {
        let SheetFrame { border, title_block, .. } = SheetFrame::of(&sheet.sheet);
        let area = |Rectangle { at, size }| Area::new(DVec2::from_array(at), DVec2::from_array(size));
        let mut room = Self { border: area(border), texts: vec![area(title_block)], ..Self::default() };
        let cells = sheet.parts_list.iter().flat_map(|list| &list.cells);
        let cells = cells.map(|cell| area(Rectangle { at: cell.at, size: cell.size }));
        room.texts.extend(Area::around(cells.flat_map(|cell| [cell.low, cell.high])));
        for note in &sheet.notes {
            room.add_note(note, font);
        }
        for (index, view) in sheet.views.iter().enumerate() {
            let name = room.add_view(view, font);
            if index == own {
                room.name = name;
            } else {
                room.texts.extend(name);
            }
        }
        room
    }

    /// Everything but the name of the view, which it gives back.
    fn add_view(&mut self, view: &RenderedView, font: &Font) -> Option<Area> {
        let centre = DVec2::from_array(view.position);
        let ViewOutcome::Drawn { dimensions, cutting_lines, notes, part_numbers, .. } = &view.outcome else {
            self.views.push(Area::new(centre - FAILED_VIEW / 2.0, FAILED_VIEW));
            return None;
        };
        let mut own = Self { views: outline(view).into_iter().collect(), ..Self::default() };
        dimensions.iter().for_each(|dimension| own.add_dimension(dimension));
        cutting_lines.iter().for_each(|line| own.add_cutting_line(line));
        part_numbers.iter().for_each(|numbers| own.add_numbers(numbers));
        let name = own.lowest().filter(|_| !view.name.trim().is_empty()).map(|lowest| {
            let size = dvec2(font.width(view.name.trim(), DIMENSION_TEXT_HEIGHT), DIMENSION_TEXT_HEIGHT);
            Area::new(dvec2(centre.x - size.x / 2.0, lowest - NAME_BELOW), size)
        });
        notes.iter().for_each(|note| own.add_note(note, font));
        self.views.append(&mut own.views);
        self.texts.append(&mut own.texts);
        self.lines.append(&mut own.lines);
        self.circles.append(&mut own.circles);
        name
    }

    fn lowest(&self) -> Option<f64> {
        let areas = self.views.iter().chain(&self.texts).map(|area| area.low.y);
        let lines = self.lines.iter().flatten().map(|end| end.y);
        let circles = self.circles.iter().map(|centre| centre.y - PART_NUMBER_RADIUS);
        areas.chain(lines).chain(circles).reduce(f64::min)
    }

    fn add_dimension(&mut self, RenderedDimension { text_at, outcome, .. }: &RenderedDimension) {
        let at = DVec2::from_array(*text_at);
        match outcome {
            DimensionOutcome::Value { rows, lines, .. } => {
                let rows: Vec<Row> = rows.iter().cloned().map(Row).collect();
                self.texts.push(TextBox::around_rows(at, &rows).area());
                self.lines.extend(lines.iter().map(on_paper));
            }
            DimensionOutcome::Dangling { .. } => {
                self.texts.push(TextBox::around(at, "?", DIMENSION_TEXT_HEIGHT).area());
            }
        }
    }

    fn add_cutting_line(&mut self, CuttingLine { label, line, ends, .. }: &CuttingLine) {
        self.lines.push(on_paper(line));
        for end in ends {
            self.lines.push(on_paper(&end.shaft));
            self.texts.push(TextBox::around(DVec2::from_array(end.label_at), label, CUTTING_LABEL_HEIGHT).area());
        }
    }

    fn add_note(&mut self, RenderedNote { rows, strokes, leader, .. }: &RenderedNote, font: &Font) {
        let height = DIMENSION_TEXT_HEIGHT;
        let row = |at: Point2, text: &str| Area::new(DVec2::from_array(at), dvec2(font.width(text, height), height));
        self.texts.extend(rows.iter().map(|shown| row(shown.at, &shown.text)));
        self.lines.extend(strokes.iter().map(on_paper));
        let leader = leader.iter().flat_map(|leader| leader.line.windows(2));
        self.lines.extend(leader.map(|ends| on_paper(&[ends[0], ends[1]])));
    }

    fn add_numbers(&mut self, PartNumbers { numbers, .. }: &PartNumbers) {
        self.circles.extend(numbers.iter().map(|number| DVec2::from_array(number.at)));
        self.lines.extend(numbers.iter().filter_map(|number| number.leader.as_ref()).map(on_paper));
    }

    /// With more numbers. Each is told by its leader, which starts in the middle of its circle.
    pub fn with_numbers(&self, leaders: &[[DVec2; 2]]) -> Self {
        let circles = leaders.iter().map(|leader| leader[0]);
        Self {
            circles: self.circles.iter().copied().chain(circles).collect(),
            lines: [&self.lines, leaders].concat(),
            ..self.clone()
        }
    }

    /// Whether the circle of a number fits around this point, and the name of the view below it.
    pub fn is_free(&self, at: DVec2) -> bool {
        let reach = PART_NUMBER_RADIUS + CLEARANCE;
        self.border.widened(-reach).distance(at) <= ROUNDING
            && self.views.iter().chain(&self.texts).all(|area| area.distance(at) >= reach)
            && self.lines.iter().all(|line| distance_to_line(at, *line) >= reach)
            && self.circles.iter().all(|other| other.distance(at) >= APART - ROUNDING)
            && self.name_below(at).is_none_or(|name| self.has_room_for(name.widened(CLEARANCE)))
    }

    /// Where a circle at this point pushes the name of the view, if it stands low enough for that.
    fn name_below(&self, at: DVec2) -> Option<Area> {
        let Area { low, high } = self.name?;
        let down = dvec2(0.0, low.y - (at.y - PART_NUMBER_RADIUS - NAME_BELOW));
        (down.y > 0.0).then(|| Area { low: low - down, high: high - down })
    }

    fn has_room_for(&self, text: Area) -> bool {
        let is_inside = [text.low, text.high].iter().all(|corner| self.border.distance(*corner) <= ROUNDING);
        is_inside && !self.views.iter().chain(&self.texts).any(|other| other.overlaps(&text))
    }

    /// How much longer a leader becomes on a full sheet before its circle stands here.
    pub fn price(&self, at: DVec2) -> f64 {
        let covers_text = || self.texts.iter().any(|text| text.distance(at) < PART_NUMBER_RADIUS);
        match self.is_free(at) {
            true => 0.0,
            false if covers_text() => COVERING_A_TEXT,
            false => COVERING_A_VIEW,
        }
    }

    /// Circles with their middles on the sides of this area stand along the border.
    pub fn along_border(&self) -> Area {
        let mut inside = self.border.widened(-PART_NUMBER_RADIUS - CLEARANCE);
        if self.name.is_some() {
            inside.low.y += NAME_BELOW;
        }
        inside
    }

    /// How many texts and other circles these leaders run through. Each starts in the middle of its own circle.
    pub fn in_the_way(&self, leaders: &[[DVec2; 2]]) -> usize {
        let circles = || self.circles.iter().copied().chain(leaders.iter().map(|leader| leader[0]));
        let of_one = |leader: &[DVec2; 2]| {
            let is_covered = |other: &DVec2| {
                *other != leader[0] && distance_to_line(*other, *leader) < PART_NUMBER_RADIUS + CLEARANCE
            };
            let texts = self.texts.iter().filter(|text| text.is_crossed(*leader));
            circles().filter(is_covered).count() + texts.count()
        };
        leaders.iter().map(of_one).sum()
    }
}

fn on_paper(ends: &[Point2; 2]) -> [DVec2; 2] {
    ends.map(DVec2::from_array)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use allsmith_doc_model::{DimensionId, DisplayUnits, InstanceId, NoteId, Sheet, TitleBlock, ViewId};
    use allsmith_sheet_model::{
        CuttingLineEnd, Leader, LeaderEnd, NoteRow, PartNumber, RenderedPartsList, SheetCell, TextPiece,
    };

    use super::*;

    /// 40 mm wide and high, around its middle.
    fn square(name: &str, middle: Point2) -> RenderedView {
        let [x, y] = middle;
        let corners = [[-20.0, -20.0], [20.0, -20.0], [20.0, 20.0], [-20.0, 20.0], [-20.0, -20.0]];
        let outcome = ViewOutcome::Drawn {
            model_origin: middle,
            placements: BTreeMap::new(),
            visible: vec![corners.map(|[right, up]| [x + right, y + up]).to_vec()],
            hidden: vec![],
            smooth: vec![],
            cut_faces: vec![],
            hatch: vec![],
            dimensions: vec![],
            cutting_lines: vec![],
            notes: vec![],
            part_numbers: None,
        };
        RenderedView { id: ViewId::new(), name: name.to_owned(), position: middle, axes: None, outcome }
    }

    /// In A3. Its border reaches from (20, 10) to (410, 287), and the title block from (230, 10) to (410, 46).
    fn sheet(views: Vec<RenderedView>) -> RenderedSheet {
        RenderedSheet {
            sheet: Sheet { width: 420.0, height: 297.0, ..Sheet::default() },
            units: DisplayUnits::Millimeters,
            title_block: TitleBlock::default(),
            views,
            notes: vec![],
            parts_list: None,
        }
    }

    fn dimension(text_at: Point2, outcome: DimensionOutcome) -> RenderedDimension {
        RenderedDimension { id: DimensionId::new(), text_at, outcome }
    }

    fn value(rows: Vec<Vec<TextPiece>>, lines: Vec<[Point2; 2]>) -> DimensionOutcome {
        DimensionOutcome::Value { value: 40.0, text: String::new(), rows, lines, arrows: vec![] }
    }

    fn cutting_line(label: &str, line: [Point2; 2], shaft: [Point2; 2], label_at: Point2) -> CuttingLine {
        let end = CuttingLineEnd { stroke: line, shaft, head: [line[0]; 3], label_at };
        CuttingLine { section: ViewId::new(), label: label.to_owned(), line, ends: [end.clone(), end] }
    }

    fn note(rows: Vec<NoteRow>, strokes: Vec<[Point2; 2]>, leader: Option<Leader>) -> RenderedNote {
        let (id, text) = (NoteId::new(), String::new());
        RenderedNote { id, at: [0.0; 2], text, rows, strokes, circle: None, leader, problem: None }
    }

    fn words(at: Point2) -> RenderedNote {
        note(vec![NoteRow { at, text: "Two needed".to_owned() }], vec![], None)
    }

    fn numbers(at: Point2, leader: [Point2; 2]) -> Option<PartNumbers> {
        let (instance, name) = (InstanceId::new(), String::new());
        let number = PartNumber { number: 1, instance, name, at, text_height: 3.5, leader: Some(leader) };
        Some(PartNumbers { numbers: vec![number], left_out: vec![], problem: None })
    }

    fn room(sheet: &RenderedSheet) -> Room {
        Room::of(sheet, 0, &Font::embedded().unwrap())
    }

    /// Of each thing there is a place that only this one takes.
    #[test]
    fn t_draw_25_circles_keep_clear_of_each_thing_on_a_sheet() {
        const HERE: Point2 = [200.0, 200.0];
        const FAR: Point2 = [60.0, 260.0];
        let own = || square("", [120.0, 120.0]);
        let with = |put: &dyn Fn(&mut RenderedView)| {
            let mut own = own();
            put(&mut own);
            sheet(vec![own])
        };
        let with_dimension = |shown: RenderedDimension| {
            with(&|own| {
                let ViewOutcome::Drawn { dimensions, .. } = &mut own.outcome else { unreachable!() };
                dimensions.push(shown.clone());
            })
        };
        let with_cutting_line = |line: CuttingLine| {
            with(&|own| {
                let ViewOutcome::Drawn { cutting_lines, .. } = &mut own.outcome else { unreachable!() };
                cutting_lines.push(line.clone());
            })
        };
        let with_note = |shown: RenderedNote| {
            with(&|own| {
                let ViewOutcome::Drawn { notes, .. } = &mut own.outcome else { unreachable!() };
                notes.push(shown.clone());
            })
        };
        let beside = |name: &str, shown: Option<PartNumbers>| {
            let mut other = square(name, [320.0, 120.0]);
            let ViewOutcome::Drawn { part_numbers, .. } = &mut other.outcome else { unreachable!() };
            *part_numbers = shown;
            sheet(vec![own(), other])
        };
        let failed = ViewOutcome::Failed { reason: "the part was deleted".to_owned() };
        let forty = vec![vec![TextPiece::Plain { text: "40".to_owned() }]];
        let (across, far) = ([[180.0, 200.0], [220.0, 200.0]], [FAR; 2]);
        let leader = Leader { line: vec![[240.0, 210.0], [220.0, 200.0], [180.0, 200.0]], end: LeaderEnd::Arrow };
        let cell = SheetCell { at: [230.0, 46.0], size: [15.0, 5.5], text: String::new(), text_height: 2.5 };
        let list = RenderedPartsList { cells: vec![cell], left_out: vec![], problem: None };

        for (what, sheet, at) in [
            ("the number of a dimension", with_dimension(dimension(HERE, value(forty.clone(), vec![]))), HERE),
            ("the line of a dimension", with_dimension(dimension(FAR, value(forty, vec![across]))), HERE),
            (
                "a dimension without a value",
                with_dimension(dimension(HERE, DimensionOutcome::Dangling { reason: String::new() })),
                HERE,
            ),
            ("a cutting line", with_cutting_line(cutting_line("A", across, far, FAR)), HERE),
            ("the end of a cutting line", with_cutting_line(cutting_line("A", far, across, FAR)), HERE),
            ("the letter of a cutting line", with_cutting_line(cutting_line("A", far, far, HERE)), HERE),
            ("a text in the view", with_note(words([190.0, 198.0])), HERE),
            ("a surface mark", with_note(note(vec![], vec![across], None)), HERE),
            ("the leader of a note", with_note(note(vec![], vec![], Some(leader))), HERE),
            ("a text on the sheet", RenderedSheet { notes: vec![words([190.0, 198.0])], ..sheet(vec![own()]) }, HERE),
            ("another view", beside("", None), [320.0, 120.0]),
            ("the name of another view", beside("Side", None), [320.0, 93.0]),
            ("a number of another view", beside("", numbers([320.0, 200.0], [FAR; 2])), [320.0, 200.0]),
            (
                "the leader of another number",
                beside("", numbers([320.0, 200.0], [[320.0, 195.5], [320.0, 130.0]])),
                [320.0, 165.0],
            ),
            (
                "a view that cannot be drawn",
                sheet(vec![own(), RenderedView { outcome: failed, ..square("", HERE) }]),
                HERE,
            ),
            ("the parts list", RenderedSheet { parts_list: Some(list), ..sheet(vec![own()]) }, [237.0, 53.0]),
        ] {
            let at = DVec2::from_array(at);
            assert!(room(&self::sheet(vec![own()])).is_free(at), "without {what} there is room at {at}");
            assert!(!room(&sheet).is_free(at), "{what} is covered at {at}");
        }
    }

    #[test]
    fn t_draw_25_circles_keep_their_distance() {
        let mut other = square("", [320.0, 120.0]);
        let ViewOutcome::Drawn { notes, part_numbers, .. } = &mut other.outcome else { unreachable!() };
        notes.push(note(vec![], vec![[[180.0, 200.0], [220.0, 200.0]]], None));
        *part_numbers = numbers([320.0, 220.0], [[60.0, 260.0]; 2]);
        let room = room(&sheet(vec![square("", [120.0, 120.0]), other]));
        for (what, near, clear) in [
            ("the border", [25.4, 60.0], [25.6, 60.0]),
            ("the top of the border", [120.0, 281.6], [120.0, 281.4]),
            ("the view itself", [145.4, 120.0], [145.6, 120.0]),
            ("the title block", [300.0, 51.4], [300.0, 51.6]),
            ("a line", [200.0, 205.4], [200.0, 205.6]),
            ("another circle", [330.9, 220.0], [331.1, 220.0]),
        ] {
            assert!(!room.is_free(DVec2::from_array(near)), "{near:?} is too close to {what}");
            assert!(room.is_free(DVec2::from_array(clear)), "{clear:?} is far enough from {what}");
        }
    }

    /// The name stands 8.5 mm below the lowest circle, which is 4.5 mm below its own middle.
    #[test]
    fn t_draw_25_a_circle_below_the_view_leaves_room_for_the_name() {
        let is_free = |name: &str, middle: Point2, at: Point2| {
            room(&sheet(vec![square(name, middle)])).is_free(DVec2::from_array(at))
        };
        for (what, middle, near, clear) in [
            ("the border", [120.0, 80.0], [120.0, 23.9], [120.0, 24.1]),
            ("the title block", [240.0, 120.0], [205.0, 59.9], [205.0, 60.1]),
        ] {
            assert!(!is_free("Top", middle, near), "a circle at {near:?} pushes the name into {what}");
            assert!(is_free("Top", middle, clear), "a circle at {clear:?} leaves room above {what}");
            assert!(is_free(" ", middle, near), "without a name there is room at {near:?}");
        }
        assert!(is_free("Top", [120.0, 120.0], [120.0, 93.0]), "the name makes room");
    }

    #[test]
    fn t_draw_25_on_a_full_sheet_a_view_is_covered_rather_than_a_text() {
        let mut sheet = sheet(vec![square("", [120.0, 120.0])]);
        sheet.notes.push(words([190.0, 198.0]));
        let room = room(&sheet);
        let [free, view, title_block, note] =
            [[60.0, 200.0], [120.0, 120.0], [300.0, 30.0], [200.0, 200.0]].map(|at| room.price(DVec2::from_array(at)));
        assert_eq!(free, 0.0);
        assert!(view > 0.0 && title_block > view && note == title_block, "{view}, {title_block}, {note}");
    }

    #[test]
    fn t_draw_25_what_leaders_run_through_is_counted() {
        let mut other = square("", [320.0, 120.0]);
        let ViewOutcome::Drawn { part_numbers, .. } = &mut other.outcome else { unreachable!() };
        *part_numbers = numbers([320.0, 220.0], [[60.0, 260.0]; 2]);
        let mut sheet = sheet(vec![square("", [120.0, 120.0]), other]);
        sheet.notes.push(words([190.0, 198.0]));
        let room = room(&sheet);
        for (what, leaders, count) in [
            ("nothing", vec![[[180.0, 190.0], [260.0, 190.0]]], 0),
            ("a text", vec![[[180.0, 200.0], [260.0, 200.0]]], 1),
            ("the title block", vec![[[215.0, 30.0], [260.0, 60.0]]], 1),
            ("another circle", vec![[[325.0, 260.0], [325.0, 180.0]]], 1),
            ("each other's circles", vec![[[60.0, 200.0], [60.0, 160.0]], [[63.0, 180.0], [90.0, 180.0]]], 1),
            ("their own circles only", vec![[[60.0, 200.0], [60.0, 160.0]], [[72.0, 180.0], [90.0, 180.0]]], 0),
        ] {
            let leaders: Vec<_> = leaders.iter().map(on_paper).collect();
            assert_eq!(room.in_the_way(&leaders), count, "through {what}");
        }
    }
}
