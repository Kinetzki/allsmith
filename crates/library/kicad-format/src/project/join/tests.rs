use allsmith_electronics_model::{
    Angle, Board, BoardId, Point, Presence, Side,
    testing::{Sample, chip, header},
};

use super::*;

const PATH: &str = "/aa/bb";

struct Files {
    schematic: Schematic,
    board: BoardFile,
}

impl Files {
    /// The components name the footprint `Samples:R_0603`, which is on the board. `Pins_1x02` is there, too.
    fn new(references: &[&str]) -> Self {
        let mut circuit = Sample::new().with("R", references).circuit;
        for component in &mut circuit.components {
            Arc::make_mut(component).footprint = None;
        }
        let footprints = circuit.components.iter().map(|item| (item.id, LibraryRef::new("Samples", "R_0603")));
        let footprints = footprints.collect();
        let board = Board::new(BoardId::new(), "Main", None);
        Self {
            schematic: Schematic {
                circuit,
                symbols: Vec::new(),
                paths: BTreeMap::new(),
                footprints,
                models: Vec::new(),
            },
            board: BoardFile { board, footprints: vec![chip("R_0603"), header("Pins_1x02")], links: BTreeMap::new() },
        }
    }

    fn component(&mut self, reference: &str) -> &mut Component {
        let components = &mut self.schematic.circuit.components;
        let component = components.iter_mut().find(|item| item.reference == reference);
        Arc::make_mut(component.expect("the component is in the schematic"))
    }

    fn put(&mut self, reference: &str) -> &mut LooseFootprint {
        let loose = LooseFootprint {
            id: LooseId::new(),
            reference: reference.into(),
            value: String::new(),
            footprint: self.board.footprints[0].id,
            at: Point::um(5_000, 7_000),
            angle: Angle::ZERO,
            side: Side::Front,
            locked: false,
            fitted: true,
            presence: Presence::default(),
            pads: BTreeMap::new(),
            reference_text: None,
            value_text: None,
        };
        self.board.board.loose.push(Arc::new(loose));
        Arc::make_mut(self.board.board.loose.last_mut().expect("one was just added"))
    }

    fn link(&mut self, loose: LooseId, path: &str, only_on_board: bool) {
        self.board.links.insert(loose, Link { path: path.into(), only_on_board, library: None });
    }

    /// Where nothing else is said, the board calls a footprint as its library does.
    fn join(mut self) -> KicadProject {
        for loose in &self.board.board.loose {
            let nothing = Link { path: String::new(), only_on_board: false, library: None };
            let link = self.board.links.entry(loose.id).or_insert(nothing);
            if link.library.is_none() {
                let footprint = self.board.footprints.iter().find(|item| item.id == loose.footprint);
                link.library = footprint.and_then(|footprint| footprint.source.clone());
            }
        }
        join(Some(self.schematic), Some(self.board))
    }
}

fn component<'a>(project: &'a KicadProject, reference: &str) -> &'a Component {
    let circuit = project.circuit.as_ref().unwrap();
    circuit.components.iter().find(|item| item.reference == reference).unwrap()
}

fn placed(project: &KicadProject) -> Vec<&str> {
    let circuit = project.circuit.as_ref().unwrap();
    let placements = &project.board.as_ref().unwrap().placements;
    placements.iter().map(|item| circuit.component(item.component).unwrap().reference.as_str()).collect()
}

fn loose(project: &KicadProject) -> Vec<&str> {
    project.board.as_ref().unwrap().loose.iter().map(|item| item.reference.as_str()).collect()
}

fn missing_on_board(reference: &str) -> Difference {
    Difference::OnlyInCircuit { reference: reference.into() }
}

fn only_on_board(reference: &str) -> Difference {
    Difference::OnlyOnBoard { reference: reference.into() }
}

#[test]
fn a_footprint_belongs_to_the_component_that_its_path_names_or_else_its_reference() {
    let mut files = Files::new(&["R1", "R2", "R3"]);
    files.schematic.paths.insert(PATH.into(), files.schematic.circuit.components[0].id);
    let renamed = files.put("R2").id;
    files.link(renamed, PATH, false);
    files.put("r2");
    let project = files.join();
    assert_eq!(placed(&project), ["R1", "R2"]);
    assert_eq!(loose(&project), [""; 0]);
    let board = |reference: &str, board: &str| Difference::Property {
        reference: reference.into(),
        property: Property::Reference,
        circuit: reference.into(),
        board: board.into(),
    };
    assert_eq!(project.differences, [board("R1", "R2"), board("R2", "r2"), missing_on_board("R3")]);
}

#[test]
fn t_kicad_09_what_is_on_one_side_only_is_listed_unless_that_was_wanted() {
    let mut files = Files::new(&["R1", "R2"]);
    files.component("R2").presence.on_board = false;
    files.put("H1");
    let logo = files.put("LOGO1").id;
    files.link(logo, "", true);
    let nameless = files.board.footprints[1].id;
    files.put("").footprint = nameless;
    let project = files.join();
    assert_eq!(loose(&project), ["H1", "LOGO1", ""]);
    let expected = [only_on_board("H1"), only_on_board("Pins_1x02"), missing_on_board("R1")];
    assert_eq!(project.differences, expected);
}

