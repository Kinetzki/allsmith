//! A project that uses every feature kind, entity, constraint, joint and view type.
#![allow(dead_code)]

use std::sync::Arc;

use allsmith_doc_model::*;
use allsmith_electronics_model::{
    ComponentSimulation,
    testing::{
        every_board_item, every_circuit_item,
        simulating::{every_test_setup, model_from_file, models_from_values},
    },
};
use uuid::Uuid;

pub fn feature_id(number: u128) -> FeatureId {
    FeatureId(Uuid::from_u128(number))
}

pub fn entity_id(number: u128) -> EntityId {
    EntityId(Uuid::from_u128(number))
}

pub const PART: PartId = PartId(Uuid::from_u128(0x1000));
pub const ASSEMBLY: AssemblyId = AssemblyId(Uuid::from_u128(0x2000));
pub const DRAWING: DrawingId = DrawingId(Uuid::from_u128(0x3000));
pub const SKETCH: u128 = 1;
pub const EXTRUDE: u128 = 3;
pub const FILLET: u128 = 7;
pub const IMPORTED: u128 = 15;
pub const LINE_A: u128 = 21;

pub fn shape(kind: ShapeKind, feature: u128, rest: &str) -> ShapeRef {
    ShapeRef { kind, name: format!("{}/{rest}", feature_id(feature)), neighbors: vec![] }
}

pub fn face(feature: u128) -> ShapeRef {
    shape(ShapeKind::Face, feature, "cap/end")
}

pub fn edge(feature: u128) -> ShapeRef {
    shape(ShapeKind::Edge, feature, &format!("cap/end|{}/side/0", feature_id(feature)))
}

pub fn body(feature: u128) -> BodyId {
    BodyId { feature: feature_id(feature), index: 0 }
}

pub fn feature(id: u128, name: &str, kind: FeatureKind) -> Feature {
    Feature { id: feature_id(id), name: name.into(), ..Feature::new(kind) }
}

fn entity(id: u128, geometry: SketchGeometry) -> SketchEntity {
    SketchEntity { id: entity_id(id), ..SketchEntity::new(geometry) }
}

/// Points 11 to 14, lines 21 and 22, arc 23 and circle 24, with one constraint of every type.
pub fn sketch() -> Sketch {
    use ConstraintRule::*;
    let point = |id, x, y| entity(id, SketchGeometry::Point { at: [x, y] });
    let e = entity_id;
    let rules = vec![
        Coincident { a: e(11), b: e(14) },
        PointOn { point: e(13), curve: e(24) },
        Horizontal { line: e(21) },
        Vertical { line: e(22) },
        Parallel { a: e(21), b: e(22) },
        Perpendicular { a: e(21), b: e(22) },
        Tangent { a: e(21), b: e(23) },
        Equal { a: e(23), b: e(24) },
        Distance { a: e(11), b: e(21), value: 12.5 },
        HorizontalDistance { a: e(11), b: e(12), value: -3.25 },
        VerticalDistance { a: e(11), b: e(12), value: 0.0 },
        Radius { curve: e(24), value: 4.0 },
        Angle { a: e(21), b: e(22), degrees: -45.0 },
        Midpoint { point: e(13), line: e(21) },
        Symmetric { a: e(11), b: e(12), line: e(22) },
        Fixed { point: e(11), at: [0.1, 0.2] },
    ];
    Sketch {
        plane: PlaneRef::Xy { offset: 0.1 },
        entities: vec![
            point(11, 0.1, 0.2),
            point(12, 1.0 / 3.0, 1e-7),
            point(13, 123_456.789_012_345_68, -5.5),
            point(14, 0.1 + 0.2, 7.0),
            entity(LINE_A, SketchGeometry::Line { start: e(11), end: e(12) }),
            entity(22, SketchGeometry::Line { start: e(12), end: e(13) }),
            entity(23, SketchGeometry::Arc { center: e(11), start: e(12), end: e(13) }),
            entity(24, SketchGeometry::Circle { center: e(14), radius: 2.5 }),
        ],
        constraints: rules
            .into_iter()
            .zip(0x100..)
            .map(|(rule, id)| SketchConstraint { id: ConstraintId(Uuid::from_u128(id)), rule, formula: None })
            .collect(),
    }
}

pub fn extrude(distance: f64) -> FeatureKind {
    FeatureKind::Extrude {
        sketch: feature_id(SKETCH),
        distance,
        direction: ExtrudeDirection::Symmetric,
        until: None,
        other_side: None,
        operation: BodyOperation::NewBody,
    }
}

