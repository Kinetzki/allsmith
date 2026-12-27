import { fireEvent, render, screen } from "@testing-library/react";
import { vi } from "vitest";

import { ProjectPartPane, ProjectPartPanel, ProjectPartToolbar } from "../../src/features/library";
import type { AddedParts, LibraryItem, Project } from "../../src/shared/contract";
import type { Failure } from "../../src/shared/ipc/failure";
import { partCopyOf } from "../../src/shared/model/lookup";
import type { ProjectItem } from "../../src/shared/model/projectItems";
import { onAddedToLibrary } from "../../src/shared/state/ownLibrary";
import { useProject } from "../../src/shared/state/session";
import { openDocument, useDocument } from "../../src/shared/state/workspace";
import { drawAtOnce, lendRenderer, openElectronics } from "./flat";
import { settle } from "./open";

const heard = { onAdded: vi.fn<(added: AddedParts) => void>(), onFailure: vi.fn<(failure: Failure) => void>() };
onAddedToLibrary(heard.onAdded);

function Shown() {
  const project = useProject();
  const document = useDocument();
  const item = partCopyOf(project, document);
  if (!project || !item) return null;
  const shown = { project, item, onFailure: heard.onFailure };
  return (
    <div key={document?.id}>
      <ProjectPartToolbar {...shown} />
      <ProjectPartPane {...shown} />
      <ProjectPartPanel {...shown} />
    </div>
  );
}

/** Opens a symbol or footprint of the sample with its picture, its table and its texts. */
export async function openPart(document: ProjectItem, prepare?: (project: Project) => void) {
  heard.onAdded.mockReset();
  heard.onFailure.mockReset();
  drawAtOnce();
  const renderer = lendRenderer();
  const fake = await openElectronics(prepare);
  openDocument(document);
  render(<Shown />);
  await settle();
  await settle();
  return { fake, renderer, ...heard };
}

export const field = (label: string) => screen.getByLabelText<HTMLInputElement>(label);

/** The label of the field that has the focus. */
export const focused = (): string | undefined =>
  document.activeElement instanceof HTMLInputElement
    ? (document.activeElement.labels?.[0]?.textContent ?? document.activeElement.ariaLabel ?? undefined)
    : undefined;

/** Types into a field and leaves it. */
export async function correct(label: string, text: string): Promise<void> {
  fireEvent.change(field(label), { target: { value: text } });
  fireEvent.blur(field(label));
  await settle();
  await settle();
}

/** What stands in the fields of a table, line by line. Asking for roles or labels would take minutes in a long one. */
export const lines = (table: string): string[][] =>
  [...document.querySelectorAll(`table[aria-label="${table}"] tbody tr`)].map((row) =>
    [...row.querySelectorAll<HTMLInputElement | HTMLSelectElement>("input, select")].map(contentOf),
  );

const contentOf = (input: HTMLInputElement | HTMLSelectElement): string =>
  input instanceof HTMLSelectElement ? (input.selectedOptions[0]?.text ?? "") : input.value;

/** Why the app refused what was typed into a field, where it says so. */
export const reasonAt = (label: string): string | undefined => {
  const id = field(label).getAttribute("aria-describedby");
  const note = id ? document.getElementById(id) : null;
  return note?.getAttribute("role") === "alert" ? note.textContent : undefined;
};

/** Puts a part from the stand-in library into the project. */
export const have = (item: LibraryItem, id: string) => (project: Project) => {
  if (item.type === "symbol") project.symbols.push({ ...structuredClone(item.symbol), id });
  else project.footprints.push({ ...structuredClone(item.footprint), id });
};
