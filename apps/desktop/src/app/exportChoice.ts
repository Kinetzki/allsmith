import type { Command, ExportItem } from "../shared/contract";
import { applyToLatest, session } from "../shared/state/session";

type Exportable = ExportItem["type"];

const STEPS = { part: "Choose parts for STL files", board: "Choose boards to export" } as const;

/**
 * Which parts or boards get files when several are exported at once. Only those that the project has otherwise. The
 * project keeps it (D126, D127).
 */
export const chooseForExport = (type: Exportable, choice: ReadonlyMap<string, boolean>): Promise<void> =>
  applyToLatest(() => [true, false].flatMap((chosen) => changeTo(chosen, type, choice)), STEPS[type]);

function changeTo(chosen: boolean, type: Exportable, choice: ReadonlyMap<string, boolean>): Command[] {
  const project = session.get().snapshot?.project;
  const all = (type === "part" ? project?.parts : project?.boards) ?? [];
  const items = all.filter(({ id }) => choice.get(id) === chosen).map(({ id }): ExportItem => ({ type, id }));
  return items.length > 0 ? [{ type: "choose_for_export", items, chosen }] : [];
}
