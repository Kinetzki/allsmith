//! The library that ships with allsmith, as `scripts/fetch-libraries.ps1` packs it.

use std::{
    path::Path,
    sync::LazyLock,
    time::{Duration, Instant},
};

use allsmith_electronics_model::{LibraryRef, ModelOrigin, PadShape, Point};
use allsmith_part_library::{Folders, PartKind, PartLibrary, PartSimulation, PartSource, Places};

use crate::support::{find, names, open};

/// Opened once for all tests.
fn shipped() -> &'static PartLibrary {
    static SHIPPED: LazyLock<PartLibrary> = LazyLock::new(|| {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.deps/library/kicad.parts");
        assert!(file.is_file(), "{} is missing, scripts/fetch-libraries.ps1 gets it", file.display());
        open(&file)
    });
    &SHIPPED
}

#[test]
fn t_lib_01_the_obvious_part_comes_first() {
    let cases = [
        (PartKind::Symbol, "Device:R", "Device:R"),
        (PartKind::Symbol, "R", "Device:R"),
        (PartKind::Symbol, "LM358", "Amplifier_Operational:LM358"),
        (PartKind::Symbol, "resistor", "Device:R"),
        (PartKind::Symbol, "npn transistor", "Device:Q_NPN"),
        (PartKind::Symbol, "ne555", "Timer:NE555D"),
        (PartKind::Symbol, "+3v3", "power:+3V3"),
        (PartKind::Symbol, "gnd", "power:GND"),
        (PartKind::Footprint, "R 0603", "Resistor_SMD:R_0603_1608Metric"),
        (PartKind::Footprint, "resistor 0603", "Resistor_SMD:R_0603_1608Metric"),
        (PartKind::Footprint, "c_0402", "Capacitor_SMD:C_0402_1005Metric"),
        (PartKind::Footprint, "0402 capacitor", "Capacitor_SMD:C_0402_1005Metric"),
        (PartKind::Footprint, "SOT-23", "Package_TO_SOT_SMD:SOT-23"),
        (PartKind::Footprint, "Package_TO_SOT_SMD:SOT-23", "Package_TO_SOT_SMD:SOT-23"),
    ];
    for (kind, text, first) in cases {
        assert_eq!(names(&find(shipped(), kind, text, 0)).first().map(String::as_str), Some(first), "{text}");
    }
    assert_eq!(find(shipped(), PartKind::Symbol, "there is no such part", 0).total, 0);
}

#[test]
fn t_lib_01_everything_of_kicad_can_be_found() {
    for (kind, total) in [(PartKind::Symbol, 22_911), (PartKind::Footprint, 15_468)] {
        let page = find(shipped(), kind, "", 0);
        assert_eq!((page.total, page.entries.len()), (total, 50));
    }
}

#[test]
fn t_lib_01_a_search_takes_less_than_a_fifth_of_a_second() {
    for kind in [PartKind::Symbol, PartKind::Footprint] {
        for text in ["", "e", "R 0603", "dual opamp rail-to-rail", "there is no such part"] {
            let time = || {
                let started = Instant::now();
                find(shipped(), kind, text, 3);
                started.elapsed()
            };
            // The best of a few, because other work on the computer is not what this is about.
            let best = (0..5).map(|_| time()).min().unwrap();
            assert!(best < Duration::from_millis(200), "{text}: {best:?}");
        }
    }
}

#[test]
fn t_lib_02_a_derived_symbol_has_the_pins_of_its_original() {
    let symbol = shipped().symbol(&LibraryRef::new("Amplifier_Operational", "LM358")).unwrap();
    let units: Vec<Vec<_>> = symbol
        .units
        .iter()
        .map(|unit| unit.pins.iter().map(|pin| (&*pin.number, &*pin.name, pin.at)).collect())
        .collect();
    let expected = [
        vec![("1", "", Point::um(7620, 0)), ("2", "-", Point::um(-7620, -2540)), ("3", "+", Point::um(-7620, 2540))],
        vec![("5", "+", Point::um(-7620, 2540)), ("6", "-", Point::um(-7620, -2540)), ("7", "", Point::um(7620, 0))],
        vec![("4", "V-", Point::um(-2540, -7620)), ("8", "V+", Point::um(-2540, 7620))],
    ];
    let sorted: Vec<Vec<_>> = units
        .into_iter()
        .map(|mut pins| {
            pins.sort();
            pins
        })
        .collect();
    assert_eq!(sorted, expected);
    assert_eq!((symbol.name.as_str(), symbol.value.as_str()), ("LM358", "LM358"));
}

