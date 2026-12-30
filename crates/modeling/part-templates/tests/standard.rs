//! T-TEMPLATE-01 and T-TEMPLATE-02: the steps of standard parts, and what they are called.

use allsmith_doc_model::*;
use allsmith_fasteners::{SIZES, StandardKind};
use allsmith_part_templates::{Template, TemplateError, standard};
use allsmith_sketch_solver::solve;

/// All parts of the table, those with a length in this one.
fn all(length: f64) -> impl Iterator<Item = Template> {
    StandardKind::ALL.into_iter().flat_map(move |kind| {
        let sizes = SIZES.iter().filter(move |size| kind.is_made_in(size));
        sizes.map(move |size| standard(kind, size.name, kind.has_length().then_some(length)).unwrap())
    })
}

fn part_of(template: &Template) -> Part {
    let Template { name, color, material, features } = template.clone();
    Part { color, material, features, ..Part::new(PartId::new(), name) }
}

fn sketches(features: &[Feature]) -> impl Iterator<Item = &Sketch> {
    features.iter().filter_map(|feature| match &feature.kind {
        FeatureKind::Sketch { sketch } => Some(sketch),
        _ => None,
    })
}

fn steps(kind: StandardKind, size: &str, length: Option<f64>) -> Vec<String> {
    let template = standard(kind, size, length).unwrap();
    let numbers = |sketch: &Sketch| {
        let numbers = sketch.constraints.iter().filter_map(|constraint| constraint.rule.number());
        numbers.map(|number| number.to_string()).collect::<Vec<_>>().join(" and ")
    };
    let told = template.features.iter().map(|feature| {
        let text = match &feature.kind {
            FeatureKind::Sketch { sketch } => match sketch.plane {
                PlaneRef::Xy { offset: 0.0 } => numbers(sketch),
                PlaneRef::Xy { offset } => format!("{} at {offset}", numbers(sketch)),
                _ => format!("{} beside the axis", numbers(sketch)),
            },
            FeatureKind::Extrude { distance, direction, operation, .. } => {
                let way = if *direction == ExtrudeDirection::Reverse { "down" } else { "up" };
                let result = match operation {
                    BodyOperation::NewBody => "",
                    BodyOperation::Join { .. } => ", joined",
                    _ => ", cut",
                };
                format!("{distance} {way}{result}")
            }
            FeatureKind::Revolve { angle, axis: AxisRef::Z, operation: BodyOperation::Join { .. }, .. } => {
                format!("{angle} around, joined")
            }
            other => format!("{other:?}"),
        };
        format!("{}: {text}", feature.name)
    });
    told.collect()
}

fn refused(kind: StandardKind, size: &str, length: Option<f64>) -> (&'static str, String) {
    let TemplateError { field, reason } = standard(kind, size, length).unwrap_err();
    (field, reason)
}

#[test]
fn t_template_01_every_part_in_every_size_consists_of_valid_steps() {
    let mut count = 0;
    for template in all(25.0) {
        let part = PartId::new();
        let mut project = apply(&Project::new("Parts"), &Command::AddPart { id: part, name: template.name.clone() })
            .unwrap_or_else(|error| panic!("{}: {error}", template.name));
        for feature in &template.features {
            let add = Command::AddFeature { part, feature: feature.clone(), after: None };
            project = apply(&project, &add).unwrap_or_else(|error| panic!("{}: {error}", template.name));
        }
        assert!(template.features.iter().all(|feature| !feature.name.is_empty()));
        count += 1;
    }
    assert_eq!(count, 4 * 9 + 6 + 8 + 6 + 6);
}

