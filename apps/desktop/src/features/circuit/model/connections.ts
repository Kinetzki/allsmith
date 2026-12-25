import { isSamePlace, snapped } from "../../../shared/flat/grid";
import type { Spot } from "../../../shared/flat/tool";
import { distance2, type Vec2 } from "../../../shared/geometry/vector";
import { GRID, type OpenPage } from "./open";
import { isOn, placeOn } from "./path";
import { onPage, standingOn } from "./standing";

/** Where something can be connected, and what is there by its name in the picture. */
export interface End {
  at: Vec2;
  /** Nothing beside everything. */
  item: string | undefined;
}

/** What the pointer means when something is to be connected: what is there, or the nearest point of the grid. */
export function endAt(open: OpenPage, { at, item }: Spot): End {
  const pointed = item === undefined ? undefined : connectionOf(open, item, at);
  if (pointed) return { at: pointed, item };
  const place = snapped(at, GRID);
  return { at: place, item: connectedAt(open, place) };
}

/** Where wires and names connect with an item. Of several places, the nearest to the pointer. */
function connectionOf(open: OpenPage, name: string, pointer: Vec2): Vec2 | undefined {
  const wire = open.page.wires.find(({ id }) => name === `wire:${id}`);
  if (wire) return placeOn(wire, pointer);
  const places = endsOn(open).flatMap(({ at, item }) => (item === name ? [at] : []));
  return places.toSorted((a, b) => distance2(a, pointer) - distance2(b, pointer))[0];
}

function connectedAt(open: OpenPage, place: Vec2): string | undefined {
  const end = endsOn(open).find(({ at }) => isSamePlace(at, place));
  const wire = end ? undefined : open.page.wires.find((candidate) => isOn(candidate, place));
  return end?.item ?? (wire && `wire:${wire.id}`);
}

/** Asked for at every move of the pointer, but the same as long as nothing changes. */
const known = new WeakMap<OpenPage, End[]>();

/** Of pins, supply symbols and names. A pin that must stay unconnected connects with nothing. */
function endsOn(open: OpenPage): End[] {
  const already = known.get(open);
  if (already) return already;
  const pins = standingOn(open).flatMap(({ stand, unit, pinName }) =>
    (unit?.pins ?? [])
      .filter(({ kind }) => kind !== "not_connected")
      .map(({ at, number }) => ({ at: onPage(stand, at), item: pinName(number) })),
  );
  const ends = [...pins, ...open.page.labels.map(({ id, at }) => ({ at, item: `label:${id}` }))];
  known.set(open, ends);
  return ends;
}
