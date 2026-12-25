import type { Board, BoardOutline } from "../../shared/contract";
import { session } from "../../shared/state/session";
import { inOwnShapes } from "./model/sketchEdge";

/** The edge of a board as the project knows it now, also when it follows a sketch. */
export function presentOutline({ outline }: Board): BoardOutline {
  const { snapshot } = session.get();
  return snapshot ? inOwnShapes(outline, snapshot) : outline;
}
