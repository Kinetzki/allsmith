import type { Feature, Project, SketchConstraint, SketchEntity } from "../shared/contract";

/** Readable ids for tests and the browser demo. Real ones are random. */
export const id = (number: number): string => `00000000-0000-4000-8000-${String(number).padStart(12, "0")}`;

export const IDS = {
  bracket: id(1),
  pin: id(2),
  outline: id(10),
  plate: id(11),
  holeSketch: id(12),
  hole: id(13),
  rounding: id(14),
  pinOutline: id(20),
  pinBody: id(21),
  assembly: id(30),
  bracketInstance: id(31),
  pinInstance: id(32),
  joint: id(33),
  drawing: id(40),
  frontView: id(41),
  topView: id(42),
  widthDimension: id(43),
  lostDimension: id(44),
};

const point = (number: number, x: number, y: number): SketchEntity => ({
  id: id(number),
  construction: false,
  geometry: { type: "point", at: [x, y] },
});

const line = (number: number, start: number, end: number): SketchEntity => ({
  id: id(number),
  construction: false,
  geometry: { type: "line", start: id(start), end: id(end) },
});

/** Points `first` to `first + 3`, then the four lines between them. */
export function rectangle(first: number, width: number, height: number): SketchEntity[] {
  const [a, b, c, d] = [first, first + 1, first + 2, first + 3];
  return [
    point(a, 0, 0),
    point(b, width, 0),
    point(c, width, height),
    point(d, 0, height),
    line(first + 4, a, b),
    line(first + 5, b, c),
    line(first + 6, c, d),
    line(first + 7, d, a),
  ];
}

const constraints: SketchConstraint[] = [
  { id: id(110), rule: { type: "fixed", point: id(100), at: [0, 0] } },
  { id: id(111), rule: { type: "horizontal", line: id(104) } },
  { id: id(112), rule: { type: "horizontal", line: id(106) } },
  { id: id(113), rule: { type: "vertical", line: id(105) } },
  { id: id(114), rule: { type: "vertical", line: id(107) } },
  { id: id(115), rule: { type: "distance", a: id(100), b: id(101), value: 80 } },
];

const bracketSteps: Feature[] = [
  {
    id: IDS.outline,
    name: "Sketch 1",
    kind: { type: "sketch", sketch: { plane: { type: "xy", offset: 0 }, entities: rectangle(100, 80, 50), constraints } },
  },
  {
    id: IDS.plate,
    name: "Plate",
    kind: { type: "extrude", sketch: IDS.outline, distance: 12, direction: "normal", operation: { type: "new_body" } },
  },
  {
    id: IDS.holeSketch,
    name: "Sketch 2",
    kind: {
      type: "sketch",
      sketch: { plane: { type: "xy", offset: 12 }, entities: [point(120, 20, 25), point(121, 60, 25)], constraints: [] },
    },
  },
  {
    id: IDS.hole,
    name: "Hole 1",
    kind: {
      type: "hole",
      sketch: IDS.holeSketch,
      diameter: 10,
      depth: { type: "through" },
      style: { type: "simple" },
      thread: null,
      target: null,
    },
  },
];

export function sampleProject(): Project {
  return {
    name: "Bracket",
    units: "millimeters",
    numbers: [],
    parts: [
      { id: IDS.bracket, name: "Bracket plate", features: structuredClone(bracketSteps) },
      {
        id: IDS.pin,
        name: "Pin block",
        features: [
          {
            id: IDS.pinOutline,
            name: "Sketch 1",
            kind: {
              type: "sketch",
              sketch: { plane: { type: "xy", offset: 0 }, entities: rectangle(200, 14, 14), constraints: [] },
            },
          },
          {
            id: IDS.pinBody,
            name: "Extrude 1",
            kind: {
              type: "extrude",
              sketch: IDS.pinOutline,
              distance: 30,
              direction: "normal",
              operation: { type: "new_body" },
            },
          },
        ],
      },
    ],
    assemblies: [
      {
        id: IDS.assembly,
        name: "Bracket with pin",
        instances: [
          {
            id: IDS.bracketInstance,
            name: "Bracket plate 1",
            part: IDS.bracket,
            grounded: true,
            placement: { translation: [0, 0, 0], rotation: [0, 0, 0, 1] },
          },
          {
            id: IDS.pinInstance,
            name: "Pin block 1",
            part: IDS.pin,
            grounded: false,
            placement: { translation: [33, 18, 12], rotation: [0, 0, 0, 1] },
          },
        ],
        joints: [],
      },
    ],
    drawings: [
      {
        id: IDS.drawing,
        name: "Bracket plate",
        sheet: { width: 297, height: 210, scale: 1, projection: "first" },
        title_block: {
          title: "Bracket plate",
          number: "BR-001",
          revision: "A",
          author: "",
          date: "2026-01-15",
          material: "S235JR",
        },
        views: [
          {
            id: IDS.topView,
            name: "Top",
            position: [100, 130],
            kind: { type: "base", model: { type: "part", id: IDS.bracket }, direction: "top" },
          },
          {
            id: IDS.frontView,
            name: "Top, right",
            position: [200, 130],
            kind: { type: "projected", parent: IDS.topView, side: "right" },
          },
        ],
        dimensions: [
          {
            id: IDS.widthDimension,
            view: IDS.topView,
            kind: {
              type: "linear",
              a: { instance: null, shape: { kind: "edge", name: `${IDS.plate}/bottom/0`, neighbors: [] } },
              b: null,
            },
            text_at: [0, -36],
          },
          {
            id: IDS.lostDimension,
            view: IDS.topView,
            kind: {
              type: "diameter",
              edge: { instance: null, shape: { kind: "edge", name: `${IDS.rounding}/rim`, neighbors: [] } },
            },
            text_at: [52, 34],
          },
        ],
      },
    ],
    circuits: [],
    boards: [],
    symbols: [],
    footprints: [],
    simulation_models: [],
  };
}
