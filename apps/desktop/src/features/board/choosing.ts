import { UPRIGHT } from "../../shared/flat/hold";
import { askForPart } from "../../shared/state/partRequest";
import { chooseTool, editor, SELECT } from "./editor";
import { NO_FOOTPRINT } from "./tools/footprint";

/** Opens the library at once, because without a footprint there is nothing to place. */
export function placeFootprint(): void {
  chooseTool({ type: "footprint", doing: NO_FOOTPRINT });
  void chooseFootprint();
}

/** Opens the library. What the user takes follows the pointer. */
export async function chooseFootprint(): Promise<void> {
  const chosen = await askForPart("footprint");
  const { tool } = editor.get();
  // Otherwise the board was closed in the meantime.
  if (tool.type !== "footprint") return;
  if (chosen?.item.type === "footprint") {
    const { name, item } = chosen;
    chooseTool({ type: "footprint", doing: { chosen: { name, footprint: item.footprint }, hold: UPRIGHT } });
  } else if (!tool.doing.chosen) chooseTool(SELECT);
}
