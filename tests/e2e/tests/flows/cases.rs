//! Cases around boards with the real geometry (D156).

use std::sync::Arc;

use allsmith_doc_model::{BoardId, Command, Instance, InstanceId, NumberEdit, PartId, Transform};
use allsmith_electronics_model::{
    BoardOutline, Footprint, FootprintId, Length, LooseId, PadKind, Point, Presence, Shape, Side, Size, testing::Sample,
};
use allsmith_part_library::KicadShapes;
use allsmith_session::{
    Actor, CaseChoices, CaseRequest, HostMode, Interference, MadeCase, NeededPart, Session, StandardKind,
    StandardPartRequest,
    testing::samples::{box_part, electronics},
};
use serde_json::json;

use crate::{
    boards_in_a_case::{shape_files, with_shapes},
    support::*,
};

/// The components of the board, with the size of each and the corner at which it lies.
const PARTS: [(&str, [f64; 3], [f64; 2]); 4] = [
    // Stands out from the left edge, so far that it ends in the wall.
    ("J1", [8.0, 9.0, 3.2], [-1.5, 10.0]),
    // Ends at the right edge.
    ("J2", [8.0, 9.0, 3.2], [42.0, 10.0]),
    ("C1", [6.0, 6.0, 8.0], [20.0, 8.0]),
    // On the back.
    ("U1", [5.0, 4.0, 3.0], [30.0, 20.0]),
];
const HOLES: [[f64; 2]; 4] = [[4.0, 4.0], [46.0, 4.0], [46.0, 26.0], [4.0, 26.0]];

struct Bench {
    session: Session,
    board: BoardId,
    _folder: tempfile::TempDir,
}

fn point([x, y]: [f64; 2]) -> Point {
    Point::um((x * 1000.0) as i64, (y * 1000.0) as i64)
}

/// As KiCad has it for an M3 screw.
fn hole_for_a_screw(sample: &Sample) -> Footprint {
    let mut footprint = Footprint::clone(sample.footprint("R_0603"));
    (footprint.id, footprint.name) = (FootprintId::new(), "MountingHole_3.2mm_M3".into());
    (footprint.height, footprint.models) = (None, Vec::new());
    footprint.pads.truncate(1);
    let pad = &mut footprint.pads[0];
    (pad.kind, pad.number, pad.at) = (PadKind::Hole, "".into(), Point::ORIGIN);
    pad.hole = Some(Size::square(Length::from_um(3_200)));
    footprint
}

impl Bench {
    /// With nothing on the board, which has this outline.
    fn bare(outline: Vec<Shape>) -> Self {
        let (folder, sample) = (tempfile::tempdir().unwrap(), Sample::new());
        let session = open(folder.path(), HostMode::App);
        let mut board = sample.board();
        board.outline = BoardOutline::Own { shapes: outline };
        let id = board.id;
        user(&session, electronics(&sample, board)).unwrap();
        Self { session, board: id, _folder: folder }
    }

    /// 50 × 30 mm with a hole for a screw in each corner, and with components that have real shapes.
    fn full() -> Self {
        let files = shape_files(PARTS.map(|(name, size, _)| (name.to_owned(), box_part(name, size))));
        let mut sample = Sample::new().with("R", &PARTS.map(|(name, ..)| name));
        with_shapes(&mut sample, &files.names);
        let hole = Arc::new(hole_for_a_screw(&sample));
        let mut board = sample.board();
        for (placement, (name, _, at)) in board.placements.iter_mut().zip(PARTS) {
            let placement = Arc::make_mut(placement);
            placement.at = point(at);
            placement.side = if name == "U1" { Side::Back } else { Side::Front };
        }
        let presence = Presence { in_bill: false, in_placement: false, ..Presence::default() };
        let holes = (1..).zip(HOLES).map(|(number, at)| {
            let hole = json!({
                "id": LooseId::new(), "reference": format!("H{number}"), "footprint": hole.id, "at": at, "presence": presence,
            });
            Arc::new(serde_json::from_value(hole).unwrap())
        });
        board.loose = holes.collect();
        sample.footprints.push(hole);

        let folder = tempfile::tempdir().unwrap();
        let library = KicadShapes::from_folder(files.folder.path().to_owned());
        let session = open_with(folder.path(), HostMode::App, Arc::new(real_kernel()), library);
        let id = board.id;
        user(&session, electronics(&sample, board)).unwrap();
        let bench = Self { session, board: id, _folder: folder };
        // Waits for the shapes, as long as their files are there.
        bench.session.view().plan_case(id, &CaseChoices::default()).unwrap();
        bench
    }

    fn make(&self, choices: CaseChoices) -> MadeCase {
        let request = CaseRequest { actor: Actor::User, base_revision: None, board: self.board, choices };
        let made = self.session.make_case(request).unwrap();
        assert_eq!(made.outcome.failures, []);
        made
    }

    /// Changes numbers of the case, without the beginning that all of their names have.
    fn set(&self, numbers: &[(&str, &str)]) {
        let set = |(name, formula): &(&str, &str)| NumberEdit::Set {
            name: format!("case_{name}"),
            formula: (*formula).to_owned(),
            note: None,
        };
        let edits = numbers.iter().map(set).collect();
        assert_eq!(user(&self.session, vec![Command::EditNumbers { edits }]).unwrap().failures, []);
    }

    fn volumes(&self, made: &MadeCase) -> [f64; 2] {
        [made.case, made.lid].map(|part| body(&self.session, part).volume)
    }

    /// What shares space in the assembly.
    fn overlaps(&self, made: &MadeCase) -> Vec<Interference> {
        let found = self.session.view().interference(made.assembly, 0.0).unwrap();
        assert!(
            found.boxes.is_empty() && found.unknown_heights.is_empty() && found.without_body.is_empty(),
            "{found:?}"
        );
        found.overlaps
    }

