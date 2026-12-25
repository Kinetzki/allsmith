import type {
  CircuitSymbol,
  Footprint,
  LibraryEntry,
  LibraryItem,
  LibraryRef,
  Pad,
  PartKind,
  Pin,
  PinKind,
  Presence,
  Project,
  Query,
  SearchPage,
  Shape,
  SymbolUnit,
  TextPlace,
} from "../shared/contract";
import { newId } from "../shared/model/ids";
import { isOwn } from "../shared/model/libraryNames";
import { refusal } from "./refusal";

const PER_PAGE = 50;
const EVERYWHERE: Presence = { on_board: true, in_bill: true, in_placement: true };

const text = (x: number, y: number, size = 1.27): TextPlace => ({
  at: [x, y],
  angle: 0,
  style: { size: [size, size], pen: size / 8, italic: false, horizontal: "left", vertical: "center" },
  hidden: false,
});

export const pin = (number: string, name: string, kind: PinKind, at: Pin["at"], turn: Pin["turn"], length = 2.54): Pin => ({
  number, name, kind, shape: "line", at, turn, length, hidden: false,
});

export const unit = (pins: Pin[], ...shapes: Shape[]): SymbolUnit => ({
  name: "",
  pins,
  drawings: shapes.map((shape) => ({ shape, width: 0.254, fill: "none" })),
  texts: [],
});

export const symbol = (source: string, description: string, units: SymbolUnit[], content: Partial<CircuitSymbol> = {}): CircuitSymbol => ({
  id: "",
  name: source.slice(source.indexOf(":") + 1),
  source,
  kind: "part",
  prefix: "U",
  value: source.slice(source.indexOf(":") + 1),
  description,
  datasheet: "",
  footprint: null,
  presence: EVERYWHERE,
  pin_labels: { numbers: true, names: true, name_offset: 0.508 },
  reference_text: text(2.54, 1.27),
  value_text: text(2.54, -1.27),
  units,
  ...content,
});

const twoPins = (length = 2.54): Pin[] => [
  pin("1", "", "passive", [0, 3.81], 270, length),
  pin("2", "", "passive", [0, -3.81], 90, length),
];

const supply = (name: string, description: string, isGround: boolean): CircuitSymbol =>
  symbol(
    `power:${name}`,
    description,
    [
      unit(
        [pin("1", name, "power_input", [0, 0], isGround ? 270 : 90, 0)],
        isGround
          ? { type: "lines", points: [[0, 0], [0, -1.27], [1.27, -1.27], [0, -2.54], [-1.27, -1.27], [0, -1.27]] }
          : { type: "lines", points: [[0, 0], [0, 2.54], [-0.762, 1.27], [0, 2.54], [0.762, 1.27]] },
      ),
    ],
    { kind: "supply", prefix: "#PWR", value_text: text(-2, isGround ? -3.8 : 3.8) },
  );

const amplifier = (output: string, inverting: string, other: string): SymbolUnit =>
  unit(
    [
      pin(output, "", "output", [7.62, 0], 180),
      pin(inverting, "-", "input", [-7.62, -2.54], 0),
      pin(other, "+", "input", [-7.62, 2.54], 0),
    ],
    { type: "polygon", points: [[-5.08, 5.08], [5.08, 0], [-5.08, -5.08]] },
  );

/** Enough of them to need several pages of results. */
const connector = (count: number): CircuitSymbol => {
  const top = Math.floor((count - 1) / 2) * 2.54;
  const pins = Array.from({ length: count }, (_, index) =>
    pin(String(index + 1), `Pin_${index + 1}`, "passive", [-5.08, top - index * 2.54], 0, 3.81),
  );
  const [upper, lower] = [top + 1.27, top - (count - 1) * 2.54 - 1.27];
  const name = `Conn_01x${String(count).padStart(2, "0")}`;
  return symbol(
    `Connector_Generic:${name}`,
    `Generic connector, single row, 01x${String(count).padStart(2, "0")}`,
    [unit(pins, { type: "rectangle", from: [-1.27, lower], to: [1.27, upper] })],
    { prefix: "J" },
  );
};