/// Otherwise a part would move while it is built, and dragging a point would spoil it.
#[test]
fn t_template_01_every_outline_is_held_where_it_is_drawn() {
    for template in all(25.0) {
        for sketch in sketches(&template.features) {
            let solved = solve(sketch, &[]).unwrap_or_else(|error| panic!("{}: {error}", template.name));
            assert_eq!(solved.under_constrained, [], "{}", template.name);
            for entity in &sketch.entities {
                match entity.geometry {
                    SketchGeometry::Point { at: [x, y] } => {
                        let [to_x, to_y] = solved.points[&entity.id];
                        assert!((x - to_x).hypot(y - to_y) < 1e-9, "{}", template.name);
                    }
                    SketchGeometry::Circle { radius, .. } => {
                        assert!((radius - solved.circle_radii[&entity.id]).abs() < 1e-9, "{}", template.name);
                    }
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn t_template_01_the_steps_have_the_numbers_of_the_table() {
    use StandardKind::*;
    let cap = steps(CapScrew, "M3", Some(10.0));
    assert_eq!(
        cap,
        [
            "Shank outline: 3",
            "Shank: 10 down",
            "Head outline: 5.68",
            "Head: 3 up, joined",
            "Socket outline: 2.5 at 3",
            "Socket: 1.3 down, cut",
        ]
    );
    assert_eq!(
        steps(ButtonHeadScrew, "M3", Some(8.0))[2..],
        [
            "Head outline: 2.85 and 1.3 and 1.65 beside the axis",
            "Head: 360 around, joined",
            "Socket outline: 2 at 1.65",
            "Socket: 1.04 down, cut",
        ]
    );
    // Its head is part of its length, and level with what it is screwed into.
    assert_eq!(
        steps(CountersunkScrew, "M3", Some(8.0)),
        [
            "Shank outline: 3",
            "Shank: 8 down",
            "Head outline: 3.36 and 1.5 and -1.86 beside the axis",
            "Head: 360 around, joined",
            "Socket outline: 2",
            "Socket: 1.1 down, cut",
        ]
    );
    assert_eq!(steps(HexagonScrew, "M5", Some(20.0))[2..], ["Head outline: 8", "Head: 3.74 up, joined"]);
    assert_eq!(steps(Nut, "M4", None), ["Nut outline: 7 and 4", "Nut: 3.2 up"]);
    assert_eq!(steps(Washer, "M4", None), ["Washer outline: 9 and 4.3", "Washer: 0.8 up"]);
    assert_eq!(steps(Insert, "M3", None), ["Insert outline: 4.6 and 3", "Insert: 5.7 down"]);
    assert_eq!(steps(Standoff, "M3", Some(12.0)), ["Standoff outline: 5.5 and 3", "Standoff: 12 up"]);
}

#[test]
fn t_template_01_lengths_are_above_nothing_and_at_most_a_metre() {
    for length in [0.0, -5.0, 1001.0, f64::NAN, f64::INFINITY] {
        let (field, reason) = refused(StandardKind::CapScrew, "M3", Some(length));
        assert_eq!((field, reason.as_str()), ("length", "has to be above 0 and at most 1000 mm"));
    }
    assert!(standard(StandardKind::CapScrew, "M3", Some(1000.0)).is_ok());

    let (field, reason) = refused(StandardKind::CountersunkScrew, "M3", Some(1.86));
    assert_eq!((field, reason.as_str()), ("length", "has to be above 1.86 mm, which its head alone has"));
    assert!(standard(StandardKind::CountersunkScrew, "M3", Some(2.0)).is_ok());
}

#[test]
fn t_template_01_a_length_belongs_to_screws_and_standoffs_only() {
    let (field, reason) = refused(StandardKind::HexagonScrew, "M3", None);
    assert_eq!((field, reason.as_str()), ("length", "is needed for a hexagon screw"));
    for (kind, what) in [(StandardKind::Nut, "a nut"), (StandardKind::Insert, "an insert")] {
        let (field, reason) = refused(kind, "M3", Some(5.0));
        assert_eq!(field, "length");
        assert_eq!(reason, format!("cannot be chosen, {what} has one length for each size"));
    }
}

#[test]
fn t_template_01_a_size_that_does_not_exist_is_refused_with_those_that_do() {
    let (field, reason) = refused(StandardKind::ButtonHeadScrew, "M2", Some(5.0));
    assert_eq!((field, reason.as_str()), ("size", "has to be one of M3, M4, M5, M6, M8, M10 for a button head screw"));
    let (_, reason) = refused(StandardKind::Insert, "M8", None);
    assert_eq!(reason, "has to be one of M2, M2.5, M3, M4, M5, M6 for an insert");
    for unknown in ["M7", "", "three"] {
        assert_eq!(refused(StandardKind::Nut, unknown, None).0, "size");
    }
    assert_eq!(standard(StandardKind::Nut, "m3", None).unwrap().name, "Nut M3 (ISO 4032)");
}

#[test]
fn t_template_02_a_part_is_named_after_its_norm_and_made_of_steel() {
    let names = |length| all(length).map(|template| template.name).collect::<Vec<_>>();
    let known = names(10.0);
    for name in [
        "Cap screw M3 × 10 (ISO 4762)",
        "Button head screw M4 × 10 (ISO 7380-1)",
        "Countersunk screw M2.5 × 10 (ISO 10642)",
        "Hexagon screw M10 × 10 (ISO 4017)",
        "Nut M1.6 (ISO 4032)",
        "Washer M8 (ISO 7089)",
        "Insert M3 × 5.7",
        "Standoff M6 × 10",
    ] {
        assert!(known.iter().any(|one| one == name), "{name} is not in {known:?}");
    }
    assert!(names(12.5).contains(&"Cap screw M3 × 12.5 (ISO 4762)".to_owned()));

    for template in all(10.0) {
        let material = template.material.as_ref().unwrap();
        let is_insert = template.name.starts_with("Insert");
        assert_eq!(material.name, if is_insert { "Brass" } else { "Steel" }, "{}", template.name);
        assert_eq!(template.color.is_some(), is_insert, "{}", template.name);
    }
}

#[test]
fn t_template_02_a_part_is_known_again_until_somebody_changes_it() {
    let screw = |length| standard(StandardKind::CapScrew, "M3", Some(length)).unwrap();
    let part = part_of(&screw(10.0));
    assert_ne!(screw(10.0).features, part.features, "ids are new each time");
    assert!(screw(10.0).is(&part));
    assert!(screw(10.0).is(&Part { left_out_of_export: true, ..part.clone() }));
    assert!(!screw(12.0).is(&part));

    let changed = |change: fn(&mut Part)| {
        let mut part = part.clone();
        change(&mut part);
        screw(10.0).is(&part)
    };
    assert!(!changed(|part| part.name = "Screw".to_owned()));
    assert!(!changed(|part| part.color = Some(Color([0, 0, 0]))));
    assert!(!changed(|part| part.material = None));
    assert!(!changed(|part| part.features[1].off = true));
    assert!(!changed(|part| {
        part.features.pop();
    }));
    assert!(!changed(|part| {
        let FeatureKind::Extrude { distance, .. } = &mut part.features[1].kind else { panic!("the shank is extruded") };
        *distance = 11.0;
    }));
    // The same steps, but the head now stands on the outline of the shank.
    assert!(!changed(|part| {
        let shank = part.features[0].id;
        let FeatureKind::Extrude { sketch, .. } = &mut part.features[3].kind else { panic!("the head is extruded") };
        *sketch = shank;
    }));
}
