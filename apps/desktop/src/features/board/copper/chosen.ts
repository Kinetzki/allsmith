import type { Board, NetName, Track } from "../../../shared/contract";
import { compareNames } from "../../../shared/flat/listing";
import { layersIn } from "../layers/stack";
import { itemOf } from "../model/items";
import { netAmong } from "../model/nets";
import type { OpenBoard } from "../model/open";

/** A net whose areas vias can join, and the only one of them that is meant. */
interface Joined {
  net: NetName;
  /** As the picture calls it. */
  area: string | null;
}

/** The net that is selected, or the only selected copper area with its net. */
export function toJoin({ board }: OpenBoard, selected: string[]): Joined | undefined {
  const net = netAmong(selected);
  if (net !== undefined) return { net, area: null };
  const [name, ...others] = selected;
  const area = others.length === 0 ? board.areas.find(({ id }) => name === `area:${id}`) : undefined;
  return name && area?.kind.type === "copper" && area.kind.net ? { net: area.kind.net, area: name } : undefined;
}

export function tracksAmong({ board }: OpenBoard, selected: string[]): Track[] {
  const names = new Set(selected);
  return board.tracks.filter(({ id }) => names.has(`track:${id}`));
}

/** Nets with copper areas on two layers or more, which is where vias have something to join. */
export function netsToJoin(board: Board): NetName[] {
  const covered = new Map<NetName, string[]>();
  for (const { kind, layers } of board.areas) {
    if (kind.type === "copper" && kind.net) covered.set(kind.net, [...(covered.get(kind.net) ?? []), ...layersIn(layers, board)]);
  }
  return [...covered].flatMap(([net, layers]) => (new Set(layers).size > 1 ? net : []));
}

/** Nets that can shield these tracks. Ground comes first, because it is the usual one. */
export function shieldsFor(board: Board, tracks: Track[]): NetName[] {
  const own = new Set(tracks.map(({ net }) => net));
  const isGround = (net: NetName) => net.toUpperCase().includes("GND");
  return netsToJoin(board)
    .filter((net) => !own.has(net))
    .toSorted((a, b) => Number(isGround(b)) - Number(isGround(a)) || compareNames(a, b));
}

/** The only selected pad, and what people call it. */
export function padAmong({ project, board }: OpenBoard, selected: string[]): { item: string; name: string } | undefined {
  const [item, ...others] = selected;
  const found = item && others.length === 0 ? itemOf(project, board, item) : undefined;
  if (!item || (found?.type !== "pad" && found?.type !== "loose_pad")) return undefined;
  const { reference } = found.type === "pad" ? found.component : found.loose;
  return { item, name: [reference, found.pad.number].filter(Boolean).join(".") || "The pad" };
}
