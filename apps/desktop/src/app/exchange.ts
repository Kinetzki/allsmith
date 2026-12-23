import type { DocumentRef } from "../shared/state/workspace";
import type { ExportFormat, PartId } from "../shared/contract";
import { backend } from "../shared/ipc/backend";
import { importStep } from "../shared/state/session";
import { openDocument, workspace } from "../shared/state/workspace";
import { attempt, inform } from "./shell";

export const exportModel = (document: Extract<DocumentRef, { type: "part" | "assembly" }>, format: ExportFormat) =>
  attempt(async () => {
    const path = await backend.exchange.exportTo({ type: "model", id: document }, format);
    if (path) informExported(path);
  });

export const informExported = (path: string) => inform(`Exported to ${path}`);

/** Shows the imported part, unless the user has gone on to something else meanwhile. */
export const importFile = (part: PartId | null) =>
  attempt(async () => {
    const { document } = workspace.get();
    const outcome = await importStep(part);
    const created = outcome?.changed.find((item) => item.type === "part");
    const { document: current, task } = workspace.get();
    if (created && current === document && task.type === "none") openDocument({ type: "part", id: created.id });
  });
