import type { Board, Project } from "../../../shared/contract";
import { distanceToLine, type Vec2 } from "../../../shared/geometry/vector";
import { copperOf } from "../layers/stack";
import { padsOn, type StandingPad } from "./pads";

/** A piece of a track, or a via, where both ends are the same. */
interface Piece {
  item: string;
  net: string | null;
  layers: string[];
  ends: [Vec2, Vec2];
  /** From its middle line to its edge. */
  reach: number;
}

/**
 * All tracks and vias that hang together with these, up to the next pads: whoever wants to lay a connection anew
 * selects one piece of it, and the others that lead to the same pad stay.
 */
export function connectedCopper(project: Project, board: Board, names: string[]): string[] {
  const all = piecesOf(board);
  const found = all.filter(({ item }) => names.includes(item));
  const nets = new Set(found.map(({ net }) => net));
  const pads = padsOn(project, board);
  let others = all.filter((piece) => nets.has(piece.net) && !found.includes(piece));
  for (const piece of found) {
    const next = others.filter((other) => isJoined(piece, other, pads));
    found.push(...next);
    others = others.filter((other) => !next.includes(other));
  }
  return found.map(({ item }) => item);
}

function piecesOf(board: Board): Piece[] {
  const copper = copperOf(board);
  return [
    ...board.tracks.map(({ id, net, layer, width, from, to }): Piece => ({
      item: `track:${id}`,
      net,
      layers: [layer],
      ends: [from, to],
      reach: width / 2,
    })),
    ...board.vias.map(({ id, net, at, diameter, from, to }): Piece => ({
      item: `via:${id}`,
      net,
      layers: copper.slice(copper.indexOf(from), copper.indexOf(to) + 1),
      ends: [at, at],
      reach: diameter / 2,
    })),
  ];
}

/** Two pieces are joined where one of them ends on the other. */
function isJoined(a: Piece, b: Piece, pads: StandingPad[]): boolean {
  if (a.net !== b.net) return false;
  const shared = a.layers.filter((layer) => b.layers.includes(layer));
  if (shared.length === 0) return false;
  const isOnPad = (place: Vec2) => pads.some(({ layers, covers }) => shared.some((layer) => layers.includes(layer)) && covers(place));
  const endsOn = (piece: Piece, other: Piece) =>
    piece.ends.some((end) => distanceToLine(end, ...other.ends) <= other.reach && !isOnPad(end));
  return endsOn(a, b) || endsOn(b, a);
}
