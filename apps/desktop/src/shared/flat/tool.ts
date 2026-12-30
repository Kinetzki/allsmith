import type { Side, Turn } from "../contract";
import type { Vec2 } from "../geometry/vector";
import type { Hold } from "./hold";

/** Where the pointer is on a page or board. */
export interface Spot {
  /** In millimetres, not on the grid. */
  at: Vec2;
  /** The uppermost item there, by the name that the picture gives it. */
  item: string | undefined;
  /** How many millimetres a pixel shows. */
  perPixel: number;
  /** Whether Shift is held, which keeps lines straight or at half of a right angle. */
  isStraight?: boolean;
}

export type Color = readonly [red: number, green: number, blue: number, alpha: number];

export interface Stroke {
  from: Vec2;
  to: Vec2;
  /** In millimetres. 0 for the thinnest line of the screen. */
  width: number;
  color: Color;
}

/** Something that follows the pointer. */
export interface Carried {
  /** Items that are lifted out of the picture, or an encoded picture of its own. */
  what: string[] | Uint8Array;
  /** Whether the items stay in the picture, and only copies of them follow the pointer. */
  isCopy?: boolean | undefined;
  by: Vec2;
  hold: Hold;
  /** The place that it is turned and mirrored around, counted from where it lay at first. */
  around: Vec2;
}

export interface Words {
  text: string;
  at: Vec2;
  /** Where the words run, away from `at`. They always read to the right or upwards. */
  turn: Turn;
  /** Whether they stand above `at`, as on a line. Otherwise half of their height is below it. */
  isAbove: boolean;
  /**
   * On a board, the side that they stand on. There they lie around `at`, they can be upside down, and on the back they
   * are read from behind.
   */
  side?: Side;
  /** Height of a capital letter in millimetres. */
  size: number;
  color: Color;
}

/** What a tool shows over the picture. */
export interface Look {
  carried?: Carried | undefined;
  strokes?: Stroke[];
  words?: Words[];
  /** Shows where the next click goes. Unlike the others, it does not stay with what was done. */
  aim?: Stroke[];
  /** The item that the next click is meant for. */
  hovered?: string | undefined;
  /** What matters at this place, in place of the hint of the tool. */
  hint?: string | undefined;
}

/**
 * The revision of the project from which on the picture has what was done, or nothing when it will not change.
 * It never fails, because whoever sends a change also shows why it was refused.
 */
export type Answer = Promise<number | undefined>;

/**
 * What the pointer and the keys do on a page or board. Whatever sends a change gives its answer, and what the
 * tool showed at that moment stays until the picture has the change.
 */
export interface FlatTool {
  /** What to do next, in a few words. */
  hint?: string | undefined;
  /** Without a place as long as the pointer has not been over the picture. */
  look(pointer: Spot | undefined): Look;
  /**
   * The pointer has moved, or what lies under it may be another thing by now. For a tool that has to ask the app what
   * to show there.
   */
  follow?: ((pointer: Spot) => void) | undefined;
  /**
   * A press of the left button. A tool with it knows neither clicks nor drags. `isSecond` is for the second one of
   * a double click, which comes after the first has done its work.
   */
  press?: ((at: Spot, isSecond: boolean) => Answer | void) | undefined;
  click?: ((at: Spot, extend: boolean) => void) | undefined;
  /** A drag starts. `at` is where the button was pressed. */
  grab?: ((at: Spot) => void) | undefined;
  drop?: ((at: Spot) => Answer | void) | undefined;
  /** The system took the pointer away in the middle of a drag. */
  cancel?: (() => void) | undefined;
  /** A double click. */
  open?: (() => void) | undefined;
  /** An arrow key, with one step to the right or upwards. */
  nudge?: ((direction: Vec2) => void) | undefined;
  /** By the names of `useShortcuts`. Returning `false` lets the key pass on. */
  keys?: Record<string, (pointer: Spot | undefined) => Answer | false | void>;
}
