import { groupedBy, keyOf, type Line, lineKey, valueAt } from "./lines";
import type { Axis, Scale } from "./range";

/** The name of a run, written at its line. */
export interface Label {
  key: string;
  text: string;
  x: number;
  y: number;
}

interface Drawn {
  /** Of one strip. */
  lines: Line[];
  axis: Axis;
  x: Scale;
  y: Scale;
  width: number;
  height: number;
  /** Its name comes before all others. */
  chosen: number | undefined;
}

/** So much room a name needs, in pixels. */
const [WIDE, HIGH] = [64, 15];
/** So many places along the lines are looked at. */
const PLACES = 16;

/** The names of as many runs as can be read. Those at one net or pin stand where its lines lie farthest apart. */
export function labelsOf({ lines, axis, x, y, width, height, chosen }: Drawn): Label[] {
  const labels: Label[] = [];
  if (width < 2 * WIDE) return labels;
  const levelOf = (line: Line, left: number): number | undefined => {
    const value = valueAt(line, x.placeAt(left), axis);
    const level = value === undefined ? -1 : y.pixelOf(value);
    return level >= HIGH / 2 && level <= height - HIGH / 2 ? level : undefined;
  };
  const places = Array.from({ length: PLACES }, (_, index) => WIDE / 2 + ((width - WIDE) * (index + 0.5)) / PLACES);
  for (const family of groupedBy(lines.filter(({ run }) => run), ({ of }) => keyOf(of)).values()) {
    const roomAt = (left: number) => roomFor(family.flatMap((line) => levelOf(line, left) ?? []), height);
    const left = places.reduce((best, place) => (roomAt(place) > roomAt(best) ? place : best));
    for (const line of byWeight(family, chosen)) {
      const level = levelOf(line, left);
      if (level === undefined || !line.run) continue;
      const isTaken = labels.some((label) => Math.abs(label.x - left) < WIDE && Math.abs(label.y - level) < HIGH);
      if (!isTaken) labels.push({ key: lineKey(line), text: line.run.name, x: left, y: level });
    }
  }
  return labels;
}

/** How many names can stand below each other, and as a part of one more, how far apart the outermost are. */
function roomFor(levels: number[], height: number): number {
  let [count, last] = [0, -Infinity];
  const sorted = levels.toSorted((a, b) => a - b);
  for (const level of sorted) {
    if (level - last < HIGH) continue;
    count += 1;
    last = level;
  }
  return count + ((sorted.at(-1) ?? 0) - (sorted[0] ?? 0)) / (height + 1);
}

/** The chosen one, then both ends of the family, because they say how far it goes. */
function byWeight(family: Line[], chosen: number | undefined): Line[] {
  const strengths = family.map(({ run }) => run?.strength ?? 0);
  const ends = [Math.max(...strengths), Math.min(...strengths)];
  const weightOf = ({ run }: Line): number => {
    if (run?.run === chosen) return 0;
    return ends.includes(run?.strength ?? 0) ? 1 : 2;
  };
  return family.toSorted((a, b) => weightOf(a) - weightOf(b));
}
