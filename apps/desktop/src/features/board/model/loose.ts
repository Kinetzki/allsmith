import type { Footprint, LooseFootprint } from "../../../shared/contract";
import { type Hold, turnOf } from "../../../shared/flat/hold";
import type { Vec2 } from "../../../shared/geometry/vector";
import { newId } from "../../../shared/model/ids";
import type { Stand } from "./standing";

/**
 * How a footprint stands that was held like this. To be mirrored left to right is to be turned over, which the
 * project counts from the other end.
 */
export const heldAt = (at: Vec2, hold: Hold): Stand =>
  hold.mirrored
    ? { at, angle: (540 - turnOf(hold)) % 360, side: "back" }
    : { at, angle: turnOf(hold), side: "front" };

/** A footprint of its own, such as a mounting hole. It has no name until the user gives it one. */
export const newLoose = ({ id, presence }: Pick<Footprint, "id" | "presence">, stand: Stand): LooseFootprint => ({
  id: newId(),
  reference: "",
  value: "",
  footprint: id,
  ...stand,
  locked: false,
  fitted: true,
  presence,
  pads: {},
  reference_text: null,
  value_text: null,
});