const SYMBOLS: CircuitSymbol[] = [
  symbol("Device:R", "Resistor", [unit(twoPins(1.27), { type: "rectangle", from: [-1.016, -2.54], to: [1.016, 2.54] })], {
    prefix: "R",
    footprint: "Resistor_SMD:R_0603_1608Metric",
  }),
  symbol(
    "Device:C",
    "Unpolarized capacitor",
    [
      unit(
        twoPins(2.794),
        { type: "lines", points: [[-2.032, 0.762], [2.032, 0.762]] },
        { type: "lines", points: [[-2.032, -0.762], [2.032, -0.762]] },
      ),
    ],
    { prefix: "C", footprint: "Capacitor_SMD:C_0603_1608Metric" },
  ),
  symbol(
    "Amplifier_Operational:LM358",
    "Low-power dual operational amplifiers",
    [
      amplifier("1", "2", "3"),
      amplifier("7", "6", "5"),
      unit([pin("4", "V-", "power_input", [-2.54, -7.62], 90, 3.81), pin("8", "V+", "power_input", [-2.54, 7.62], 270, 3.81)]),
    ],
    { footprint: "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm" },
  ),
  supply("GND", 'Power symbol creates a global label with name "GND", ground', true),
  supply("+5V", 'Power symbol creates a global label with name "+5V"', false),
  supply("+3V3", 'Power symbol creates a global label with name "+3V3"', false),
  supply("VCC", 'Power symbol creates a global label with name "VCC"', false),
  supply("+12V", 'Power symbol creates a global label with name "+12V"', false),
  ...Array.from({ length: 60 }, (_, index) => connector(index + 1)),
];

