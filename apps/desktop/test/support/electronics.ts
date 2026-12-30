import { id } from "../../src/dev/sample";
import type {
  Board,
  Circuit,
  CircuitSymbol,
  Component,
  Footprint,
  LooseFootprint,
  Pad,
  Page,
  Pin,
  Placement,
  Project,
} from "../../src/shared/contract";

export const ITEMS = {
  circuit: id(500),
  mainPage: id(501),
  powerPage: id(502),
  r1: id(510),
  r2: id(511),
  r10: id(512),
  u1: id(513),
  resistorSymbol: id(520),
  groundSymbol: id(521),
  resistorFootprint: id(530),
  holeFootprint: id(531),
  wire: id(540),
  label: id(541),
  supply: id(542),
  note: id(543),
  board: id(550),
  hole: id(551),
  track: id(552),
  via: id(553),
  area: id(554),
  keepout: id(555),
  title: id(556),
  arrow: id(557),
  missing: id(599),
};

/** What the picture calls the texts of a unit such as `<id>:1`, or of a footprint such as `component:<id>`. */
export const captionsOf = (owner: string) => [`reference:${owner}`, `value:${owner}`];

export const CIRCUIT = { type: "circuit", id: ITEMS.circuit } as const;
export const BOARD = { type: "board", id: ITEMS.board } as const;

export const text = (x: number, y: number): CircuitSymbol["value_text"] => ({
  at: [x, y],
  angle: 0,
  style: { size: [1.27, 1.27], pen: 0.15, italic: false, horizontal: "center", vertical: "center" },
  hidden: false,
});

const everywhere = { on_board: true, in_bill: true, in_placement: true };

export const pin = (number: string, name: string, y: number): Pin => ({
  number,
  name,
  kind: "passive",
  shape: "line",
  at: [0, y],
  turn: y > 0 ? 270 : 90,
  length: 1.27,
  hidden: false,
});

export const symbol = (id: string, name: string, pins: Pin[], content: Partial<CircuitSymbol> = {}): CircuitSymbol => ({
  id,
  name,
  source: `Device:${name}`,
  kind: "part",
  prefix: "R",
  value: name,
  description: "",
  datasheet: "",
  footprint: null,
  presence: everywhere,
  pin_labels: { numbers: true, names: true, name_offset: 0.508 },
  reference_text: text(2, 1),
  value_text: text(2, -1),
  units: [{ name: "", pins, drawings: [], texts: [] }],
  ...content,
});

export const pad = (number: string, x: number, layers: string[]): Pad => ({
  number,
  kind: "surface",
  at: [x, 0],
  angle: 0,
  shape: { type: "rectangle", size: [0.8, 0.95] },
  offset: [0, 0],
  hole: null,
  layers,
  rules: {
    clearance: null,
    mask_margin: null,
    paste_margin: null,
    paste_ratio: null,
    area: null,
    spoke_width: null,
    spoke_gap: null,
  },
});

const line = (layer: string): Footprint["drawings"][number] => ({
  layer,
  shape: { type: "lines", points: [[0, 0], [1, 0]] },
  width: 0.12,
  filled: false,
});

/** A footprint with something on each of these layers. */
export const footprint = (id: string, name: string, pads: Pad[], layers: string[]): Footprint => ({
  id,
  name,
  source: `Library:${name}`,
  description: "",
  mount: "surface",
  presence: everywhere,
  height: null,
  models: [],
  reference_text: { layer: "F.SilkS", text: "${REFERENCE}", place: text(0, 1.5) },
  value_text: { layer: "F.Fab", text: "${VALUE}", place: text(0, -1.5) },
  pads,
  drawings: layers.map(line),
  texts: [],
  keepouts: [],
  net_ties: [],
});

export const page = (id: string, name: string, content: Partial<Page> = {}): Page => ({
  id,
  name,
  size: [297, 210],
  wires: [],
  labels: [],
  supplies: [],
  texts: [],
  ...content,
});

export const onPage = (page: string, x: number, y: number, unit = 1): Component["units"][number] => ({
  unit,
  page,
  at: [x, y],
  turn: 0,
  mirrored: false,
  reference_text: null,
  value_text: null,
});

export const component = (id: string, reference: string, content: Partial<Component> = {}): Component => ({
  id,
  reference,
  value: "10k",
  symbol: ITEMS.resistorSymbol,
  footprint: ITEMS.resistorFootprint,
  units: [],
  pins: {},
  fitted: true,
  presence: everywhere,
  fields: {},
  simulation: null,
  ...content,
});

export const circuit = (id: string, name: string, content: Partial<Circuit> = {}): Circuit => ({
  id,
  name,
  pages: [],
  components: [],
  accepted: [],
  test_setups: [],
  ...content,
});

export const placement = (component: string, x: number, y: number, content: Partial<Placement> = {}): Placement => ({
  component,
  at: [x, y],
  angle: 0,
  side: "front",
  locked: false,
  reference_text: null,
  value_text: null,
  ...content,
});

