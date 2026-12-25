import type { SymbolId } from "../../../shared/contract";
import { boxAround } from "../../../shared/flat/box";
import { snapped } from "../../../shared/flat/grid";
import { middle2, type Vec2 } from "../../../shared/geometry/vector";
import { CAPTIONS } from "../../../shared/model/captions";
import { itemOf, type PageItem, symbolOf } from "./items";
import { GRID, type OpenPage } from "./open";
import { onPage, type Stand } from "./standing";

/** The places of an item that have to lie on the grid. The first one leads when it is moved. */
export function anchorsOf(open: OpenPage, name: string): Vec2[] {
  const pinsOf = (symbol: SymbolId, unit: number, stand: Stand): Vec2[] => {
    const pins = symbolOf(open.project, symbol)?.units[unit - 1]?.pins ?? [];
    return pins.length > 0 ? pins.map(({ at }) => onPage(stand, at)) : [stand.at];
  };
  const item = itemOf(open, name);
  if (!item) return [];
  switch (item.type) {
    case "unit":
    case "pin":
      return pinsOf(item.component.symbol, item.place.unit, item.place);
    case "supply":
      return pinsOf(item.supply.symbol, 1, item.supply);
    case "wire":
      return [item.wire.from, item.wire.to];
    default:
      return [originOf(item)];
  }
}

/** What things are turned around: a single one around its own place, several around their middle. */
export function middleOf(open: OpenPage, names: string[]): Vec2 | undefined {
  const [first, ...others] = names;
  const only = first !== undefined && others.length === 0 ? itemOf(open, first) : undefined;
  if (only && only.type !== "wire") return originOf(only);
  const box = boxAround(names.flatMap((name) => anchorsOf(open, name)));
  return box && snapped(middle2(box.min, box.max), GRID);
}

function originOf(item: Exclude<PageItem, { type: "wire" }>): Vec2 {
  switch (item.type) {
    case "unit":
    case "pin":
      return item.place.at;
    case "supply":
      return item.supply.at;
    case "caption":
      return onPage(item.place, item.text.at);
    case "label":
      return item.label.at;
    case "text":
      return item.text.place.at;
  }
}

/** What moves when these are moved, each once. A pin cannot leave its symbol, so that it stands for the unit. */
export function movable(open: OpenPage, names: string[]): string[] {
  const moved = names.flatMap((name) => {
    const item = itemOf(open, name);
    if (item?.type !== "pin") return item ? [name] : [];
    return [`unit:${item.component.id}:${item.place.unit}`];
  });
  return withoutFollowing(open, [...new Set(moved)]);
}

/** Without the texts of units that are named as well, because they go where these go. */
export const withoutFollowing = (open: OpenPage, names: string[]): string[] =>
  names.filter((name) => {
    const item = itemOf(open, name);
    return item?.type !== "caption" || !names.includes(`unit:${item.component.id}:${item.place.unit}`);
  });

/** Each unit with its texts, which have names of their own in the picture. */
export const withCaptions = (open: OpenPage, names: string[]): string[] =>
  names.flatMap((name) => {
    const item = itemOf(open, name);
    if (item?.type !== "unit") return [name];
    const captions = CAPTIONS.map((caption) => `${caption}:${item.component.id}:${item.place.unit}`);
    return [name, ...captions.filter((caption) => itemOf(open, caption) !== undefined)];
  });

/** The same with its pins, which have names as well. */
export const withParts = (open: OpenPage, names: string[]): string[] =>
  withCaptions(open, names).flatMap((name) => {
    const item = itemOf(open, name);
    if (item?.type !== "unit") return [name];
    const { component, place } = item;
    const pins = symbolOf(open.project, component.symbol)?.units[place.unit - 1]?.pins ?? [];
    return [name, ...pins.map(({ number }) => `pin:${component.id}:${number}`)];
  });
