import { fireEvent, screen, within } from "@testing-library/react";
import { expect, it } from "vitest";

import { answer, dialog, onlyElectronics, startWithFlatView, text } from "../../test/support/app";
import { shownCircuit } from "../../test/support/drawing";
import { drawAtOnce, lendRenderer, picture } from "../../test/support/flat";
import { submit } from "../../test/support/form";
import { takeFromLibrary } from "../../test/support/library";
import { key, mouseOver } from "../../test/support/mouse";
import { settle } from "../../test/support/open";
import type { CircuitStep } from "../shared/contract";

it("T-LIBRARYUI-01: what the user finds and takes in the library follows the pointer on the page", async () => {
  drawAtOnce();
  const { renderer } = await startWithFlatView(onlyElectronics());
  const mouse = mouseOver(renderer);
  const preview = lendRenderer();
  await key("a");
  await settle();
  const field = screen.getByRole("combobox", { name: "Search" });
  expect(document.activeElement).toBe(field);
  fireEvent.change(field, { target: { value: "capacitor" } });
  await new Promise((resolve) => setTimeout(resolve, 170));
  await settle();
  expect(preview.marks()).toEqual({ "Device:C 1": "0" });
  fireEvent.keyDown(field, { key: "Enter" });
  await settle();
  await settle();
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(preview.isFree).toBe(true);

  mouse.move([50.7, 50.9]);
  expect(renderer.preview).toEqual({ "Device:C 1": "0" });
  expect(renderer.last("placePreview")).toEqual([50.8, 50.8, 0, false, 0, 0]);
  expect(picture().textContent).toContain("Click where C goes.");
  await mouse.click([50.7, 50.9]);
  expect(shownCircuit().components.at(-1)).toMatchObject({ reference: "C1", units: [{ at: [50.8, 50.8] }] });
});

it("T-CIRCUITUI-13: says when a part has come without its simulation model, and why if the user asks", async () => {
  drawAtOnce();
  const { fake, renderer } = await startWithFlatView(onlyElectronics());
  const mouse = mouseOver(renderer);
  lendRenderer();
  await key("a");
  await settle();
  await settle();
  await takeFromLibrary();
  await mouse.click([50.7, 50.9]);
  expect(screen.queryByRole("alert")).toBeNull();

  const left_out = [{ file: "diodes.lib", what: "a model for noise", count: 1, line: 7 }];
  fake.on("change_draft", ({ circuit, steps }) => ({
    ...fake.draft("user", circuit as string, steps as CircuitStep[], "Place component"),
    left_out,
  }));
  await mouse.click([70.7, 50.9]);
  expect(shownCircuit().components).toHaveLength(5);
  expect(text("alert")).toContain("The part has come without its simulation model, because that cannot be used.");
  expect(screen.queryByRole("dialog")).toBeNull();
  await submit("Show why");
  const cells = within(dialog()).getAllByRole("cell");
  expect(cells.map(({ textContent }) => textContent)).toEqual(["a model for noise", "1", "diodes.lib, line 7"]);
  await answer("Close");
  expect([screen.queryByRole("dialog"), screen.queryByRole("alert")]).toEqual([null, null]);
});
