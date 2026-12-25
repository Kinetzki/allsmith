import type { CircuitSymbol, Component, LibraryRef } from "../../shared/contract";
import { UPRIGHT } from "../../shared/flat/hold";
import { askForPart } from "../../shared/state/partRequest";
import { chooseTool, type CircuitTool, editor, SELECT } from "./editor";
import { NO_COMPONENT } from "./tools/component";

/** Opens the library at once, because without a component there is nothing to place. */
export function placeComponent(): void {
  chooseTool({ type: "place", doing: NO_COMPONENT });
  void chooseSymbol();
}

/** Opens the library. What the user takes follows the pointer, also a supply symbol, which has a tool of its own. */
export async function chooseSymbol(text = ""): Promise<void> {
  const chosen = await askForPart("symbol", text);
  const { tool } = editor.get();
  const isWaiting = tool.type === "place" && !tool.doing.chosen;
  // Otherwise the page was closed in the meantime.
  if (tool.type !== "place" && tool.type !== "supply") return;
  if (chosen?.item.type === "symbol") chooseTool(placing(chosen.name, chosen.item.symbol));
  else if (isWaiting) chooseTool(SELECT);
}

/** The units that stand nowhere yet follow the pointer, one after the other. */
export function placeRest({ source, units }: CircuitSymbol, component: Component): void {
  const [begun] = component.units;
  if (source) chooseTool({ type: "place", doing: { ...NO_COMPONENT, chosen: { symbol: source, units: units.length }, begun } });
}

const placing = (symbol: LibraryRef, { kind, value, units }: CircuitSymbol): CircuitTool =>
  kind === "supply"
    ? { type: "supply", doing: { kind: { symbol, net: value }, hold: UPRIGHT } }
    : { type: "place", doing: { ...NO_COMPONENT, chosen: { symbol, units: units.length } } };
