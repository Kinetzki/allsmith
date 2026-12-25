import type { BoardEdit } from "../../../shared/contract";

type Drawn = Omit<Extract<BoardEdit, { type: "draw" }>, "type">;

/** Adds these to the board. Whatever has a known id takes the place of the old one. */
export const draw = (content: Partial<Drawn>): BoardEdit => ({
  type: "draw",
  areas: [],
  texts: [],
  drawings: [],
  loose: [],
  ...content,
});
