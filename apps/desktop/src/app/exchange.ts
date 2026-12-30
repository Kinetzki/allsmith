import type {
  AddedParts,
  AssemblyId,
  BoardId,
  CircuitId,
  ErrorCode,
  Exported,
  ExportFormat,
  JobId,
  LeftOut,
  ModelRef,
  PartId,
  Problem,
  Recorded,
} from "../shared/contract";
import { backend } from "../shared/ipc/backend";
import { type Failure, toFailure } from "../shared/ipc/failure";
import { formatCopper } from "../shared/model/copper";
import { importStep, openKicad, session } from "../shared/state/session";
import { type DocumentRef, isOpenDocument, openDocument, startTask, workspace } from "../shared/state/workspace";
import { countsInWords } from "../shared/units/count";
import { copperInWords, sidesOf } from "./copperToOrder";
import { createProject } from "./projects";
import { ask, attempt, closeQuestionOf, type ElectronicsRef, inform, type NoticeAction, warn } from "./shell";

/** The document as something with solid bodies, if it is that. */
export function modelOf(document: DocumentRef): ModelRef | null {
  switch (document.type) {
    case "part":
    case "assembly":
      return document;
    case "drawing":
    case "circuit":
    case "board":
    case "symbol":
    case "footprint":
    case "simulation_model":
      return null;
  }
}

export const exportModel = (model: ModelRef, format: ExportFormat) =>
  attempt(async () => {
    const exported = await backend.exchange.exportTo({ type: "model", id: model }, format);
    if (exported) informModel(model, exported);
  });

/** Also says which components of its boards are not in the file as they are, and leads to them. */
function informModel({ type, id }: ModelRef, { path, boxes, unknown_heights }: Exported): void {
  if (type === "part" || boxes.length + unknown_heights.length === 0) return informExported(path);
  const tell = unknown_heights.length > 0 ? warn : inform;
  tell(`Exported to ${path}. ${missingShapes(boxes.length, unknown_heights.length)}`, showBoxes(id));
}

function missingShapes(boxes: number, missing: number): string {
  const areBoxes = `${countsInWords([[boxes, "component"]])} ${boxes === 1 ? "is a simple body" : "are simple bodies"}`;
  const areMissing = `of unknown height ${missing === 1 ? "is" : "are"} missing in the file.`;
  if (missing === 0) return `${areBoxes}.`;
  if (boxes === 0) return `${countsInWords([[missing, "component"]])} ${areMissing}`;
  return `${areBoxes}, ${missing} ${areMissing}`;
}

const showBoxes = (assembly: AssemblyId): NoticeAction => ({
  label: "Show the list",
  run: () => {
    // It may have been deleted since the export.
    if (!session.get().snapshot?.project.assemblies.some(({ id }) => id === assembly)) return;
    if (!isOpenDocument(assembly)) openDocument({ type: "assembly", id: assembly });
    startTask({ type: "boxed_components" });
  },
});

/** Asks for a folder, and writes a file for each of these parts into it (D126). */
export const writeStlFiles = (parts: PartId[]): Promise<void> =>
  attempt(async () => {
    const folder = await exportFolder(
      "The STL files are not saved yet",
      () => writeStlFiles(parts),
      () => backend.exchange.exportParts(parts),
    );
    if (folder) inform(`Exported ${countsInWords([[parts.length, "STL file"]])} to ${folder}`);
  });

/** All pages of the schematic. */
export const exportSchematic = (circuit: CircuitId) =>
  attempt(async () => {
    const exported = await backend.exchange.exportTo({ type: "circuit", id: circuit }, "pdf");
    if (exported) informExported(exported.path);
  });

/** The numbers behind the curves of a simulation, for a spreadsheet. */
export const exportCurves = (job: JobId, of: Recorded[], part: [from: number, to: number] | null) =>
  attempt(async () => {
    const path = await backend.simulation.exportCurves(job, of, part);
    if (path !== null) informExported(path);
  });

/** What another folder or another name for it can put right. */
const ABOUT_THE_FOLDER: readonly ErrorCode[] = ["FILE_EXISTS", "INVALID_ARGS", "SAVE_FAILED"];

/** When only the folder is refused, the user can `retry` with another one. */
async function exportFolder<T>(
  title: string,
  retry: () => Promise<void>,
  exportIt: () => Promise<T | null>,
): Promise<T | null> {
  try {
    const exported = await exportIt();
    if (exported) closeQuestionOf("folder_refused");
    return exported;
  } catch (cause) {
    const failure = toFailure(cause);
    if (!isAboutTheFolder(failure)) {
      closeQuestionOf("folder_refused");
      throw cause;
    }
    ask({ type: "folder_refused", title, failure, retry });
    return null;
  }
}

/** A component or a part can be refused with the same code as a folder, and is named then. */
const isAboutTheFolder = ({ code, details }: Failure): boolean =>
  ABOUT_THE_FOLDER.includes(code) &&
  !(typeof details === "object" && details !== null && ("reference" in details || "target" in details));

/** A circuit and its board become one KiCad project, whichever of the two it is. */
export const saveAsKicad = (target: ElectronicsRef): Promise<void> =>
  attempt(async () => {
    const exported = await exportFolder(
      "The KiCad project is not saved yet",
      () => saveAsKicad(target),
      () => backend.exchange.exportTo(target, "kicad"),
    );
    if (!exported) return;
    const { path, left_out } = exported;
    if (left_out.length > 0) return ask({ type: "left_out_for_kicad", path, left_out });
    inform(`The KiCad project is saved in ${path}`);
  });