#[test]
fn a_second_footprint_with_the_same_reference_belongs_to_the_board() {
    let mut files = Files::new(&["R1"]);
    files.put("R1").at = Point::um(1_000, 0);
    files.put("R1").at = Point::um(2_000, 0);
    let project = files.join();
    let board = project.board.as_ref().unwrap();
    assert_eq!(board.placements[0].at, Point::um(1_000, 0));
    assert_eq!(board.loose[0].at, Point::um(2_000, 0));
    assert_eq!(project.differences, [only_on_board("R1")]);
}

#[test]
fn t_kicad_09_the_footprint_comes_from_the_board_and_the_rest_from_the_schematic() {
    let mut files = Files::new(&["R1", "R2"]);
    files.component("R1").value = "10k".into();
    let pins = files.board.footprints[1].id;
    let on_board = files.put("R1");
    (on_board.value, on_board.fitted, on_board.footprint) = ("12k".into(), false, pins);
    let project = files.join();
    let difference = |property, circuit: &str, board: &str| Difference::Property {
        reference: "R1".into(),
        property,
        circuit: circuit.into(),
        board: board.into(),
    };
    let expected = [
        difference(Property::Value, "10k", "12k"),
        difference(Property::Footprint, "Samples:R_0603", "Samples:Pins_1x02"),
        difference(Property::Fitted, "yes", "no"),
        missing_on_board("R2"),
    ];
    assert_eq!(project.differences, expected);
    let r1 = component(&project, "R1");
    assert_eq!((r1.value.as_str(), r1.fitted, r1.footprint), ("10k", true, Some(pins)));
    let still_wanted: Vec<_> = project.wanted.keys().copied().collect();
    assert_eq!(still_wanted, [component(&project, "R2").id]);
}

/// Our files name the project's own library there, and tell elsewhere where the footprint was copied from.
#[test]
fn t_kicad_05_footprints_are_compared_by_what_the_board_calls_them() {
    let mut files = Files::new(&["R1"]);
    let own = LibraryRef::new("Blinker", "R_0603");
    files.schematic.footprints.insert(files.schematic.circuit.components[0].id, own.clone());
    let loose = files.put("R1").id;
    files.board.links.insert(loose, Link { path: String::new(), only_on_board: false, library: Some(own) });
    assert_eq!(files.join().differences, []);
}

/// KiCad has `~` on the board for it, which the reader has taken away already.
#[test]
fn t_kicad_05_a_missing_value_is_no_difference() {
    let mut files = Files::new(&["R1"]);
    files.component("R1").value = NO_VALUE.into();
    files.put("R1");
    assert_eq!(files.join().differences, []);
}

#[test]
fn a_component_is_left_out_of_bill_and_placement_when_either_file_says_so() {
    let mut files = Files::new(&["R1"]);
    files.component("R1").presence = Presence { on_board: false, in_bill: false, in_placement: true };
    files.put("R1").presence = Presence { on_board: true, in_bill: true, in_placement: false };
    let project = files.join();
    let expected = Presence { on_board: true, in_bill: false, in_placement: false };
    assert_eq!(component(&project, "R1").presence, expected);
}

#[test]
fn a_placement_keeps_place_side_lock_and_the_nets_at_all_its_pads() {
    let mut files = Files::new(&["R1"]);
    let on_board = files.put("R1");
    on_board.angle = Angle::from_degrees(90);
    (on_board.side, on_board.locked) = (Side::Back, true);
    on_board.pads.insert("1".into(), "GND".into());
    let project = files.join();
    let board = project.board.as_ref().unwrap();
    assert_eq!(board.circuit, project.circuit.as_ref().map(|circuit| circuit.id));
    let placement = &board.placements[0];
    let (at, angle) = (Point::um(5_000, 7_000), Angle::from_degrees(90));
    assert_eq!((placement.at, placement.angle, placement.side, placement.locked), (at, angle, Side::Back, true));
    let nets = [("1".to_owned(), Some("GND".into())), ("2".to_owned(), None)];
    assert_eq!(project.pads[&placement.component], BTreeMap::from(nets));
}

#[test]
fn a_board_alone_keeps_its_footprints_and_a_schematic_alone_asks_for_them() {
    let mut files = Files::new(&["R1"]);
    files.put("R1");
    let board = join(None, Some(files.board));
    assert_eq!((loose(&board), board.circuit.is_none()), (vec!["R1"], true));
    assert_eq!((board.differences.len(), board.footprints.len()), (0, 2));
    let schematic = join(Some(files.schematic), None);
    assert_eq!((schematic.board.is_none(), schematic.differences.len(), schematic.wanted.len()), (true, 0, 1));
}
