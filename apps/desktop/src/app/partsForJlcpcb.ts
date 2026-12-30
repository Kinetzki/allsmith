import type { BoardId, CircuitEdit, Command, Presence, Project } from "../shared/contract";
import { backend } from "../shared/ipc/backend";
import { applyToLatest, session, useSession } from "../shared/state/session";
import { useReply } from "../shared/state/useReply";

/** Whether JLCPCB solders a part, by the name of the part in a picture. Only for those that the project has otherwise. */
type SolderingChoice = ReadonlyMap<string, boolean>;

/** Which parts JLCPCB could solder, also on a board with errors. Follows the project. */
export function useKindsForJlcpcb(board: BoardId) {
  const revision = useSession((state) => state.snapshot?.revision);
  return useReply(String(revision), () => backend.query.jlcpcbKinds(board, true));
}

/** The choice is the tick "In the placement list" of each part, so the project keeps it (D125). */
export const choosePartsForJlcpcb = (board: BoardId, choice: SolderingChoice): Promise<void> =>
  applyToLatest(() => {
    const project = session.get().snapshot?.project;
    return project && changesFor(project, board, choice);
  }, "Choose parts for JLCPCB");

function changesFor({ boards, circuits }: Project, boardId: BoardId, choice: SolderingChoice): Command[] {
  const board = boards.find(({ id }) => id === boardId);
  const circuit = circuits.find(({ id }) => id === board?.circuit);
  const components = circuit ? changed("component", circuit.components, choice) : [];
  const loose = board ? changed("loose", board.loose, choice) : [];
  const edits = components.map(({ id, reference, value, footprint, fitted, presence, fields }): CircuitEdit => {
    return { type: "set_details", component: id, details: { reference, value, footprint, fitted, presence, fields } };
  });
  const commands: Command[] = [];
  if (circuit && edits.length > 0) commands.push({ type: "edit_circuit", circuit: circuit.id, edits });
  if (board && loose.length > 0) {
    commands.push({ type: "edit_board", board: board.id, edits: [{ type: "draw", areas: [], texts: [], drawings: [], loose }] });
  }
  return commands;
}

/** Those that are not as the user wants them, as they should be. */
const changed = <T extends { id: string; presence: Presence }>(kind: string, parts: T[], choice: SolderingChoice): T[] =>
  parts.flatMap((part) => {
    const { presence } = part;
    const in_placement = choice.get(`${kind}:${part.id}`) ?? presence.in_placement;
    return in_placement === presence.in_placement ? [] : [{ ...part, presence: { ...presence, in_placement } }];
  });
