import type { PickedShape } from "../../../shared/state/selection";

/** Joints need something with a clear direction. */
export function refuseShapeless({ info }: PickedShape): string | undefined {
  const isUsable =
    "surface" in info ? info.surface === "plane" || info.surface === "cylinder" : info.curve !== "other";
  return isUsable ? undefined : "Pick a flat or cylindrical face, or a straight or round edge.";
}
