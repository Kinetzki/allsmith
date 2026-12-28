import { fireEvent, render, screen } from "@testing-library/react";
import { vi } from "vitest";

import type { FakeBackend } from "../../src/dev/fakeBackend";
import { BoardPane, BoardPanel, BoardToolbar, BoardTree } from "../../src/features/board";
import { CircuitPane, CircuitPanel, CircuitToolbar, CircuitTree } from "../../src/features/circuit";
import { LibraryWindow } from "../../src/features/library";
import { ViewportPane } from "../../src/features/viewport";
import type { Project, ProjectPart } from "../../src/shared/contract";
import { boardOf, circuitOf } from "../../src/shared/model/lookup";
import { createWasmFlatRenderer } from "../../src/shared/renderer/wasm";
import { useProject } from "../../src/shared/state/session";
import { type DocumentRef, openDocument, useDocument } from "../../src/shared/state/workspace";
import { electronics } from "./electronics";
import { FakeFlatRenderer, sceneOf } from "./fakeFlatRenderer";
import { openSample, settle } from "./open";

/** Frames run at once, so that a test sees what was drawn. */
export function drawAtOnce(): void {
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((draw) => {
    queueMicrotask(() => draw(0));
    return 1;
  });
}

/** The next view for pages and boards gets this renderer. */
export function lendRenderer(renderer = new FakeFlatRenderer()): FakeFlatRenderer {
  vi.mocked(createWasmFlatRenderer).mockResolvedValueOnce(renderer);
  return renderer;
}

/** Gives each page and board a picture of one piece. */
export function drawScenes(fake: FakeBackend, mark = "1"): void {
  const { circuits, boards } = fake.project;
  for (const { id } of [...circuits.flatMap(({ pages }) => pages), ...boards]) {
    fake.flatScenes.set(id, sceneOf({ picture: mark }));
  }
}

export async function openElectronics(prepare: (project: Project) => void = () => undefined): Promise<FakeBackend> {
  const fake = await openSample((project) => {
    Object.assign(project, electronics());
    prepare(project);
  });
  drawScenes(fake);
  drawLibrary(fake);
  return fake;
}

/**
 * Pictures of one piece, named for the symbol or footprint with its unit. The mark says how it was drawn, or which
 * revision of the project it belongs to.
 */
export function drawLibrary(fake: FakeBackend): void {
  fake.on("library_scene", ({ name, unit, turn, mirrored }) =>
    sceneOf({ [`${String(name)} ${String(unit)}`]: `${String(turn)}${mirrored ? " mirrored" : ""}` }),
  );
  fake.on("library_part_scene", ({ part, unit }) => {
    const { type, ...ids } = part as ProjectPart;
    return sceneOf({ [`${type} ${Object.values(ids).join()} ${String(unit)}`]: String(fake.revision) });
  });
}

function Document() {
  const project = useProject();
  const document = useDocument();
  const circuit = circuitOf(project, document);
  const board = boardOf(project, document);
  if (project && circuit) {
    return (
      <>
        <CircuitToolbar project={project} circuit={circuit} />
        <CircuitTree project={project} circuit={circuit} />
        <CircuitPane project={project} circuit={circuit} />
        <CircuitPanel project={project} circuit={circuit} />
        <LibraryWindow onLeftOut={() => undefined} />
      </>
    );
  }
  if (!project || !board) return null;
  return (
    <>
      <BoardToolbar project={project} board={board} />
      <BoardTree project={project} board={board} />
      <BoardPane
        project={project}
        board={board}
        inSpace={(controls) => <ViewportPane document={{ type: "board", id: board.id }} controls={controls} />}
      />
      <BoardPanel project={project} board={board} />
      <LibraryWindow onLeftOut={() => undefined} />
    </>
  );
}

/** Opens a circuit or board of the sample with its picture and its details. */
export async function open(document: DocumentRef, prepare?: (project: Project) => void) {
  drawAtOnce();
  const renderer = lendRenderer();
  const fake = await openElectronics(prepare);
  openDocument(document);
  const view = render(<Document />);
  await settle();
  await settle();
  return { fake, renderer, view };
}

/** The open page or board, but not a picture in the library window. */
export const picture = (): HTMLElement => {
  const [first] = screen.getAllByRole("application");
  if (!first) throw new Error("Nothing is shown.");
  return first;
};

/** Clicks what the renderer says is there. */
export async function click(renderer: FakeFlatRenderer, item: string | undefined, init: object = {}): Promise<void> {
  renderer.under = item ? [item] : [];
  fireEvent.pointerDown(picture(), { button: 0, clientX: 100, clientY: 100 });
  fireEvent.mouseDown(picture(), { button: 0, clientX: 100, clientY: 100, detail: 1 });
  fireEvent.pointerUp(picture(), { button: 0, clientX: 100, clientY: 100, ...init });
  await settle();
}

/** What the panel says, as pairs of name and value. */
export const facts = (): string[][] =>
  [...document.querySelectorAll("dt")].map((name) => [name.textContent, name.nextElementSibling?.textContent ?? ""]);

/** What stands in the fields of the details, as pairs of name and content, or whether they are ticked. */
export const fields = (): [string, string | boolean][] =>
  [...document.querySelectorAll<Field>(".fl-form :is(input, textarea, select)")].flatMap((field) => {
    const name = field.labels?.[0]?.textContent;
    return name ? [[name, contentOf(field)]] : [];
  });

type Field = HTMLInputElement | HTMLTextAreaElement | HTMLSelectElement;

function contentOf(field: Field): string | boolean {
  if (field instanceof HTMLSelectElement) return field.selectedOptions[0]?.text ?? "";
  return field instanceof HTMLInputElement && field.type === "checkbox" ? field.checked : field.value;
}

const rowsOfList = () => [...document.querySelectorAll(".fl-components button:not(.ui-button)")];

/** The references in the list of components, from top to bottom. */
export const listed = (): string[] => rowsOfList().map(({ textContent }) => textContent);

/** Those of them that are marked as selected. */
export const marked = (): string[] =>
  rowsOfList().flatMap((row) => (row.getAttribute("aria-current") === "true" ? [row.textContent] : []));