#[test]
fn t_lib_02_a_footprint_has_the_pads_of_kicad() {
    let footprint = shipped().footprint(&LibraryRef::new("Resistor_SMD", "R_0603_1608Metric")).unwrap();
    let pads: Vec<_> = footprint.pads.iter().map(|pad| (&*pad.number, pad.at, pad.shape.size().width.mm())).collect();
    assert_eq!(pads, [("1", Point::um(-825, 0), 0.8), ("2", Point::um(825, 0), 0.8)]);
    assert!(footprint.pads.iter().all(|pad| matches!(pad.shape, PadShape::Rounded { .. })));
    assert_eq!(footprint.models[0].file, "Resistor_SMD.3dshapes/R_0603_1608Metric.step");
}

#[test]
fn t_lib_20_a_part_comes_with_the_generic_model_of_kicad() {
    type Pins = &'static [(&'static str, &'static str)];
    let cases: [(&str, &str, &[Pins]); 4] = [
        ("Transistor_BJT:BC847", "NPN transistor", &[&[("B", "1"), ("C", "3"), ("E", "2")]]),
        ("Diode:1N4148", "diode", &[&[("A", "2"), ("K", "1")]]),
        (
            "Amplifier_Operational:Opamp_Dual",
            "kicad_builtin_opamp_dual",
            &[&[
                ("in1+", "3"),
                ("in1-", "2"),
                ("in2+", "5"),
                ("in2-", "6"),
                ("out1", "1"),
                ("out2", "7"),
                ("vcc", "8"),
                ("vee", "4"),
            ]],
        ),
        ("Device:LED", "", &[]),
    ];
    for (name, model, copies) in cases {
        let PartSimulation { model: found, left_out } = shipped().simulation(&name.parse().unwrap()).unwrap();
        assert_eq!(left_out, [], "{name}");
        let Some(found) = found else {
            assert_eq!(model, "", "{name} has no model");
            continue;
        };
        assert_eq!((found.model.name.as_str(), found.model.behavior.origin()), (model, ModelOrigin::Generic));
        let pins = |copy: &Pins| copy.iter().map(|(pin, number)| ((*pin).to_owned(), (*number).to_owned())).collect();
        assert_eq!(found.copies, copies.iter().map(pins).collect::<Vec<_>>(), "{name}");
    }
}

/// Those that allsmith refuses are made of program code, or have a signal that it does not know. Sources belong to a
/// test setup (A410).
#[test]
#[ignore = "slow"]
fn t_lib_20_all_models_of_kicad_can_be_used_but_these() {
    let (mut refused, mut count) = (Vec::new(), 0);
    for page in 0.. {
        let found = find(shipped(), PartKind::Symbol, "", page);
        if found.entries.is_empty() {
            break;
        }
        for entry in found.entries {
            let PartSimulation { model, left_out } = shipped().simulation(&entry.name).unwrap();
            count += usize::from(model.is_some());
            refused.extend(left_out.iter().map(|_| entry.name.to_string()));
        }
    }
    refused.sort();
    let expected = [
        "Device:R_Potentiometer_Dual",
        "Device:R_Potentiometer_Dual_MountingPin",
        "Device:R_Potentiometer_Dual_Separate",
        "Simulation_SPICE:IAM",
        "Simulation_SPICE:IBIS_DEVICE",
        "Simulation_SPICE:IBIS_DEVICE_DIFF",
        "Simulation_SPICE:IBIS_DRIVER",
        "Simulation_SPICE:IBIS_DRIVER_DIFF",
        "Simulation_SPICE:ISFFM",
        "Simulation_SPICE:VAM",
        "Simulation_SPICE:VSFFM",
    ];
    assert_eq!((refused, count), (expected.map(str::to_owned).to_vec(), 328));
}

/// The build puts it there, so that tests and programs of a development build find it like installed ones.
#[test]
fn the_library_lies_beside_the_running_program() {
    shipped();
    let library = PartLibrary::new(Places::beside_current_exe(&Folders::default()).unwrap());
    assert_eq!(names(&find(&library, PartKind::Symbol, "Device:R", 0))[0], "Device:R");
}