/** Makes the files that a manufacturer needs. When the board has errors, the user decides. */
export const exportFactoryFiles = (board: BoardId, despiteProblems = false): Promise<void> =>
  attempt(() =>
    askAboutErrors(board, () => exportFactoryFiles(board, true), async () => {
      const exported = await backend.exchange.exportTo({ type: "board", id: board }, "fabrication", despiteProblems);
      if (exported) informToOrder(exported);
    }),
  );

/** The factory files name the thickness of the copper, but it is chosen with the order (D123). */
function informToOrder({ path, copper }: Exported): void {
  if (!copper) return informExported(path);
  const toOrder = copperInWords(sidesOf(copper), ({ thickness }) => formatCopper(thickness));
  inform(`Exported to ${path}. Order the board with ${toOrder}.`);
}

/** The same for JLCPCB, which solders the parts as well. The user chooses first which ones (D125). */
export const exportForJlcpcb = (board: BoardId, despiteProblems = false): Promise<void> =>
  attempt(() =>
    askAboutErrors(board, () => exportForJlcpcb(board, true), async () => {
      const kinds = await backend.query.jlcpcbKinds(board, despiteProblems);
      const goOn = () => writeForJlcpcb(board, despiteProblems);
      if (kinds.length === 0) return goOn();
      ask({ type: "parts_for_jlcpcb", board, kinds, goOn });
    }),
  );

const writeForJlcpcb = (board: BoardId, despiteProblems: boolean): Promise<void> =>
  attempt(() =>
    askAboutErrors(board, () => writeForJlcpcb(board, true), async () => {
      const exported = await exportFolder(
        "The files for JLCPCB are not saved yet",
        () => writeForJlcpcb(board, despiteProblems),
        () => backend.exchange.exportTo({ type: "board", id: board }, "jlcpcb", despiteProblems),
      );
      if (!exported) return;
      const { path, without_number, by_hand, copper, too_fine } = exported;
      ask({ type: "files_for_jlcpcb", path, without_number, by_hand, copper, too_fine });
    }),
  );

async function askAboutErrors(
  board: BoardId,
  exportAnyway: () => Promise<void>,
  work: () => Promise<void>,
): Promise<void> {
  try {
    await work();
  } catch (cause) {
    const { code, details } = toFailure(cause);
    if (code !== "BOARD_HAS_PROBLEMS" || !areErrors(details)) throw cause;
    ask({ type: "board_problems", board, ...details, exportAnyway });
  }
}

/** What the app says about a refused board: how many errors it has, and the first of them. */
const areErrors = (details: unknown): details is { total: number; problems: Problem[] } =>
  typeof details === "object" &&
  details !== null &&
  "total" in details &&
  "problems" in details &&
  Array.isArray(details.problems);

export const informExported = (path: string) => inform(`Exported to ${path}`);

/** Says as well what a part has taken along. */
export function informAdded({ names, simulation_model, models_differ, model_of_old_value }: AddedParts): void {
  const added = `${names.join(" and its footprint ")} ${names.length > 1 ? "are" : "is"} in your library now`;
  if (models_differ) {
    const why = "without a simulation model, because its components have different ones";
    warn(`${added}, but ${why}. To keep a model, add its component instead.`);
  } else if (model_of_old_value) {
    const why = "without its simulation model, because that was chosen for another value";
    warn(`${added}, but ${why}. If it fits, keep it in the details of the component and add the part again.`);
  } else {
    inform(simulation_model ? `${added}, with the simulation model ${simulation_model}.` : `${added}.`);
  }
}

/** Does not come in between, because the user may be about to place the next part. */
export const warnWithoutModel = (left_out: LeftOut[]) =>
  warn("The part has come without its simulation model, because that cannot be used.", {
    label: "Show why",
    run: () => ask({ type: "models_left_out", left_out }),
  });

/** Shows what `bring` brought, unless the user has gone on to something else meanwhile. */
async function showNew(bring: () => Promise<DocumentRef | null>): Promise<void> {
  const { document } = workspace.get();
  const created = await bring();
  const { document: current, task } = workspace.get();
  if (created && current === document && task.type === "none") openDocument(created);
}

export const importFile = (part: PartId | null) =>
  attempt(() =>
    showNew(async () => {
      const outcome = await importStep(part);
      const created = outcome?.changed.find((item) => item.type === "part");
      return created ? { type: "part", id: created.id } : null;
    }),
  );

export const openKicadProject = () =>
  attempt(() =>
    showNew(async () => {
      const opened = await openKicad();
      if (!opened) return null;
      const { circuit, board, left_out, differences } = opened;
      if (left_out.length > 0 || differences.length > 0) {
        ask({ type: "kicad_remarks", remarks: { left_out, differences } });
      } else inform("The KiCad project is open. Nothing was left out.");
      if (circuit) return { type: "circuit", id: circuit };
      return board ? { type: "board", id: board } : null;
    }),
  );

/** What comes from KiCad is added to a project, so there has to be one first (A152). */
export async function openKicadInNewProject(): Promise<void> {
  await createProject();
  if (session.get().project) await openKicadProject();
}