pub fn every_feature() -> Vec<Feature> {
    let s = feature_id;
    vec![
        feature(SKETCH, "Skizze Ü 図面 🛠", FeatureKind::Sketch { sketch: sketch() }),
        feature(2, "Path", FeatureKind::Sketch { sketch: Sketch { plane: PlaneRef::Yz { offset: 0.0 }, ..sketch() } }),
        feature(EXTRUDE, "Extrude", extrude(10.5)),
        feature(
            4,
            "Revolve",
            FeatureKind::Revolve {
                sketch: s(1),
                axis: AxisRef::SketchLine { sketch: s(1), line: entity_id(LINE_A) },
                angle: 360.0,
                operation: BodyOperation::NewBody,
            },
        ),
        feature(
            5,
            "Sweep",
            FeatureKind::Sweep { profile: s(1), path: s(2), operation: BodyOperation::Join { target: Some(body(3)) } },
        ),
        feature(
            6,
            "Loft",
            FeatureKind::Loft {
                profiles: vec![s(1), s(2)],
                ruled: true,
                operation: BodyOperation::Cut { target: None },
            },
        ),
        feature(FILLET, "Fillet", FeatureKind::Fillet { edges: vec![edge(3)], radius: 1.5 }),
        feature(8, "Chamfer", FeatureKind::Chamfer { edges: vec![edge(4)], distance: 0.5, second: None }),
        feature(9, "Shell", FeatureKind::Shell { openings: vec![face(3)], thickness: 2.0, outward: false }),
        feature(
            10,
            "Hole",
            FeatureKind::Hole {
                sketch: s(2),
                diameter: 6.0,
                depth: HoleDepth::Blind { depth: 20.0 },
                style: HoleStyle::Counterbore { diameter: 10.0, depth: 5.0 },
                thread: Some("M6x1".into()),
                target: Some(body(3)),
            },
        ),
        feature(
            11,
            "Row",
            FeatureKind::LinearPattern {
                source: vec![s(10)],
                axis: AxisRef::Edge { edge: edge(3) },
                spacing: 5.0,
                count: 4,
                second: None,
            },
        ),
        feature(
            12,
            "Ring",
            FeatureKind::CircularPattern { source: vec![s(3)], axis: AxisRef::Z, angle: 270.0, count: 1000 },
        ),
        feature(13, "Mirror", FeatureKind::Mirror { source: vec![s(3)], plane: PlaneRef::on(face(3)) }),
        feature(
            14,
            "Boolean",
            FeatureKind::Boolean { target: body(3), tools: vec![body(4), body(12)], operation: BooleanOperation::Cut },
        ),
        feature(
            IMPORTED,
            "Import",
            FeatureKind::Imported { file: "ab12.step".into(), source_name: "Motor \"A\".STEP".into() },
        ),
        feature(
            16,
            "Grid",
            FeatureKind::LinearPattern {
                source: vec![s(10), s(3)],
                axis: AxisRef::X,
                spacing: 5.0,
                count: 4,
                second: Some(SecondRow { axis: AxisRef::Edge { edge: edge(3) }, spacing: 2.5, count: 3 }),
            },
        ),
        feature(
            17,
            "Move",
            FeatureKind::MoveBodies {
                bodies: vec![body(3), body(16)],
                motion: BodyMotion::Turn { axis: AxisRef::Edge { edge: edge(4) }, angle: -30.0 },
                copies: 2,
            },
        ),
        feature(
            18,
            "Split",
            FeatureKind::SplitBody { body: body(17), plane: PlaneRef::on(face(3)), keep: KeptHalves::Front },
        ),
        feature(
            19,
            "Text",
            FeatureKind::Text {
                plane: PlaneRef::on(face(3)),
                text: "Ø8 % \"東\"".into(),
                height: 5.0,
                depth: 0.4,
                x: -1.5,
                y: 2.5,
                align: TextAlign::Center,
                angle: 90.0,
                reverse: true,
                operation: BodyOperation::Cut { target: Some(body(3)) },
            },
        ),
        feature(
            20,
            "Thread",
            FeatureKind::Thread {
                face: shape(ShapeKind::Face, 4, "side/1"),
                pitch: 1.25,
                length: Some(12.0),
                from_end: true,
                left_handed: true,
                play: 0.1,
            },
        ),
    ]
}

