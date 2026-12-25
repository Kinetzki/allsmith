import type { LibraryRef } from "../../../shared/contract";
import { between, type Hold } from "../../../shared/flat/hold";
import { aimAt } from "../../../shared/flat/marks";
import type { Look } from "../../../shared/flat/tool";
import type { Vec2 } from "../../../shared/geometry/vector";
import { SYMBOL } from "../model/looks";

/** A symbol of the library that follows the pointer. */
export interface SymbolInHand {
  symbol: LibraryRef;
  unit: number;
  hold: Hold;
}

export interface SymbolPicture {
  /** What it shows, and how that was held then. */
  of: SymbolInHand;
  /** With the place of the symbol at (0, 0). */
  bytes: Uint8Array;
}

/** Until there is a picture of the symbol, only the place is shown where it goes. */
export function symbolAt(at: Vec2, hold: Hold, picture: SymbolPicture | undefined, perPixel: number): Look {
  if (!picture) return { aim: aimAt(at, perPixel, SYMBOL) };
  return { carried: { what: picture.bytes, by: at, hold: between(picture.of.hold, hold), around: [0, 0] } };
}
