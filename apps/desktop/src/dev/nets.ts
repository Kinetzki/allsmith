import type {
  Circuit,
  CircuitSymbol,
  NetClass,
  Page,
  Point,
  Project,
  Rules,
  SceneRequest,
  Supply,
  Wire,
} from "../shared/contract";
import { find } from "./lists";
import { refusal } from "./refusal";

interface PlacedPin {
  component: string;
  number: string;
  at: Point;
}

/** Closer than a nanometre is the same place. */
const SAME = 1e-6;

/** How something stands on a page or board: turned first, then mirrored left to right. */
interface Stand {
  at: Point;
  /** In degrees. */
  turn: number;
  mirrored: boolean;
}

/** Where a place of something lies on the page or board that it stands on. */
export function placed({ at, turn, mirrored }: Stand, [x, y]: Point): Point {
  const [cos, sin] = [Math.cos((turn * Math.PI) / 180), Math.sin((turn * Math.PI) / 180)];
  const across = x * cos - y * sin;
  return [rounded(at[0] + (mirrored ? -across : across)), rounded(at[1] + x * sin + y * cos)];
}

export const rounded = (mm: number): number => Number(mm.toFixed(6));

export const classOf = ({ classes, default: values }: Rules, net: string | null): NetClass =>
  classes.find(({ nets }) => net !== null && nets.includes(net))?.class ?? values;

/** Where the pin of a supply symbol ends. */
export const pinOf = (project: Project, supply: Supply): Point =>
  placed(supply, symbolOf(project, supply.symbol)?.units[0]?.pins[0]?.at ?? [0, 0]);

/** The names that meet at some places of a page, by wires or directly. */
export function namesAt(project: Project, circuit: Circuit, page: Page, places: Point[]): string[] {
  const reached: Wire[] = [];
  const isReached = (place: Point) =>
    places.some((start) => isSame(start, place)) || reached.some((wire) => liesOn(place, wire));
  let left = page.wires;
  for (let size = -1; size !== left.length; ) {
    size = left.length;
    reached.push(...left.filter((wire) => touches(wire, reached, places)));
    left = left.filter((wire) => !reached.includes(wire));
  }
  const names = [
    ...page.labels.flatMap(({ at, net }) => (isReached(at) ? net : [])),
    ...page.supplies.flatMap((supply) => (isReached(pinOf(project, supply)) ? supply.net : [])),
    ...pinsOn(project, circuit, page).flatMap(({ component, number, at }) => {
      const use = circuit.components.find(({ id }) => id === component)?.pins[number];
      return use?.type === "net" && isReached(at) ? use.net : [];
    }),
  ];
  return [...new Set(names)];
}

/** Refuses two names that meet at one of these places. */
export function checkNames(project: Project, circuit: Circuit, page: Page | undefined, places: Point[]): void {
  const [first, second] = page ? namesAt(project, circuit, page, places) : [];
  if (first !== undefined && second !== undefined) throw wouldJoin(first, second);
}

export function renameNet(circuit: Circuit, { from, to, joins }: { from: string; to: string; joins: boolean }): void {
  const names = [
    ...circuit.components.flatMap(({ pins }) => Object.values(pins).flatMap((use) => (use.type === "net" ? use : []))),
    ...circuit.pages.flatMap(({ labels, supplies }) => [...labels, ...supplies]),
  ];
  if (!names.some(({ net }) => net === from)) throw refusal("NOT_FOUND", `net ${from} does not exist`);
  if (!joins && names.some(({ net }) => net === to)) throw wouldJoin(from, to);
  for (const name of names) if (name.net === from) name.net = to;
}

const wouldJoin = (first: string, second: string) =>
  refusal("NETS_WOULD_JOIN", `this would join the nets ${first} and ${second}`, { names: [first, second] });

type PageRequest = Extract<SceneRequest, { type: "page" }>;

/** The net of what the picture of a page calls by this name, as far as it has a name. */
export function netOnPage(project: Project, request: PageRequest, item: string): string | null {
  const circuit = find(project.circuits, request.circuit);
  const page = find(circuit.pages, request.page);
  const [type, id, ...rest] = item.split(":");
  const meant = <T extends { id: string }>(items: T[]) => items.filter((each) => each.id === id);
  const nameAt = (places: Point[]) => namesAt(project, circuit, page, places)[0] ?? null;
  switch (type) {
    case "label":
      return meant(page.labels)[0]?.net ?? null;
    case "supply":
      return meant(page.supplies)[0]?.net ?? null;
    case "wire":
      return nameAt(meant(page.wires).map(({ from }) => from));
    case "pin": {
      const isMeant = ({ component, number }: PlacedPin) => component === id && number === rest.join(":");
      return nameAt(pinsOn(project, circuit, page).filter(isMeant).map(({ at }) => at));
    }
    default:
      return null;
  }
}

export const pinsOn = (project: Project, { components }: Circuit, page: Page): PlacedPin[] =>
  components.flatMap(({ id, symbol, units }) =>
    units.flatMap((place) => {
      const pins = place.page === page.id ? (symbolOf(project, symbol)?.units[place.unit - 1]?.pins ?? []) : [];
      return pins.map(({ number, at }) => ({ component: id, number, at: placed(place, at) }));
    }),
  );

const symbolOf = ({ symbols }: Project, id: string): CircuitSymbol | undefined => symbols.find((symbol) => symbol.id === id);

const isSame = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1]) < SAME;

const liesOn = (place: Point, { from, to }: Wire): boolean => {
  const length = Math.hypot(to[0] - from[0], to[1] - from[1]);
  const [first, second] = [from, to].map((end) => Math.hypot(place[0] - end[0], place[1] - end[1]));
  return (first ?? 0) + (second ?? 0) - length < SAME;
};

const touches = (wire: Wire, others: Wire[], places: Point[]): boolean =>
  places.some((place) => liesOn(place, wire)) ||
  others.some((other) =>
    [other.from, other.to].some((end) => liesOn(end, wire)) || [wire.from, wire.to].some((end) => liesOn(end, other)),
  );
