import type { Component, LibraryRef, PageId } from "../../../shared/contract";
import { isSamePlace, snapped } from "../../../shared/flat/grid";
import { type Hold, turnOf, UPRIGHT } from "../../../shared/flat/hold";
import { placingTool } from "../../../shared/flat/placing";
import type { FlatTool } from "../../../shared/flat/tool";
import { waitingFor } from "../../../shared/flat/waiting";
import type { Vec2 } from "../../../shared/geometry/vector";
import { titleOf } from "../../../shared/model/libraryNames";
import { unitName } from "../../../shared/model/symbolUnits";
import { isChanging } from "../../../shared/state/session";
import { symbolOf } from "../model/items";
import { GRID, type OpenPage } from "../model/open";
import type { ToolContext } from "./context";
import { type SymbolPicture, symbolAt } from "./inHand";

export interface PlacingComponent {
  /** Nothing until one is chosen. */
  chosen: { symbol: LibraryRef; units: number } | undefined;
  hold: Hold;
  /** Where a unit of the last component stands, whose other units come next. */
  begun: { page: PageId; at: Vec2 } | undefined;
}

export const NO_COMPONENT: PlacingComponent = { chosen: undefined, hold: UPRIGHT, begun: undefined };

/** Puts components on the page, one after the other, and each of them unit by unit. */
export function componentTool(
  state: PlacingComponent,
  { open, become, send }: ToolContext<PlacingComponent>,
  picture: SymbolPicture | undefined,
): FlatTool {
  const { chosen, hold } = state;
  if (!chosen) return waitingFor("Choose a component.");
  const { component, unit } = nextUnit(open, state);
  const { id: page } = open.page;
  return placingTool({
    hint: `Click where ${component ? nameOf(open, component, unit) : titleOf(chosen.symbol)} goes. R turns it, X mirrors it.`,
    hold,
    become: (next) => become({ ...state, hold: next }),
    placeAt: ({ at }) => snapped(at, GRID),
    look: (at, { perPixel }) => symbolAt(at, hold, picture, perPixel),
    place: (at) => {
      // Which unit comes next is only known when the last one is there.
      if (chosen.units > 1 && isChanging()) return;
      const stand = { page, at, turn: turnOf(hold), mirrored: hold.mirrored, unit };
      if (component) return send([{ type: "place", component: component.id, ...stand }], "Place unit");
      become({ ...state, begun: { page, at } });
      const added = { symbol: chosen.symbol, reference: null, value: null, footprint: null, ...stand };
      return send([{ type: "add_components", components: [added] }], "Place component");
    },
    putAway: () => become(NO_COMPONENT),
  });
}

/** The next unit of the component that was begun, or the first one of another. */
export function nextUnit(open: OpenPage, { chosen, begun }: PlacingComponent): { component?: Component; unit: number } {
  const component = open.circuit.components.findLast(
    ({ symbol, units }) =>
      units.some(({ page, at }) => page === begun?.page && isSamePlace(at, begun.at)) &&
      symbolOf(open.project, symbol)?.source === chosen?.symbol,
  );
  const isThere = (unit: number) => component?.units.some((place) => place.unit === unit);
  for (let unit = 1; component && unit <= (chosen?.units ?? 0); unit += 1) if (!isThere(unit)) return { component, unit };
  return { unit: 1 };
}

/** Such as `U1B`. */
function nameOf({ project }: OpenPage, { reference, symbol }: Component, unit: number): string {
  const copy = symbolOf(project, symbol);
  return copy ? `${reference}${unitName(copy, unit)}` : reference;
}
