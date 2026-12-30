import type {
  AddedParts,
  AssemblyId,
  CircuitId,
  ErrorCode,
  Exported,
  ExportFormat,
  ExportItem,
  FeatureId,
  FlatShape,
  JobId,
  LeftOut,
  ModelRef,
  PartId,
  Recorded,
} from "../shared/contract";
import { backend } from "../shared/ipc/backend";
import { type Failure, toFailure } from "../shared/ipc/failure";
import { selection } from "../shared/state/selection";
import { importStep, openKicad, session } from "../shared/state/session";
import { type DocumentRef, isOpenDocument, openDocument, startTask, workspace } from "../shared/state/workspace";
import { countsInWords, namesInWords } from "../shared/units/count";
import { formatLengthWithUnit } from "../shared/units/length";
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

/** Also says what is not in the file as it is in the project, and leads to such components of its boards. */
function informModel({ type, id }: ModelRef, exported: Exported): void {
  const { path, boxes, unknown_heights } = exported;
  const hasOtherShapes = type === "assembly" && boxes.length + unknown_heights.length > 0;
  const remarks = [hasOtherShapes && missingShapes(boxes.length, unknown_heights.length), missingSteps([exported])];
  const said = remarks.filter(Boolean).join(" ");
  if (!said) return informExported(path);
  const tell = unknown_heights.length > 0 ? warn : inform;
  tell(`Exported to ${path}. ${said}`, hasOtherShapes ? showBoxes(id) : undefined);
}

type OfParts = Pick<Exported, "switched_off">;

function informOfParts(said: string, exported: OfParts[]): void {
  const missing = missingSteps(exported);
  inform(missing ? `${said}. ${missing}` : said);
}

/** Nothing is wrong with a step that is switched off, but it is easily forgotten (A722). */
function missingSteps(exported: OfParts[]): string {
  const names = exported.flatMap(({ switched_off }) => switched_off).map(({ part, feature }) => `${feature} of ${part}`);
  return names.length > 0 ? `${namesInWords(names)} ${names.length === 1 ? "is" : "are"} switched off.` : "";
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
    const written = await exportFolder(
      "The STL files are not saved yet",
      () => writeStlFiles(parts),
      () => backend.exchange.exportAll(parts.map((id): ExportItem => ({ type: "part", id })), "stl"),
    );
    if (!written) return;
    informOfParts(`Exported ${countsInWords([[parts.length, "STL file"]])} to ${written.folder}`, written.exported);
  });

/** One file with all these parts in it, each with its name (A771). */
export const writePrintingFile = (parts: PartId[]): Promise<void> =>
  attempt(async () => {
    const written = await backend.exchange.exportPrinting(parts);
    if (!written) return;
    informOfParts(`Exported ${countsInWords([[written.parts.length, "part"]])} to ${written.path}`, [written]);
  });

/** Writes what is selected of a part for a laser cutter, at its true size (D155). */
export async function exportSelected(part: PartId): Promise<void> {
  const shape = selectedIn(part);
  if (shape) return exportCutting(shape);
  warn("Select a flat face of the part, or a sketch in the list of steps, and choose this again.");
}

export const exportSketch = (part: PartId, sketch: FeatureId) => exportCutting({ type: "sketch", part, sketch });

const exportCutting = (shape: FlatShape): Promise<void> =>
  attempt(async () => {
    const written = await backend.exchange.exportCutting(shape);
    if (!written) return;
    const units = session.get().snapshot?.project.units ?? "millimeters";
    const size = written.size.map((length) => formatLengthWithUnit(length, units)).join(" × ");
    // Cutting services ask for the unit, because many files do not name it.
    const about = `The shape is ${size}, and the file is in millimetres.`;
    inform([`Exported to ${written.path}.`, about, missingSteps([written])].filter(Boolean).join(" "));
  });

/** The sketch that is open, the only selected face if it is flat, or the selected sketch. */
function selectedIn(part: PartId): FlatShape | null {
  const { task } = workspace.get();
  if (task.type === "sketch") return { type: "sketch", part, sketch: task.feature };
  const { shapes, feature } = selection.get();
  const [shape, ...others] = shapes;
  if (shape && others.length === 0 && "surface" in shape.info && shape.info.surface === "plane") {
    return { type: "face", part, face: shape.info.reference };
  }
  const steps = session.get().snapshot?.project.parts.find(({ id }) => id === part)?.features;
  const isSketch = steps?.some(({ id, kind }) => id === feature && kind.type === "sketch");
  return feature && isSketch ? { type: "sketch", part, sketch: feature } : null;
}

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
export async function exportFolder<T>(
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
