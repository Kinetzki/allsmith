//! T-SESSION-125: a 3D shape that stands wrong is turned, or goes to the next place that comes into question.

use allsmith_doc_model::Command;
use allsmith_electronics_model::{Angle, Axis, FootprintEdit, FootprintId, Length, Ratio, ShapePlace};
use allsmith_kernel_proto::KernelError;
use allsmith_session::{Actor, ErrorCode, PlacedShape, SessionError, ShapeTurn};

use crate::{
    common::Rig,
    own_shapes::{Bench, SWITCH},
};

const OF_KICAD: &str = "Resistors.3dshapes/R_0603.step";

impl Bench {
    fn turn(&self, index: usize, about: Option<Axis>) -> Result<PlacedShape, SessionError> {
        let footprint = self.footprint("R_0603").id;
        self.rig.session.turn_shape(ShapeTurn { actor: Actor::User, base_revision: None, footprint, index, about })
    }

    fn place(&self, index: usize) -> ShapePlace {
        self.footprint("R_0603").models[index].place()
    }

    fn put(&self, index: usize, place: ShapePlace) {
        let edits = vec![FootprintEdit::PlaceShape { index, place }];
        self.rig.user(vec![Command::EditFootprint { footprint: self.footprint("R_0603").id, edits }]).unwrap();
    }

    fn label(&self) -> String {
        self.rig.session.snapshot().undo.as_ref().unwrap().label.clone()
    }
}

fn place(degrees: [i32; 3], offset: [i64; 3]) -> ShapePlace {
    ShapePlace {
        rotation: degrees.map(Angle::from_degrees),
        offset: offset.map(|along| Length::from_um(1_000 * along)),
        ..ShapePlace::default()
    }
}

#[test]
fn t_session_125_it_goes_through_all_places_and_begins_anew() {
    let bench = Bench::new(None);
    let places = bench.add("R_0603", SWITCH).unwrap().places;
    let calls = bench.rig.kernel.calls();
    for step in 1..=places.len() {
        let before = bench.rig.revision();
        let moved = bench.turn(0, None).unwrap();
        let expected = places[step % places.len()];
        assert_eq!((moved.places[0], bench.place(0), moved.index), (expected, expected, 0));
        assert_eq!((moved.outcome.revision, bench.label().as_str()), (before + 1, "Move 3D shape"));
        assert_eq!(moved.places.len(), places.len(), "the others are still named");
        assert_eq!(bench.cubes(), bench.on_each(&expected), "every component shows it");
    }
    assert_eq!(bench.rig.kernel.calls(), calls, "the shape is not read again");
    bench.rig.session.undo(Actor::User, None).unwrap();
    assert_eq!(bench.place(0), places[places.len() - 1]);

    bench.put(0, place([0, 0, 30], [7, 0, 0]));
    assert_eq!(bench.turn(0, None).unwrap().places[0], places[0], "it stood at none of them");
}

/// The cube of 10 mm has a corner at its origin, and stands in the middle of the footprint and on the board again.
#[test]
fn t_session_125_it_turns_by_a_quarter_about_an_axis_and_stands_again() {
    let bench = Bench::new(None);
    let first = bench.add("R_0603", SWITCH).unwrap().places[0];
    let quarters = [
        (Axis::X, place([270, 0, 0], [-5, 5, 0])),
        (Axis::Y, place([0, 270, 0], [-5, -5, 10])),
        (Axis::Z, place([0, 0, 270], [5, -5, 0])),
    ];
    for (about, expected) in quarters {
        let turned = bench.turn(0, Some(about)).unwrap();
        assert_eq!((turned.places[0], bench.place(0)), (expected, expected), "{about:?}");
        assert_eq!(bench.label(), "Turn 3D shape");
        assert!(turned.places[1..].iter().all(|place| *place != expected), "it is named once");
        for _ in 1..4 {
            bench.turn(0, Some(about)).unwrap();
        }
        assert_eq!(bench.place(0), first, "four quarters about {about:?}");
    }
}

#[test]
fn t_session_125_shapes_of_kicad_turn_as_well_and_every_scale_stays() {
    let rig = Rig::app();
    rig.library.add_shape(OF_KICAD, b"resistor");
    let bench = Bench::on(rig, &[OF_KICAD]);
    bench.add("R_0603", SWITCH).unwrap();
    let scale = [2.0, 2.0, 1.0].map(|times| Ratio::try_from(times).unwrap());
    for index in [0, 1] {
        let other = bench.place(1 - index);
        bench.put(index, ShapePlace { scale, ..ShapePlace::default() });
        for about in [Some(Axis::Z), None] {
            assert_eq!(bench.turn(index, about).unwrap().places[0].scale, scale);
        }
        assert_eq!((bench.place(index).scale, bench.place(1 - index)), (scale, other), "the other one stays");
    }
}

#[test]
fn t_session_125_what_cannot_be_turned_leaves_everything_as_it_was() {
    let bench = Bench::on(Rig::app(), &["Nowhere.3dshapes/Gone.step"]);
    bench.add("R_0603", SWITCH).unwrap();
    let now = bench.rig.base();
    let request = |actor, base_revision| ShapeTurn {
        actor,
        base_revision,
        footprint: bench.footprint("R_0603").id,
        index: 1,
        about: Some(Axis::X),
    };
    let from_user = || request(Actor::User, None);
    let cases = [
        (ShapeTurn { index: 2, ..from_user() }, ErrorCode::NotFound),
        (ShapeTurn { footprint: FootprintId::new(), ..from_user() }, ErrorCode::NotFound),
        (ShapeTurn { index: 0, ..from_user() }, ErrorCode::ImportFailed),
        (request(Actor::Agent, now.map(|revision| revision - 1)), ErrorCode::StaleRevision),
        (request(Actor::Agent, None), ErrorCode::InvalidArgs),
    ];
    for (request, expected) in cases {
        let before = bench.traces();
        let error = bench.rig.session.turn_shape(request).unwrap_err();
        assert_eq!((error.code, bench.traces()), (expected, before), "{error}");
    }
    bench.rig.session.turn_shape(request(Actor::Agent, now)).unwrap();
}

#[test]
fn t_session_125_the_geometry_program_can_fail_while_it_reads_the_shape() {
    let bench = Bench::new(None);
    bench.add("R_0603", SWITCH).unwrap();
    bench.rig.session.save().unwrap();
    let Bench { rig: Rig { repository, session, .. }, .. } = bench;
    drop(session);

    let again = Rig::reopen(allsmith_session::HostMode::App, repository).unwrap();
    let footprints = again.session.snapshot().project.footprints.clone();
    let footprint = footprints.iter().find(|footprint| footprint.name == "R_0603").unwrap().id;
    let turn = || {
        let about = Some(Axis::Z);
        again.session.turn_shape(ShapeTurn { actor: Actor::User, base_revision: None, footprint, index: 0, about })
    };
    let before = again.fingerprint();
    again.kernel.fail_next(KernelError::Unavailable { reason: "it is missing".into() });
    assert_eq!((turn().unwrap_err().code, again.fingerprint()), (ErrorCode::KernelUnavailable, before));
    // The form that loads faster is read first. When that goes wrong, there is still the file itself.
    again.kernel.fail_next(KernelError::Crash);
    turn().unwrap();
}
