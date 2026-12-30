import { bringToTop, isBoardInUse, lookIn, turnBoard } from "../features/board";
import { isCircuitInUse, openPage, openPageOf } from "../features/circuit";
import { isDrawingInUse, selectedOnDrawing } from "../features/drawing";
import type { AgentQuestion, ShownPane, ToShow, WindowAnswer, WindowState } from "../shared/contract";
import { backend } from "../shared/ipc/backend";
import { circuitOf } from "../shared/model/lookup";
import { type PaneId, panesIn } from "../shared/model/paneLayout";
import { itemsOf, type ProjectItem } from "../shared/model/projectItems";
import { itemSelection, showItems } from "../shared/state/itemSelection";
import { selectFeature, selection } from "../shared/state/selection";
import { session } from "../shared/state/session";
import { documentIn, openDocument, type Task, workspace } from "../shared/state/workspace";
import { isTyping } from "../shared/ui";
import { hasFollowedAgent } from "./projects";
import { shell } from "./shell";

/** What an agent asks of the window. It neither takes something out of the user's hands nor changes the project. */
export async function answerAgent({ number, question }: AgentQuestion): Promise<void> {
  await hasFollowedAgent();
  await backend.agent.answer(number, question.type === "state" ? stateNow() : await show(question.wanted));
}

const stateNow = (): WindowAnswer => ({ type: "state", state: windowState() });

function windowState(): WindowState {
  const state = workspace.get();
  const project = session.get().snapshot?.project ?? null;
  const circuit = circuitOf(project, state.document);
  const others = panesIn(state.layout).filter((pane) => pane !== state.active);
  const shown = (pane: PaneId, page: ShownPane["page"]): ShownPane => {
    const document = documentIn(state, pane);
    return { document, page, view: document?.type === "board" ? lookIn(pane, document.id) : null };
  };
  const { feature, shapes, component } = selection.get();
  const drawn = selectedOnDrawing();
  return {
    panes: [
      shown(state.active, (circuit && openPageOf(circuit)?.id) ?? null),
      ...others.map((pane) => shown(pane, null)),
    ],
    selected: {
      items: [...itemSelection.get().selected, ...(drawn ? [`${drawn.type}:${drawn.id}`] : [])],
      feature,
      shapes: shapes.map(({ instance, info }) => ({ instance, reference: info.reference })),
      component,
    },
    busy_with: busyWith(),
    settings_open: areSettingsOpen(),
  };
}

const areSettingsOpen = () => shell.get().question?.type === "settings";

/** The others only show something. */
const WORK: Partial<Record<Task["type"], string>> = {
  new_sketch: "a sketch",
  sketch: "a sketch",
  add_feature: "a step of a part",
  edit_feature: "a step of a part",
  insert_part: "an instance in an assembly",
  insert_board: "an instance in an assembly",
  place_instance: "an instance in an assembly",
  exchange_part: "an instance in an assembly",
  repeat_instance: "an instance in an assembly",
  add_joint: "a joint",
  edit_joint: "a joint",
};

function busyWith(): string | null {
  if (areSettingsOpen()) return "the settings";
  if (document.querySelector("dialog[open]")) return "a question or a dialog";
  if (shell.get().isSwitching) return "another project that is being opened";
  if (isBoardInUse() || isCircuitInUse() || isDrawingInUse()) return "a tool on a board, page or drawing";
  // While another program has the focus, whatever was typed here has been taken over.
  if (document.hasFocus() && isTyping(document.activeElement)) return "a field that they type in";
  return WORK[workspace.get().task.type] ?? null;
}

async function show({ revision, document, page, view, feature, items, layer, place }: ToShow): Promise<WindowAnswer> {
  await caughtUp(revision);
  const busy = busyWith();
  if (busy) return { type: "busy", with: busy };
  const project = session.get().snapshot?.project;
  const isThere =
    project && document.type !== "project" && itemsOf(project, document.type).some(({ id }) => id === document.id);
  if (!isThere) return { type: "gone" };
  // To open it again would clear what the user has selected in it.
  if (!isOpen(document)) openDocument(document);
  if (page !== null) openPage(document.id, page);
  if (view !== null) turnBoard(document.id, view);
  if (layer !== null) bringToTop(document.id, layer);
  if (feature !== null) selectFeature(feature);
  const sought = place && { at: place.at, radius: place.radius, isClose: place.is_close };
  if (sought || items.length > 0) showItems(items, sought);
  return { type: "shown" };
}

function isOpen({ type, id }: ProjectItem): boolean {
  const open = workspace.get().document;
  return open?.type === type && open.id === id;
}

/** Resolves when the window knows this revision, because an agent can ask before the window has heard of its change. */
function caughtUp(revision: number): Promise<void> {
  return new Promise((resolve) => {
    const look = () => {
      const { snapshot } = session.get();
      if (snapshot && snapshot.revision < revision) return;
      stop();
      resolve();
    };
    const stop = session.subscribe(look);
    look();
  });
}
