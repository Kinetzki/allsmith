import type { Board, NetName, Project } from "../../../shared/contract";
import { compareNames } from "../../../shared/flat/listing";
import { netNames } from "../../../shared/flat/netNames";

/** The names of all nets of a board and its circuit, each once and in order. */
export function netsOf(project: Project, board: Board): string[] {
  const circuit = project.circuits.find(({ id }) => id === board.circuit);
  const areas = board.areas.flatMap(({ kind }) => (kind.type === "copper" ? kind : []));
  const names = [
    ...(circuit ? netNames(project, circuit) : []),
    ...[...board.tracks, ...board.vias, ...board.drawings, ...areas].flatMap(({ net }) => net ?? []),
    ...board.loose.flatMap(({ pads }) => Object.values(pads)),
  ];
  return [...new Set(names)].toSorted(compareNames);
}

const NET = "net:";

/** What a net is called among the things that are selected. */
export const netItem = (net: NetName): string => `${NET}${net}`;

/** The net among some things. Selecting one leaves nothing else selected, so there is never a second. */
export const netAmong = (items: string[]): NetName | undefined =>
  items.find((item) => item.startsWith(NET))?.slice(NET.length);

/** Whether something is made of copper or can be, so that it can have a net. */
export const conducts = (item: string): boolean => /^(pad|track|via|area|drawing):/.test(item);

/** What the picture calls everything that belongs to a net, but for pads, whose nets only the app knows. */
export function copperOfNet(board: Board, net: NetName): string[] {
  const isMeant = (item: { net: NetName | null }) => item.net === net;
  return [
    ...board.tracks.filter(isMeant).map(({ id }) => `track:${id}`),
    ...board.vias.filter(isMeant).map(({ id }) => `via:${id}`),
    ...board.areas.filter(({ kind }) => kind.type === "copper" && isMeant(kind)).map(({ id }) => `area:${id}`),
    ...board.drawings.filter(isMeant).map(({ id }) => `drawing:${id}`),
  ];
}

/** What the picture calls the lines to where copper of a net is still missing. */
export const openLinesOf = (net: NetName): string => `open:${net}`;

/** Why this cannot be the net of something. Nobody makes one up by mistyping its name. */
export const whyNoNet = (nets: string[], name: string): string | undefined =>
  name && !nets.includes(name) ? `This board has no net called ${name}.` : undefined;
