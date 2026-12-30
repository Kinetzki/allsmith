//! T-BODY-02 to T-BODY-04: how high a part is, and what is none.

use allsmith_electronics_model::{Angle, ComponentModel, Footprint, Length, Ratio};
use allsmith_stand_in::{Height, HeightOrigin, body};

use crate::support::{part, shown};

fn um(um: i64) -> Option<Length> {
    Some(Length::from_um(um))
}

#[test]
fn t_body_02_a_height_that_was_entered_is_taken() {
    let entered = |height| Footprint { height, ..part("Connector_JST", "Part_Vertical") };
    for height in [100, 101, 8_500] {
        let shown = shown(&entered(um(height)));
        let length = Length::from_um(height);
        assert_eq!(shown.height, Height { length, origin: HeightOrigin::Entered });
        assert_eq!((shown.block.from, shown.block.to), (0.0, length.mm()));
    }
    for height in [90, 0] {
        assert_eq!(body(&entered(um(height))), None, "{height} µm");
    }
}

#[test]
fn t_body_03_what_is_only_copper_printing_or_a_hole_has_no_body() {
    let bridge = Footprint { net_ties: vec![vec!["1".into(), "2".into()]], ..part("Jumper", "Bridge") };
    let kinds = [
        ("a test point", part("TestPoint", "TestPoint_Pad_D1.0mm")),
        ("an antenna", part("RF_Antenna", "Texas_SWRA117D_2.4GHz_Left")),
        ("a logo", part("Symbol", "OSHW-Logo_5.7x6mm_SilkScreen")),
        ("a net tie", part("NetTie", "NetTie-2_SMD_Pad0.5mm")),
        ("pads that are joined on purpose", bridge),
        ("a mark for the assembly machine", part("Fiducial", "Fiducial_1mm_Mask2mm")),
    ];
    for (name, footprint) in kinds {
        assert_eq!(body(&footprint), None, "{name}");
        // A chip antenna and a loop to clip a probe to are in the same libraries.
        let shape = ComponentModel {
            file: "Part.step".into(),
            copy: None,
            offset: [Length::ZERO; 3],
            rotation: [Angle::ZERO; 3],
            scale: [Ratio::ONE; 3],
        };
        assert!(body(&Footprint { models: vec![shape], ..footprint.clone() }).is_some(), "{name} with a 3D shape");
        assert!(body(&Footprint { height: um(1_500), ..footprint }).is_some(), "{name} with a height");
    }
}

#[test]
fn t_body_04_without_a_height_it_is_the_usual_one_of_the_kind() {
    let usual = [
        ("Connector_JST", "JST_PH_S2B-PH-K_1x02_P2.00mm_Horizontal", 4_800),
        ("Connector_JST", "JST_PH_B2B-PH-K_1x02_P2.00mm_Vertical", 6_000),
        ("Connector_Molex", "Molex_5566_2x01_Angled", 3_400),
        ("Package_SO", "SOIC-8_3.9x4.9mm_P1.27mm", 1_200),
        // The library has no such direction, but its group has.
        ("Connector_Samtec", "Samtec_Horizontal", 4_200),
        ("Connector_JST", "JST_BM02", 6_300),
        // Neither the library nor its group has this direction.
        ("Relay_SMD", "Relay_Horizontal", 5_000),
        ("Battery", "BatteryHolder_Vertical", 8_600),
        // No such library ships, but others of its group do.
        ("Connector_Mine", "Plug", 6_300),
    ];
    for (library, name, height) in usual {
        let shown = shown(&part(library, name));
        let length = Length::from_um(height);
        assert_eq!(shown.height, Height { length, origin: HeightOrigin::Usual }, "{library}:{name}");
        assert_eq!(shown.block.to, length.mm());
    }

    let own = [part("Mine", "Part"), Footprint { source: None, ..part("Connector_JST", "Part") }];
    for footprint in own {
        let height = shown(&footprint).height;
        assert_eq!(height, Height { length: Length::from_um(1_000), origin: HeightOrigin::Unknown });
    }
}