export const pad = (number: string, x: number, y: number, size: [number, number]): Pad => ({
  number,
  kind: "surface",
  at: [x, y],
  angle: 0,
  shape: { type: "rectangle", size },
  offset: [0, 0],
  hole: null,
  layers: ["F.Cu", "F.Mask", "F.Paste"],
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

/** Only a hole, without a number and without copper. */
const holeOf = (diameter: number): Pad => ({
  ...pad("", 0, 0, [diameter, diameter]),
  kind: "hole",
  shape: { type: "circle", diameter },
  hole: [diameter, diameter],
  layers: ["*.Cu", "*.Mask"],
});

export const footprint = (source: string, description: string, pads: Pad[]): Footprint => ({
  id: "",
  name: source.slice(source.indexOf(":") + 1),
  source,
  description,
  mount: "surface",
  presence: EVERYWHERE,
  height: null,
  models: [],
  reference_text: { layer: "F.SilkS", text: "${REFERENCE}", place: text(0, 2, 1) },
  value_text: { layer: "F.Fab", text: "${VALUE}", place: text(0, -2, 1) },
  pads,
  drawings: [],
  texts: [],
  keepouts: [],
  net_ties: [],
});

const twoPads = (x: number, size: [number, number]) => [pad("1", -x, 0, size), pad("2", x, 0, size)];

const FOOTPRINTS: Footprint[] = [
  footprint("Resistor_SMD:R_0402_1005Metric", "Resistor SMD 0402 (1005 Metric)", twoPads(0.51, [0.54, 0.64])),
  footprint("Resistor_SMD:R_0603_1608Metric", "Resistor SMD 0603 (1608 Metric)", twoPads(0.825, [0.8, 0.95])),
  footprint("Resistor_SMD:R_0805_2012Metric", "Resistor SMD 0805 (2012 Metric)", twoPads(0.9125, [1.025, 1.4])),
  footprint("Capacitor_SMD:C_0603_1608Metric", "Capacitor SMD 0603 (1608 Metric)", twoPads(0.775, [0.9, 0.95])),
  footprint(
    "Package_SO:SOIC-8_3.9x4.9mm_P1.27mm",
    "SOIC, 8 Pin",
    Array.from({ length: 8 }, (_, index) =>
      index < 4
        ? pad(String(index + 1), -2.475, 1.905 - index * 1.27, [1.95, 0.6])
        : pad(String(index + 1), 2.475, -1.905 + (index - 4) * 1.27, [1.95, 0.6]),
    ),
  ),
  footprint("MountingHole:MountingHole_3.2mm_M3", "Mounting hole 3.2 mm, M3", [holeOf(3.2)]),
];

const symbolItem = (symbol: CircuitSymbol): LibraryItem => ({ type: "symbol", symbol });
const footprintItem = (footprint: Footprint): LibraryItem => ({ type: "footprint", footprint });

/** The user's own library, as the stand-in backend that was made last has it. */
let own: LibraryItem[] = [];
export const lookAlso = (parts: LibraryItem[]): void => void (own = parts);

export const sourceOf = (item: LibraryItem): LibraryRef =>
  (item.type === "symbol" ? item.symbol : item.footprint).source ?? "";

const inLibrary = (kind: PartKind): LibraryItem[] => [
  ...own.filter(({ type }) => type === kind),
  ...(kind === "symbol" ? SYMBOLS.map(symbolItem) : FOOTPRINTS.map(footprintItem)),
];

const inProject = ({ symbols, footprints }: Project, kind: PartKind): LibraryItem[] =>
  (kind === "symbol" ? symbols.map(symbolItem) : footprints.map(footprintItem)).filter((item) => isOwn(sourceOf(item)));

/** Own parts that only the project has come first, as in the app. */
export function searchLibrary({ kind, text, page }: Query, project?: Project): SearchPage {
  const words = text.toLowerCase().split(/\s+/);
  const library = inLibrary(kind);
  const isKnown = (item: LibraryItem) => library.some((known) => sourceOf(known) === sourceOf(item));
  const onlyHere = project ? inProject(project, kind).filter((item) => !isKnown(item)) : [];
  const found = [...onlyHere, ...library]
    .map(entryOf)
    .filter(({ name, description }) => words.every((word) => `${name} ${description}`.toLowerCase().includes(word)));
  return { entries: found.slice(page * PER_PAGE, (page + 1) * PER_PAGE), total: found.length };
}

function entryOf(item: LibraryItem): LibraryEntry {
  const [part, numbered] =
    item.type === "symbol"
      ? [item.symbol, item.symbol.units.flatMap(({ pins }) => pins)]
      : [item.footprint, item.footprint.pads];
  const numbers = new Set(numbered.map(({ number }) => number).filter(Boolean));
  return { name: sourceOf(item), description: part.description, pins: numbers.size };
}

/** The project's copy of an own part counts, because it can have been corrected there. */
export function libraryItem(kind: PartKind, name: string, project?: Project): LibraryItem {
  const all = [...(project ? inProject(project, kind) : []), ...inLibrary(kind)];
  const item = all.find((one) => sourceOf(one) === name);
  if (!item) throw refusal("NOT_FOUND", `the library has no ${name}`);
  return item;
}

/** The project's own copy, which is made when a symbol is used for the first time. */
export function symbolFrom({ symbols }: Project, name: string): CircuitSymbol {
  const known = symbols.find(({ source }) => source === name);
  if (known) return known;
  const { symbol } = libraryItem("symbol", name) as Extract<LibraryItem, { type: "symbol" }>;
  const copy = { ...structuredClone(symbol), id: newId() };
  symbols.push(copy);
  return copy;
}

export function footprintFrom({ footprints }: Project, name: string): Footprint {
  const known = footprints.find(({ source }) => source === name);
  if (known) return known;
  const { footprint } = libraryItem("footprint", name) as Extract<LibraryItem, { type: "footprint" }>;
  const copy = { ...structuredClone(footprint), id: newId() };
  footprints.push(copy);
  return copy;
}
