import { type Part, screws, type StandardKind } from "../shared/contract";
import { newId } from "../shared/model/ids";
import { refusal } from "./refusal";
import { rectangle } from "./sample";

const LONGEST = 1000;

/** Called like the real one, but only a plate, which is all that the stand-in for the geometry kernel can build. */
export function standardPart(kind: StandardKind, size: string, length: number | null): Part {
  if (length !== null && !(length > 0 && length <= LONGEST)) {
    throw refusal("INVALID_ARGS", `length: has to be above 0 and at most ${LONGEST} mm`, { field: "length" });
  }
  const listed = screws.parts.find((part) => part.kind === kind);
  const [sketch, width] = [newId(), Number(size.slice(1))];
  const name = `${listed?.title} ${size}${length === null ? "" : ` × ${length}`}${listed?.norm ? ` (${listed.norm})` : ""}`;
  return {
    id: newId(),
    name,
    features: [
      {
        id: sketch,
        name: "Sketch 1",
        kind: {
          type: "sketch",
          sketch: { plane: { type: "xy", offset: 0 }, entities: rectangle(700, width, width), constraints: [] },
        },
      },
      {
        id: newId(),
        name: "Shank",
        kind: { type: "extrude", sketch, distance: length ?? width, direction: "normal", operation: { type: "new_body" } },
      },
    ],
    material: kind === "insert" ? { name: "Brass", density: 8470 } : { name: "Steel", density: 7850 },
  };
}
