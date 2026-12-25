import type { Footprint, LibraryRef } from "../../../shared/contract";
import { snapped } from "../../../shared/flat/grid";
import { type Hold, UPRIGHT } from "../../../shared/flat/hold";
import { aimAt } from "../../../shared/flat/marks";
import { placingTool } from "../../../shared/flat/placing";
import type { Answer, Color, FlatTool } from "../../../shared/flat/tool";
import { waitingFor } from "../../../shared/flat/waiting";
import { titleOf } from "../../../shared/model/libraryNames";
import { heldAt } from "../model/loose";
import type { OpenBoard } from "../model/open";
import type { Stand } from "../model/standing";

export interface ChosenFootprint {
  name: LibraryRef;
  footprint: Footprint;
}

export interface PlacingFootprint {
  /** Nothing until one is chosen. */
  chosen: ChosenFootprint | undefined;
  hold: Hold;
}

export const NO_FOOTPRINT: PlacingFootprint = { chosen: undefined, hold: UPRIGHT };

const PLACE: Color = [255, 255, 255, 255];

/** Puts footprints on the board that belong to no component, one after the other. */
export function footprintTool(
  { chosen, hold }: PlacingFootprint,
  { grid }: Pick<OpenBoard, "grid">,
  become: (next: PlacingFootprint) => void,
  place: (chosen: ChosenFootprint, stand: Stand) => Answer | void,
  picture: Uint8Array | undefined,
): FlatTool {
  if (!chosen) return waitingFor("Choose a footprint.");
  return placingTool({
    hint: `Click where ${titleOf(chosen.name)} goes. R turns it, F puts it on the ${hold.mirrored ? "front" : "back"}.`,
    hold,
    become: (next) => become({ chosen, hold: next }),
    flipKey: "f",
    placeAt: ({ at }) => snapped(at, grid),
    // Until there is a picture of it, only the place is shown where it goes.
    look: (at, { perPixel }) =>
      picture ? { carried: { what: picture, by: at, hold, around: [0, 0] } } : { aim: aimAt(at, perPixel, PLACE) },
    place: (at) => place(chosen, heldAt(at, hold)),
    putAway: () => become(NO_FOOTPRINT),
  });
}
