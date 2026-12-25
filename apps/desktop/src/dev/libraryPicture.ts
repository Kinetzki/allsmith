import { sizeOf } from "../features/library/project/rows";
import type { CircuitSymbol, Footprint, LibraryItem, Point, Turn } from "../shared/contract";
import { pack } from "./messagePack";
import { placed } from "./nets";
import { refusal } from "./refusal";

interface Line {
  from: Point;
  to: Point;
  width: number;
  /** What can be pointed at there. */
  item?: string;
}

/** An upright rectangle, filled. */
interface Plate {
  from: Point;
  to: Point;
  item: string;
}

interface Colors {
  background: number[];
  lines: number[];
}

const PAPER: Colors = { background: [245, 244, 239, 255], lines: [132, 0, 0, 255] };
const BOARD: Colors = { background: [0, 16, 35, 255], lines: [200, 52, 52, 255] };
const PEN = 0.1524;
/** Stands for something that cannot be pointed at. */
const NO_ITEM = 0xffffffff;

export interface Pose {
  turn: Turn;
  mirrored: boolean;
}

const UPRIGHT: Pose = { turn: 0, mirrored: false };

/** Draws a symbol or footprint with a few lines, in the form in which the app sends its pictures. */
export function partPicture(item: LibraryItem, unit: number, pose = UPRIGHT): ArrayBuffer {
  if (item.type === "footprint") return encode([], padPlates(item.footprint), BOARD);
  const stand = { at: [0, 0] as Point, ...pose };
  const turned = (line: Line): Line => ({ ...line, from: placed(stand, line.from), to: placed(stand, line.to) });
  return encode(symbolLines(item.symbol, unit).map(turned), [], PAPER);
}

function symbolLines({ units }: CircuitSymbol, number: number): Line[] {
  const unit = units[number - 1];
  if (!unit) throw refusal("INVALID_ARGS", `unit: there is no unit ${number}`);
  const pins = unit.pins.map(({ number: pin, at, turn, length }): Line => {
    const angle = (turn * Math.PI) / 180;
    const to: Point = [at[0] + length * Math.cos(angle), at[1] + length * Math.sin(angle)];
    return { from: at, to, width: PEN, item: `pin:${pin}` };
  });
  const drawn = unit.drawings.flatMap(({ shape, width }) => {
    if (shape.type === "lines") return through(shape.points, width);
    if (shape.type === "polygon") return through([...shape.points, ...shape.points.slice(0, 1)], width);
    return shape.type === "rectangle" ? around(shape.from, shape.to, width) : [];
  });
  return [...pins, ...drawn];
}

/** Angles of pads are left out. */
const padPlates = ({ pads }: Footprint): Plate[] =>
  pads.map((pad, index) => {
    const [[x, y], [width, height]] = [pad.at, sizeOf(pad)];
    return { from: [x - width / 2, y - height / 2], to: [x + width / 2, y + height / 2], item: `pad:${index}` };
  });

const through = (points: Point[], width: number): Line[] =>
  points.slice(1).map((to, index) => ({ from: points[index] ?? to, to, width }));

const around = ([left, bottom]: Point, [right, top]: Point, width: number): Line[] =>
  through([[left, bottom], [right, bottom], [right, top], [left, top], [left, bottom]], width);

function encode(lines: Line[], plates: Plate[], { background, lines: color }: Colors): ArrayBuffer {
  const ends = [...lines, ...plates].flatMap(({ from, to }) => [from, to]);
  const span = (axis: 0 | 1) => ends.map((end) => end[axis]);
  const items = [...new Set([...lines, ...plates].flatMap(({ item }) => item ?? []))];
  const indexOf = ({ item }: { item?: string }) => (item === undefined ? NO_ITEM : items.indexOf(item));
  const content = {
    color,
    items,
    strokes: bytesOf(new Float32Array(lines.flatMap(({ from, to, width }) => [...from, ...to, width]))),
    stroke_items: bytesOf(new Uint32Array(lines.map(indexOf))),
    corners: bytesOf(new Float32Array(plates.flatMap(({ from: [left, bottom], to: [right, top] }) => [left, bottom, right, bottom, right, top, left, top]))),
    triangles: bytesOf(new Uint32Array(plates.flatMap((_, index) => [0, 1, 2, 0, 2, 3].map((corner) => 4 * index + corner)))),
    triangle_items: bytesOf(new Uint32Array(plates.flatMap((plate) => [indexOf(plate), indexOf(plate)]))),
  };
  const piece = { name: "lines", mark: markOf(JSON.stringify([lines, plates])), ...content };
  const scene = {
    background,
    view: { min: [Math.min(...span(0)) - 1, Math.min(...span(1)) - 1], max: [Math.max(...span(0)) + 1, Math.max(...span(1)) + 1] },
    order: [[piece.name, piece.mark]],
    pieces: [piece],
  };
  return new Uint8Array(pack(scene)).buffer;
}

const bytesOf = (numbers: Float32Array | Uint32Array) => new Uint8Array(numbers.buffer);

/** Two pictures with the same mark count as alike, so a corrected one needs another. */
function markOf(content: string): string {
  let hash = 0;
  for (const character of content) hash = (Math.imul(hash, 31) + character.charCodeAt(0)) >>> 0;
  return hash.toString(16).padStart(16, "0");
}
