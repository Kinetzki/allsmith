import { screen, within } from "@testing-library/react";

import type { Project } from "../../src/shared/contract";
import { shownCircuit } from "./drawing";
import { CIRCUIT } from "./electronics";
import type { FakeFlatRenderer } from "./fakeFlatRenderer";
import { open } from "./flat";
import { standOnGrid } from "./handling";
import { mouseOver } from "./mouse";

/** Opens the main page of the sample and puts a mouse over it. R1 and R2 stand on the grid. */
export async function openPage(prepare: (project: Project) => void = () => undefined) {
  const opened = await open(CIRCUIT, (project) => {
    standOnGrid(project);
    prepare(project);
  });
  return { ...opened, mouse: mouseOver(opened.renderer) };
}

/** The main page as the window has it. */
export const mainPage = () => shownCircuit().pages[0];

/** Which tool the toolbar shows as the open one. */
export const openTool = () =>
  within(screen.getByRole("toolbar"))
    .getAllByRole("button")
    .filter((button) => button.getAttribute("aria-pressed") === "true")
    .map(({ textContent }) => textContent);

/** The words that follow the pointer. */
export const shownWords = () => [...document.querySelectorAll(".fl-words")].map(({ textContent }) => textContent);

/** How many lines lie over the picture. */
export const countGuides = (renderer: FakeFlatRenderer): number =>
  [...((renderer.last("setGuides")?.[1] as Uint32Array | undefined) ?? [])].reduce((sum, count) => sum + count, 0);
