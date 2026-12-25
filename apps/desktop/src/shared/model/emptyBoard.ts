import type { Board, BoardOutline, Rules } from "../contract";
import { newId } from "./ids";

/** KiCad's values, with which the app starts as well (A130). */
const RULES: Rules = {
  minimum: {
    clearance: 0,
    track_width: 0.1,
    via_diameter: 0.5,
    hole: 0.3,
    ring: 0.1,
    copper_to_edge: 0.5,
    copper_to_hole: 0.25,
    hole_to_hole: 0.25,
    spokes: 2,
  },
  default: { clearance: 0.2, track_width: 0.2, via_diameter: 0.6, via_hole: 0.3 },
  classes: [],
};

type Chosen = Pick<Board, "name" | "copper_layers"> & { circuit: string; outline: BoardOutline };

/** The board of a circuit on which nothing stands yet. */
export const emptyBoard = (chosen: Chosen): Board => ({
  id: newId(),
  ...chosen,
  thickness: 1.6,
  rules: RULES,
  openings: { mask_margin: 0, paste_margin: 0, paste_ratio: 0, covers_vias: [true, true] },
  placements: [],
  loose: [],
  tracks: [],
  vias: [],
  areas: [],
  texts: [],
  drawings: [],
  accepted: [],
});
