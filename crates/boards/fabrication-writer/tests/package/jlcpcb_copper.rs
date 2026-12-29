//! T-FAB-14: which copper to choose at JLCPCB, and how fine that can be. Its numbers are those of F112.

use allsmith_electronics_model::{CopperLayer, CopperThickness, Length};
use allsmith_fabrication_writer::{JlcpcbCopper, Weight, jlcpcb};

use crate::bench::Bench;

/// For copper that is this thick on all layers, in µm.
fn copper(copper_layers: u8, um: f64) -> JlcpcbCopper {
    let mut bench = Bench::new(copper_layers);
    let thickness = length(um);
    bench.board.copper_thickness = CopperThickness { outer: thickness, inner: thickness };
    jlcpcb(&bench.state(), None).unwrap().copper
}

fn length(um: f64) -> Length {
    Length::from_nm((um * 1_000.0).round() as i64)
}

/// The least width is in µm as well.
fn weight(ounces: impl Into<Option<f64>>, least: f64) -> Weight {
    Weight { ounces: ounces.into(), least: length(least) }
}

#[test]
fn t_fab_14_with_two_layers_there_are_five_weights() {
    let expected = [
        (15.2, weight(1.0, 100.0)),
        (35.0, weight(1.0, 100.0)),
        (35.56, weight(1.0, 100.0)),
        (36.8, weight(1.0, 100.0)),
        (37.0, weight(2.0, 160.0)),
        (50.0, weight(2.0, 160.0)),
        (70.0, weight(2.0, 160.0)),
        (87.5, weight(2.5, 200.0)),
        (105.0, weight(3.5, 250.0)),
        (122.5, weight(3.5, 250.0)),
        (157.5, weight(4.5, 300.0)),
        (165.0, weight(4.5, 300.0)),
        (166.0, weight(None, 300.0)),
        (200.0, weight(None, 300.0)),
    ];
    for (um, outer) in expected {
        assert_eq!(copper(2, um), JlcpcbCopper { outer, inner: None }, "{um} µm");
    }
}

#[test]
fn t_fab_14_with_more_layers_there_are_fewer_outside_and_half_an_ounce_inside() {
    let expected = [
        (15.2, weight(1.0, 88.9), weight(0.5, 88.9)),
        (17.5, weight(1.0, 88.9), weight(0.5, 88.9)),
        (18.0, weight(1.0, 88.9), weight(0.5, 88.9)),
        (19.0, weight(1.0, 88.9), weight(1.0, 88.9)),
        (35.0, weight(1.0, 88.9), weight(1.0, 88.9)),
        (70.0, weight(2.0, 160.0), weight(2.0, 160.0)),
        (105.0, weight(None, 160.0), weight(None, 160.0)),
    ];
    for (um, outer, inner) in expected {
        assert_eq!(copper(4, um), JlcpcbCopper { outer, inner: Some(inner) }, "{um} µm");
    }
}

#[test]
fn t_fab_14_each_layer_is_as_fine_as_its_own_copper_allows() {
    let mut bench = Bench::new(4);
    let least = |bench: &Bench| {
        let copper = jlcpcb(&bench.state(), None).unwrap().copper;
        ["F.Cu", "In1.Cu", "In2.Cu", "B.Cu"].map(|layer| copper.least_on(layer.parse::<CopperLayer>().unwrap()).mm())
    };
    assert_eq!(least(&bench), [0.0889; 4], "with the usual copper");
    bench.board.copper_thickness.outer = Length::from_um(70);
    assert_eq!(least(&bench), [0.16, 0.0889, 0.0889, 0.16]);
    bench.board.copper_thickness = CopperThickness { outer: Length::from_um(35), inner: Length::from_um(70) };
    assert_eq!(least(&bench), [0.0889, 0.16, 0.16, 0.0889]);
}