const netClass = { clearance: 0.2, track_width: 0.25, via_diameter: 0.6, via_hole: 0.3 };

export const board = (id: string, name: string, content: Partial<Board> = {}): Board => ({
  id,
  name,
  circuit: null,
  outline: { type: "none" },
  thickness: 1.6,
  copper_layers: 2,
  rules: {
    minimum: {
      clearance: 0,
      track_width: 0.2,
      via_diameter: 0.5,
      hole: 0.3,
      ring: 0.1,
      copper_to_edge: 0.5,
      copper_to_hole: 0.25,
      hole_to_hole: 0.25,
      spokes: 2,
    },
    default: netClass,
    classes: [],
  },
  openings: { mask_margin: 0, paste_margin: 0, paste_ratio: 0, covers_vias: [true, true] },
  placements: [],
  loose: [],
  tracks: [],
  vias: [],
  areas: [],
  texts: [],
  drawings: [],
  accepted: [],
  ...content,
});

export const loose = (id: string, reference: string, content: Partial<LooseFootprint> = {}): LooseFootprint => ({
  id,
  reference,
  value: "",
  footprint: ITEMS.holeFootprint,
  at: [3, 4],
  angle: 0,
  side: "front",
  locked: false,
  fitted: true,
  presence: everywhere,
  pads: {},
  reference_text: null,
  value_text: null,
  ...content,
});

const blinker = (): Circuit =>
  circuit(ITEMS.circuit, "Blinker", {
    pages: [
      page(ITEMS.mainPage, "Main", {
        wires: [{ id: ITEMS.wire, from: [50, 80], to: [62.7, 80] }],
        labels: [{ id: ITEMS.label, net: "LED", at: [50, 80], turn: 0 }],
        supplies: [{ id: ITEMS.supply, symbol: ITEMS.groundSymbol, net: "GND", at: [100, 90], turn: 0, mirrored: false }],
        texts: [{ id: ITEMS.note, text: "Blinks once a second", place: text(20, 20) }],
      }),
      page(ITEMS.powerPage, "Power"),
    ],
    components: [
      component(ITEMS.r10, "R10", { value: "1k", units: [onPage(ITEMS.powerPage, 50, 60)] }),
      component(ITEMS.r2, "R2", { value: "330", footprint: null, fitted: false, units: [onPage(ITEMS.mainPage, 130, 100)] }),
      component(ITEMS.r1, "R1", {
        units: [onPage(ITEMS.mainPage, 100, 100)],
        pins: { "1": { type: "net", net: "LED", length: 2.54 }, "2": { type: "unused" } },
      }),
    ],
  });

const blinkerBoard = (): Board =>
  board(ITEMS.board, "Blinker board", {
    circuit: ITEMS.circuit,
    outline: { type: "own", shapes: [{ type: "rectangle", from: [0, 0], to: [50, 30] }] },
    placements: [placement(ITEMS.r1, 12.7, 25.4, { angle: 90, side: "back", locked: true })],
    loose: [loose(ITEMS.hole, "H1", { value: "M3" })],
    tracks: [{ id: ITEMS.track, net: "LED", layer: "F.Cu", width: 0.25, from: [10, 10], to: [13, 14] }],
    vias: [{ id: ITEMS.via, net: null, at: [20, 10], diameter: 0.8, hole: 0.4, from: "F.Cu", to: "B.Cu", rings: "all" }],
    texts: [{ id: ITEMS.title, text: { layer: "F.SilkS", text: "Blinker 1.0", place: text(25, 28) } }],
    drawings: [{ id: ITEMS.arrow, drawing: { ...line("Dwgs.User"), shape: { type: "circle", center: [5, 5], radius: 2 } }, net: null }],
  });

/** A circuit on two pages with its board, and what both use. */
export const electronics = (): Pick<Project, "circuits" | "boards" | "symbols" | "footprints"> => ({
  circuits: [blinker()],
  boards: [blinkerBoard()],
  symbols: [
    symbol(ITEMS.resistorSymbol, "Resistor", [pin("1", "", 3.81), pin("2", "", -3.81)]),
    symbol(ITEMS.groundSymbol, "GND", [{ ...pin("1", "GND", 0), kind: "power_input" }], { kind: "supply", prefix: "#PWR" }),
  ],
  footprints: [
    footprint(
      ITEMS.resistorFootprint,
      "R_0603",
      [pad("1", -0.8, ["F.Cu", "F.Mask", "F.Paste"]), pad("2", 0.8, ["F.Cu", "F.Mask", "F.Paste"])],
      ["F.SilkS", "F.CrtYd", "F.Fab"],
    ),
    footprint(ITEMS.holeFootprint, "MountingHole", [{ ...pad("", 0, ["*.Cu", "*.Mask"]), kind: "hole", hole: [3.2, 3.2] }], [
      "F.CrtYd",
    ]),
  ],
});
