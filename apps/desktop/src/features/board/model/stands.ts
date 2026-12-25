import type { Board, BoardEdit, LooseFootprint, Placement, Side, TextPlace } from "../../../shared/contract";
import type { Vec2 } from "../../../shared/geometry/vector";
import { draw } from "./edits";

/** What footprints of components and those of their own have in common. */
export interface Stance {
  at: Vec2;
  angle: number;
  side: Side;
  locked: boolean;
  /** Where they stand once someone has moved them. */
  reference_text: TextPlace | null;
  value_text: TextPlace | null;
}

/** What the board keeps of a footprint that has a place on it. */
export type Footing = Placement | LooseFootprint;

/** Footprints that have a place on the board. */
export interface Standings {
  placements: Placement[];
  loose: LooseFootprint[];
}

export const standingsAmong = ({ placements, loose }: Board, names: string[]): Standings => {
  const wanted = new Set(names);
  return {
    placements: placements.filter(({ component }) => wanted.has(`component:${component}`)),
    loose: loose.filter(({ id }) => wanted.has(`loose:${id}`)),
  };
};

export const footingsOf = ({ placements, loose }: Standings): Footing[] => [...placements, ...loose];

/** Gives each of them what is wanted. Those that have it already are left alone. */
export function standEdits({ placements, loose }: Standings, wanted: (footing: Footing) => Partial<Stance>): BoardEdit[] {
  const changed = <T extends Footing>(footings: T[]): T[] =>
    footings.flatMap((footing) => {
      const next = { ...footing, ...wanted(footing) };
      return isSameStance(footing, next) ? [] : next;
    });
  const drawn = changed(loose);
  return [
    ...changed(placements).map((placement): BoardEdit => ({ type: "place", placement })),
    ...(drawn.length > 0 ? [draw({ loose: drawn })] : []),
  ];
}

const isSameStance = (a: Stance, b: Stance): boolean =>
  a.at[0] === b.at[0] &&
  a.at[1] === b.at[1] &&
  a.angle === b.angle &&
  a.side === b.side &&
  a.locked === b.locked &&
  a.reference_text === b.reference_text &&
  a.value_text === b.value_text;

/** Turned over left to right where it lies, as the app does it for F. */
export const turnedOnto = (side: Side) => (stance: Stance): Partial<Stance> =>
  stance.side === side ? {} : { side, angle: tidy((540 - stance.angle) % 360) };

/** Finer than the app keeps angles. */
const tidy = (degrees: number): number => Number(degrees.toFixed(6));
