import type { Board, Project } from "../../../shared/contract";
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

/** Why this cannot be the net of something. Nobody makes one up by mistyping its name. */
export const whyNoNet = (nets: string[], name: string): string | undefined =>
  name && !nets.includes(name) ? `This board has no net called ${name}.` : undefined;
