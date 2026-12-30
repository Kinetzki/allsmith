import { render } from "@testing-library/react";
import { useCallback } from "react";

import type { FakeBackend } from "../../src/dev/fakeBackend";
import { id } from "../../src/dev/sample";
import type { Command, Project, SceneRequest } from "../../src/shared/contract";
import { FlatPane } from "../../src/shared/flat/FlatPane";
import { component, ITEMS } from "./electronics";
import { drawAtOnce, lendRenderer, openElectronics } from "./flat";
import { holdBack } from "./form";
import { settle } from "./open";

export const PAGE = { type: "page", circuit: ITEMS.circuit, page: ITEMS.mainPage } satisfies SceneRequest;
export const BOARD = {
  type: "board",
  board: ITEMS.board,
  view: { layers: ["F.Cu", "B.Cu"], top: "F.Cu", open_connections: true },
} satisfies SceneRequest;

/** Changes how the circuit looks, and its board as well. */
export const ADD_R3: Command = {
  type: "edit_circuit",
  circuit: ITEMS.circuit,
  edits: [{ type: "add_component", component: component(id(514), "R3") }],
};

const WIRES = ["wire:a", "wire:b"];

/** The view alone. The project has only the given items for it. */
export function Pane({ request, items = WIRES, lit }: { request: SceneRequest; items?: string[]; lit?: string[] }) {
  const has = useCallback((item: string) => items.includes(item), [items]);
  return <FlatPane request={request} label="Shown" has={has} lit={lit} emptyHint={undefined} />;
}

export async function show(request: SceneRequest = PAGE, prepare?: (project: Project) => void) {
  drawAtOnce();
  const renderer = lendRenderer();
  const fake = await openElectronics(prepare);
  const view = render(<Pane request={request} />);
  await settle();
  await settle();
  return { fake, renderer, view };
}

/** Holds back all pictures from now on. Each call of the result lets the next one through. */
export const holdBackScenes = (fake: FakeBackend) =>
  holdBack(fake, "flat_scene_changes", ({ request }) => fake.flatScenes.get((request as typeof PAGE).page));

/** Opens the page while its picture is still held back. */
export async function showLater() {
  drawAtOnce();
  const renderer = lendRenderer();
  const fake = await openElectronics();
  const answer = holdBackScenes(fake);
  const view = render(<Pane request={PAGE} />);
  await settle();
  return { fake, renderer, view, answer };
}

/** What the app was asked to draw, with the marks that were known. */
export const asked = (fake: FakeBackend) =>
  fake.calls.filter(({ command }) => command === "flat_scene_changes").map(({ args }) => args);