/// Also holds a circuit and a board with every kind of item, and what simulates them. Their ids differ in every project
/// that this makes.
pub fn electronic_project() -> Project {
    let mut sample = every_circuit_item();
    sample.simulation_models = models_from_values().into_iter().map(Arc::new).collect();
    let lines = [".subckt part A K", "r1 A K 100", ".ends"];
    sample.simulation_models.push(model_from_file("<b>\"'; .end \\ 東京", &["A", "K"], &lines).into());
    let copies = vec![[("1", "1"), ("2", "2")].map(|(pin, number)| (pin.to_owned(), number.to_owned())).into()];
    let of_file = ComponentSimulation::given(sample.simulation_models[9].id, copies);
    for (component, simulation) in sample.circuit.components.iter_mut().zip([of_file, ComponentSimulation::LeftOut]) {
        Arc::make_mut(component).simulation = Some(simulation);
    }
    sample.circuit.test_setups = every_test_setup().into_iter().map(Arc::new).collect();
    Project {
        circuits: vec![Arc::new(sample.circuit.clone())],
        boards: vec![Arc::new(every_board_item(&sample))],
        symbols: sample.symbols,
        footprints: sample.footprints,
        simulation_models: sample.simulation_models,
        ..full_project()
    }
}

/// Without circuits and boards.
pub fn full_project() -> Project {
    let id = |number| InstanceId(Uuid::from_u128(number));
    let instance = |number, name: &str, grounded| Instance {
        id: id(number),
        name: name.into(),
        member: Member::Part(PART),
        grounded,
        placement: Transform { translation: [1.0, 2.0, 3.0], rotation: [0.0, 0.6, 0.0, 0.8] },
    };
    let motions = [
        JointMotion::Rigid,
        JointMotion::Revolute { angle: 725.5 },
        JointMotion::Slider { distance: -4.0 },
        JointMotion::Cylindrical { angle: 1.0, distance: 2.0 },
        JointMotion::Planar { x: 1.0, y: 2.0, angle: 3.0 },
    ];
    let joints = motions.into_iter().zip(1..).map(|(motion, number)| Joint {
        id: JointId(Uuid::from_u128(0x2200 + number)),
        name: format!("Joint {number}"),
        parent: JointFrame { instance: id(0x2101), at: FrameRef::Origin },
        child: JointFrame { instance: id(0x2101 + number), at: FrameRef::Shape { shape: face(3) } },
        flip: true,
        motion,
    });
    let view =
        |number, kind| DrawingView { id: ViewId(Uuid::from_u128(number)), ..DrawingView::new(kind, [100.0, 120.0]) };
    let base = |model, direction| ViewKind::Base { model, direction, exploded: 0.0 };
    let on = |shape, instance| DimensionTarget { instance, shape };
    let dimension = |number, view, kind| Dimension {
        id: DimensionId(Uuid::from_u128(number)),
        ..Dimension::new(ViewId(Uuid::from_u128(view)), kind, [5.0, -5.0])
    };
    Project {
        circuits: Vec::new(),
        boards: Vec::new(),
        symbols: Vec::new(),
        footprints: Vec::new(),
        simulation_models: Vec::new(),
        name: "Getriebe – 変速機".into(),
        units: DisplayUnits::Inches,
        numbers: Vec::new(),
        parts: vec![Part { features: every_feature(), ..Part::new(PART, "Gehäuse") }],
        assemblies: vec![Assembly {
            id: ASSEMBLY,
            name: "Main".into(),
            instances: (0..6).map(|n| instance(0x2101 + n, &format!("Copy {n}"), n == 0)).collect(),
            joints: joints.collect(),
        }],
        drawings: vec![Drawing {
            id: DRAWING,
            name: "Sheet".into(),
            sheet: Sheet { scale: 0.5, projection: ProjectionAngle::Third, ..Sheet::default() },
            title_block: TitleBlock { title: "A (b) \\ \"c\"\nd".into(), ..TitleBlock::default() },
            views: vec![
                view(0x3101, base(ModelRef::Part(PART), ViewDirection::Front)),
                view(0x3102, base(ModelRef::Assembly(ASSEMBLY), ViewDirection::Top)),
                view(0x3103, ViewKind::Projected { parent: ViewId(Uuid::from_u128(0x3101)), side: ViewSide::Left }),
                view(
                    0x3104,
                    ViewKind::Section {
                        parent: ViewId(Uuid::from_u128(0x3103)),
                        origin: [0.0; 3],
                        normal: [0.0, 1.0, 1.0],
                    },
                ),
            ],
            dimensions: vec![
                dimension(0x3201, 0x3101, DimensionKind::Linear { a: on(edge(3), None), b: None }),
                dimension(0x3202, 0x3104, DimensionKind::Linear { a: on(face(3), None), b: Some(on(edge(3), None)) }),
                dimension(0x3203, 0x3102, DimensionKind::Radial { edge: on(edge(3), Some(id(0x2101))) }),
                dimension(0x3204, 0x3101, DimensionKind::Diameter { edge: on(edge(4), None) }),
                dimension(0x3205, 0x3101, DimensionKind::Angle { a: on(face(3), None), b: on(face(4), None) }),
            ],
            notes: vec![],
            parts_list: false,
        }],
    }
}