    /// Case and lid are one body each, and nothing shares space.
    #[track_caller]
    fn assert_fits(&self, made: &MadeCase) {
        self.volumes(made).into_iter().for_each(|volume| assert!(volume > 100.0, "only {volume} mm³"));
        let overlaps = self.overlaps(made);
        assert!(overlaps.is_empty(), "{overlaps:?}");
    }

    fn put(&self, made: &MadeCase, part: PartId, places: impl IntoIterator<Item = [f64; 3]>) {
        let add = |translation| {
            let placement = Transform { translation, ..Transform::IDENTITY };
            let instance =
                Instance { id: InstanceId::new(), name: String::new(), member: part.into(), grounded: true, placement };
            Command::AddInstance { assembly: made.assembly, instance }
        };
        user(&self.session, places.into_iter().map(add).collect()).unwrap();
    }
}

fn rectangle() -> Vec<Shape> {
    vec![Shape::Rectangle { from: Point::ORIGIN, to: point([50.0, 30.0]) }]
}

/// Worked out by hand: walls of this thickness with a gap of 1 mm around a board of 50 × 30 × 1.6 mm, 5 mm below it and
/// 2 mm above it, floor and lid of 2 mm, a ledge of 1 mm, and a lip of 3 mm with 0.3 mm of play.
fn volumes(wall: f64) -> [f64; 2] {
    let around = |distance: f64| (50.0 + 2.0 * distance) * (30.0 + 2.0 * distance);
    let (outside, inside, rim) = (around(1.0 + wall), around(1.0), 1.0 + 0.6 * wall);
    let case = outside * 10.6 - inside * 3.6 - around(-1.0) * 5.0 - (around(rim) - inside) * 3.3;
    [case, outside * 2.0 + (around(rim - 0.3) - inside) * 3.0]
}

#[test]
fn t_seam_116_a_case_has_the_volume_that_its_sizes_say_and_follows_them() {
    let bench = Bench::bare(rectangle());
    let made = bench.make(CaseChoices { corner: Some(0.0), ..CaseChoices::default() });
    let assert_wall = |wall: f64| {
        bench.volumes(&made).into_iter().zip(volumes(wall)).for_each(|(made, expected)| assert_near(made, expected));
        bench.assert_fits(&made);
    };
    assert_wall(2.0);
    bench.set(&[("wall", "3")]);
    assert_wall(3.0);
}

#[test]
#[ignore = "slow"]
fn t_seam_116_nothing_of_a_case_is_where_the_board_its_components_plugs_or_screws_are() {
    let bench = Bench::full();
    let made = bench.make(CaseChoices::default());
    let open: Vec<_> = made.plan.openings.iter().map(|one| (one.component.as_str(), one.is_open)).collect();
    assert_eq!(open, [("J1", true), ("J2", true)]);
    let [NeededPart { kind: StandardKind::CapScrew, size: "M3", length, count: 4 }, _] = made.plan.parts[..] else {
        panic!("{:?}", made.plan.parts)
    };
    bench.assert_fits(&made);

    let (kind, size) = (StandardKind::CapScrew, "M3".to_owned());
    let wish = StandardPartRequest { actor: Actor::User, base_revision: None, kind, size, length };
    let screw = bench.session.add_standard_part(wish).unwrap().part;
    let top = 1.6 + made.plan.sizes.above + made.plan.sizes.floor;
    bench.put(&made, screw, HOLES.map(|[x, y]| [x, y, top]));
    // As wide as the openings, except for a tenth of a millimetre on each side. One ends at each plug.
    let cable = box_part("Cable", [20.0, 10.8, 5.0]);
    user(&bench.session, cable.commands.clone()).unwrap();
    bench.put(&made, cable.part, [[-21.5, 9.1, 0.75], [50.0, 9.1, 0.75]]);
    bench.assert_fits(&made);

    bench.set(&[("wall", "3")]);
    bench.assert_fits(&made);
    bench.set(&[("opening", "0.2")]);
    assert!(!bench.overlaps(&made).is_empty(), "the cables are wider than these openings");
    bench.set(&[
        ("wall", "2.5"),
        ("gap", "2"),
        ("below", "8"),
        ("lip", "2"),
        ("play", "0.5"),
        ("opening", "2"),
        ("corner", "6"),
    ]);
    bench.assert_fits(&made);
}

#[test]
#[ignore = "slow"]
fn t_seam_116_boards_with_other_outlines_get_a_case_too() {
    let corners = [[0.0, 0.0], [50.0, 0.0], [50.0, 15.0], [20.0, 15.0], [20.0, 30.0], [0.0, 30.0], [0.0, 0.0]];
    let l_shape = Shape::Lines { points: corners.map(point).into() };
    let round = Shape::Circle { center: point([25.0, 15.0]), radius: Length::from_um(15_000) };
    for (outline, box_volume) in [(l_shape, 50.0 * 30.0), (round, 30.0 * 30.0)] {
        let bench = Bench::bare(vec![outline]);
        let made = bench.make(CaseChoices::default());
        assert!(made.plan.follows_outline);
        bench.assert_fits(&made);
        let [following, _] = bench.volumes(&made);
        bench.set(&[("wall", "3"), ("corner", "1")]);
        bench.assert_fits(&made);

        let made = bench.make(CaseChoices { follows_outline: Some(false), ..CaseChoices::default() });
        bench.assert_fits(&made);
        let [boxed, _] = bench.volumes(&made);
        assert!(boxed > following, "{boxed} mm³ around {box_volume} mm², and {following} mm³ along the outline");
    }
}
