import { fireEvent, screen } from "@testing-library/react";
import { expect, it } from "vitest";

import { onlyElectronics, startWithFlatView } from "../../test/support/app";
import { shownCircuit } from "../../test/support/drawing";
import { drawAtOnce, lendRenderer, picture } from "../../test/support/flat";
import { key, mouseOver } from "../../test/support/mouse";
import { settle } from "../../test/support/open";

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
