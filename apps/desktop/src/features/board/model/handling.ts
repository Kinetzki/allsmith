import type { Board, Project } from "../../../shared/contract";
import { boxAround } from "../../../shared/flat/box";
import { middle2, type Vec2 } from "../../../shared/geometry/vector";
import { CAPTIONS } from "../../../shared/model/captions";
import { type BoardItem, itemOf } from "./items";
import { placeOfItem } from "./places";
import { padName, padsOf } from "./standing";

/** What a pad belongs to, which is moved, turned and taken off in its place. Everything else stands for itself. */
export function ownerOf(project: Project, board: Board, name: string): string | undefined {
  const item = itemOf(project, board, name);
  if (item?.type === "pad") return `component:${item.component.id}`;
  if (item?.type === "loose_pad") return `loose:${item.loose.id}`;
  return item && name;
}

/** Each once. The reference and value of a footprint go where it goes. A net is only looked at. */
const owners = (project: Project, board: Board, names: string[]): { name: string; item: BoardItem }[] => {
  const all = new Set(names.flatMap((name) => ownerOf(project, board, name) ?? []));
  return [...all].flatMap((name) => {
    const item = itemOf(project, board, name);
    if (!item || item.type === "net" || (item.type === "caption" && all.has(item.owner))) return [];
    return [{ name, item }];
  });
};

/** What moves when these are moved, each once. Tracks and vias stay where they were laid. */
export const movable = (project: Project, board: Board, names: string[]): string[] =>
  owners(project, board, names).flatMap(({ name, item }) => (item.type === "track" || item.type === "via" ? [] : name));

/** Whatever can be deleted or taken off. A component without a place is not on the board yet. */
export const removable = (project: Project, board: Board, names: string[]): string[] =>
  owners(project, board, names).flatMap(({ name, item }) =>
    item.type === "component" && !item.placement ? [] : name,
  );

/** Each footprint with its pads and texts, which have names of their own in the picture. */
export const withParts = (project: Project, board: Board, names: string[]): string[] =>
  names.flatMap((name) => {
    const item = itemOf(project, board, name);
    if (item?.type !== "component" && item?.type !== "loose") return name;
    const footprint = item.type === "loose" ? item.loose.footprint : item.component.footprint;
    const pads = padsOf(project, footprint).map((_, index) => padName(name, index));
    const captions = CAPTIONS.map((caption) => `${caption}:${name}`);
    return [name, ...pads, ...captions.filter((caption) => itemOf(project, board, caption) !== undefined)];
  });

/** The middle of those things that have a place. */
export function middleOf(project: Project, board: Board, names: string[]): Vec2 | undefined {
  const places = names.map((name) => placeOfItem(project, board, name)).filter((place) => place !== undefined);
  const box = boxAround(places);
  return box && middle2(box.min, box.max);
}
