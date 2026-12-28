import { fireEvent, screen } from "@testing-library/react";
import { vi } from "vitest";

import { createWasmRenderer } from "../../src/shared/renderer/wasm";
import { openBoard } from "./boardPage";
import type { FakeFlatRenderer } from "./fakeFlatRenderer";
import { FakeRenderer } from "./fakeRenderer";
import { lendRenderer } from "./flat";
import { settle } from "./open";

type Place = Pick<typeof screen, "getByRole">;

/** Every 3D view gets a renderer from now on. They are listed in the order in which the views are opened. */
export function lendSpaces(): FakeRenderer[] {
  const spaces: FakeRenderer[] = [];
  vi.mocked(createWasmRenderer).mockImplementation(() => {
    const renderer = new FakeRenderer();
    spaces.push(renderer);
    return Promise.resolve(renderer);
  });
  return spaces;
}

/** Uses the switch of a board. */
export async function turn(look: "2D" | "3D", place: Place = screen): Promise<void> {
  fireEvent.click(place.getByRole("button", { name: look }));
  await settle();
  await settle();
}

/** Turns to the flat picture, which gets another renderer each time. */
export async function backToFlat(): Promise<FakeFlatRenderer> {
  const renderer = lendRenderer();
  await turn("2D");
  return renderer;
}

/** The board of the sample in 3D, with its tools, lists and details. */
export async function openInSpace(...prepare: Parameters<typeof openBoard>) {
  const spaces = lendSpaces();
  const opened = await openBoard(...prepare);
  await turn("3D");
  const [space] = spaces;
  if (!space) throw new Error("The board is not shown in 3D.");
  const click = async (body: string | undefined, init: object = {}) => {
    space.under = body === undefined ? undefined : { body, kind: "face", index: 1 };
    const pane = screen.getByRole("application", { name: "3D view" });
    fireEvent.pointerDown(pane, { button: 0, clientX: 100, clientY: 100 });
    fireEvent.pointerUp(pane, { button: 0, clientX: 100, clientY: 100, ...init });
    await settle();
  };
  return {
    ...opened,
    space,
    spaces,
    click,
    lit: () => litIn(space),
  };
}

/** The bodies that are lit as a whole because they are selected. */
export const litIn = (renderer: FakeRenderer): string[] =>
  ((renderer.last("setHighlight")?.[1] ?? []) as { body: string; kind: string }[])
    .filter(({ kind }) => kind === "body")
    .map(({ body }) => body);
