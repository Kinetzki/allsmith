import type { Lifted, LooseLine } from "../../shared/contract";
import { snapped } from "../../shared/flat/grid";
import { IDLE, type Load, putDown, type Subjects, type Tether, type Wanted } from "../../shared/flat/selecting";
import type { Color } from "../../shared/flat/tool";
import { backend } from "../../shared/ipc/backend";
import { toFailure } from "../../shared/ipc/failure";
import { tellOverBoard } from "./changes";
import { editor, SELECT } from "./editor";
import type { OpenBoard } from "./model/open";
import type { Reaching } from "./tools/select";

/** As the app draws open connections. */
const OPEN_CONNECTION: Color = [0, 97, 112, 255];

/** Asks the app where things lie and what they are connected to, and then takes them up. */
export async function reach(open: OpenBoard, wanted: Wanted, subjects: Subjects): Promise<void> {
  const { items } = wanted;
  editor.set({ tool: { type: "select", doing: { type: "reaching", ...wanted } }, note: undefined });
  try {
    const lifted = await backend.query.lifted(open.board.id, items);
    const reaching = reachingFor(items);
    if (reaching) takeUp(open, reaching, lifted, subjects);
  } catch (cause) {
    if (!reachingFor(items)) return;
    editor.set({ tool: SELECT });
    tellOverBoard(open.board.id, toFailure(cause));
  }
}

/** What the user is reaching for, unless that is something else by now. */
function reachingFor(items: string[]): Reaching | undefined {
  const { tool } = editor.get();
  if (tool.type !== "select" || tool.doing.type !== "reaching") return undefined;
  return tool.doing.items === items ? tool.doing : undefined;
}

function takeUp({ view, grid }: OpenBoard, reaching: Reaching, lifted: Lifted, subjects: Subjects): void {
  const { items, from, hold, isDragged, inPlace, end } = reaching;
  const load: Load = {
    items,
    lifted: subjects.withParts(items),
    from,
    anchor: lifted.at,
    around: items.length === 1 ? lifted.at : snapped(lifted.middle, grid),
    tethers: view.open_connections ? lifted.lines.map(tetherOf) : [],
  };
  if (!inPlace && !end) {
    editor.set({ tool: { type: "select", doing: { type: "carrying", load, hold, isDragged } } });
    return;
  }
  editor.set({ tool: { type: "select", doing: IDLE } });
  if (inPlace) void subjects.move({ items, by: [0, 0], hold, around: load.around }, inPlace);
  else if (end) void putDown(load, hold, end, subjects);
}

const tetherOf = ({ from, to, moves }: LooseLine): Tether => ({
  line: { from, to, width: 0, color: OPEN_CONNECTION },
  moves,
});
