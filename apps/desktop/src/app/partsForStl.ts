import type { Command, ExportItem, PartId } from "../shared/contract";
import { applyToLatest, session } from "../shared/state/session";

/** Which parts get an STL file. Only those that the project has otherwise. The project keeps it (D126). */
export const choosePartsForStl = (choice: ReadonlyMap<PartId, boolean>): Promise<void> =>
  applyToLatest(() => [true, false].flatMap((chosen) => changeTo(chosen, choice)), "Choose parts for STL files");

function changeTo(chosen: boolean, choice: ReadonlyMap<PartId, boolean>): Command[] {
  const parts = session.get().snapshot?.project.parts ?? [];
  const items = parts.filter(({ id }) => choice.get(id) === chosen).map(({ id }): ExportItem => ({ type: "part", id }));
  return items.length > 0 ? [{ type: "choose_for_export", items, chosen }] : [];
}
