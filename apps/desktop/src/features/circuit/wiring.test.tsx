import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { countGuides, mainPage, openPage, openTool, shownWords } from "../../../test/support/circuitPage";
import { draftAs, sentLabels, sentSteps } from "../../../test/support/drawing";
import { ITEMS } from "../../../test/support/electronics";
import { picture } from "../../../test/support/flat";
import { holdBackScenes } from "../../../test/support/flatPane";
import { fill, press, submit } from "../../../test/support/form";
import { key } from "../../../test/support/mouse";
import { settle } from "../../../test/support/open";
import type { CircuitStep, Project } from "../../shared/contract";
import { undo } from "../../shared/state/session";

const PIN_1 = `pin:${ITEMS.r1}:1`;
const WIRE = `wire:${ITEMS.wire}`;

const wire = (...corners: [number, number][]): CircuitStep => ({ type: "add_wires", page: ITEMS.mainPage, wires: [corners] });
const label = (net: string, at: [number, number], turn: 0 | 90 = 0): CircuitStep => ({
  type: "add_labels",
  page: ITEMS.mainPage,
  labels: [{ net, at, turn }],
});

describe("T-CIRCUITUI-01: drawing a wire", () => {
  it("from pin to pin is one change, which undo takes back as one", async () => {
    const { fake, renderer, mouse } = await openPage();
    await key("w");
    await mouse.click([101.6, 105.2], PIN_1);
    mouse.move([114.3, 111.8]);
    // Two legs and the square at the pointer.
    expect(countGuides(renderer)).toBe(2 + 4);
    await mouse.click([114.3, 111.8]);
    expect(sentSteps(fake)).toEqual([]);
    await mouse.click([127, 105.2], `pin:${ITEMS.r2}:1`);

    expect(sentSteps(fake)).toEqual([
      [wire([101.6, 105.41], [114.3, 105.41], [114.3, 111.76], [127, 111.76], [127, 105.41])],
    ]);
    expect(sentLabels(fake)).toEqual(["Draw wire"]);
    expect(mainPage()?.wires).toHaveLength(1 + 4);
    expect(openTool()).toEqual(["Wire"]);
    await act(undo);
    expect(mainPage()?.wires).toHaveLength(1);
  });

  it("stays in sight until the picture has it", async () => {
    const { fake, renderer, mouse } = await openPage();
    const answer = holdBackScenes(fake);
    await key("w");
    await mouse.click([10.16, 10.16]);
    mouse.move([20.32, 10.16]);
    await key("Enter");
    mouse.move([200, 200]);
    // The wire, and the square for the next one.
    expect(countGuides(renderer)).toBe(1 + 4);
    await answer();
    expect(countGuides(renderer)).toBe(4);
  });

  it("ends with a double click, and begins no other one there", async () => {
    const { fake, renderer, mouse } = await openPage();
    await key("w");
    await mouse.click([10.16, 10.16]);
    await mouse.doubleClick([20.32, 20.32]);
    expect(sentSteps(fake)).toEqual([[wire([10.16, 10.16], [20.32, 10.16], [20.32, 20.32])]]);
    mouse.move([40.64, 40.64]);
    expect(countGuides(renderer)).toBe(4);
  });

  it("goes on after the page was moved and zoomed in the middle", async () => {
    const { fake, renderer, mouse } = await openPage();
    await key("w");
    await mouse.click([10.16, 10.16]);
    for (const button of [1, 2]) {
      fireEvent.pointerDown(picture(), { button, clientX: 100, clientY: 100 });
      fireEvent.pointerMove(picture(), { buttons: button === 1 ? 4 : 2, clientX: 130, clientY: 110 });
      fireEvent.pointerUp(picture(), { button, clientX: 130, clientY: 110 });
    }
    fireEvent.wheel(picture(), { deltaY: 200, clientX: 300, clientY: 150 });
    expect([renderer.count("pan"), renderer.count("zoom")]).toEqual([2, 1]);
    mouse.move([20.32, 10.16]);
    await key("Enter");
    expect(sentSteps(fake)).toEqual([[wire([10.16, 10.16], [20.32, 10.16])]]);
  });

  it("is refused with a reason, and can be tried again", async () => {
    const { fake, renderer, mouse } = await openPage();
    fake.refuse("change_draft", { code: "INVALID_ARGS", message: "the wire goes through R1" });
    await key("w");
    await mouse.click([10.16, 10.16]);
    await mouse.click([55, 80], WIRE);
    expect(screen.getByRole("alert").textContent).toBe("The wire goes through R1.");
    mouse.move([200, 200]);
    expect(countGuides(renderer)).toBe(4);
    expect(openTool()).toEqual(["Wire"]);
    fake.off("change_draft");
    await mouse.click([10.16, 10.16]);
    await mouse.click([55, 80], WIRE);
    expect(screen.queryByRole("alert")).toBeNull();
    expect(mainPage()?.wires).toHaveLength(1 + 2);
  });

  it("survives a change by an agent in the middle", async () => {
    const { fake, renderer, mouse } = await openPage();
    await key("w");
    await mouse.click([10.16, 10.16]);
    mouse.move([20.32, 10.16]);
    await draftAs(fake, "agent", [{ type: "delete", items: [WIRE] }]);
    expect(countGuides(renderer)).toBe(1 + 4);
    await key("Enter");
    expect(sentSteps(fake)).toEqual([[wire([10.16, 10.16], [20.32, 10.16])]]);
  });

  it("is given up when another page is opened", async () => {
    const { fake, mouse } = await openPage();
    await key("w");
    await mouse.click([10.16, 10.16]);
    press("Power");
    await settle();
    await mouse.click([20.32, 10.16]);
    await mouse.click([30.48, 10.16]);
    await key("Enter");
    expect(sentSteps(fake)).toEqual([[{ ...wire([20.32, 10.16], [30.48, 10.16]), page: ITEMS.powerPage }]]);
  });
});

describe("T-CIRCUITUI-01: naming a net", () => {
  const field = () => screen.getByLabelText("Net name");

  it("asks for the name in place, offers the known ones, and places it again and again", async () => {
    const { fake, mouse } = await openPage();
    await key("l");
    expect(document.activeElement).toBe(field());
    expect([...document.querySelectorAll("datalist option")].map((option) => option.getAttribute("value"))).toEqual([
      "GND",
      "LED",
    ]);
    fill("Net name", "SDA");
    fireEvent.keyDown(field(), { key: "Enter" });
    expect(document.activeElement).not.toBe(field());
    mouse.move([10.3, 10.2]);
    expect(shownWords()).toEqual(["SDA"]);
    await mouse.click([10.3, 10.2]);
    await key("r");
    await mouse.click([20.4, 10.2]);
    expect(sentSteps(fake)).toEqual([[label("SDA", [10.16, 10.16])], [label("SDA", [20.32, 10.16], 90)]]);
    expect(sentLabels(fake)).toEqual(["Add net name", "Add net name"]);
    expect(mainPage()?.labels.map(({ net }) => net)).toEqual(["LED", "SDA", "SDA"]);
  });

  it("goes back with Escape step by step: the name, then the tool", async () => {
    const { fake, mouse } = await openPage();
    await key("l");
    fill("Net name", "SDA");
    mouse.move([10.16, 10.16]);
    await key("Escape");
    expect(shownWords()).toEqual([]);
    expect(openTool()).toEqual(["Net name"]);
    expect(document.activeElement).toBe(field());
    expect(field()).toHaveProperty("value", "");
    await mouse.click([10.16, 10.16]);
    expect(sentSteps(fake)).toEqual([]);
    fireEvent.keyDown(field(), { key: "Escape" });
    expect(openTool()).toEqual(["Select"]);
    expect(screen.queryByLabelText("Net name")).toBeNull();
  });

  it("also while it is typed", async () => {
    await openPage();
    await key("l");
    fill("Net name", "SDA");
    fireEvent.keyDown(field(), { key: "Escape" });
    expect(field()).toHaveProperty("value", "");
    expect(openTool()).toEqual(["Net name"]);
  });

  it("keeps the name in hand on another page", async () => {
    const { fake, mouse } = await openPage();
    await key("l");
    fill("Net name", "SDA");
    press("Power");
    await settle();
    await mouse.click([10.16, 10.16]);
    expect(sentSteps(fake)).toEqual([[{ ...label("SDA", [10.16, 10.16]), page: ITEMS.powerPage }]]);
  });

  it("shows a name with markup as it is", async () => {
    const { mouse } = await openPage();
    await key("l");
    fill("Net name", "<b>A</b>");
    mouse.move([10.16, 10.16]);
    expect(shownWords()).toEqual(["<b>A</b>"]);
    expect(picture().querySelector("b")).toBeNull();
  });
});

describe("T-CIRCUITUI-02: names that would join", () => {
  /** A second net beside the wire of LED. */
  const withButton = ({ circuits }: Project) => {
    circuits[0]?.pages[0]?.labels.push({ id: "button", net: "BUTTON", at: [50.8, 90.17], turn: 0 });
  };
  const question = () => screen.queryByRole("dialog")?.querySelector("p")?.textContent;

  async function connectBoth() {
    const opened = await openPage(withButton);
    await key("w");
    await opened.mouse.click([50.8, 90.17], "label:button");
    await opened.mouse.click([54.8, 80], WIRE);
    return opened;
  }
  const drawn = wire([50.8, 90.17], [54.61, 90.17], [54.61, 80]);

  it.each([
    ["LED", "BUTTON"],
    ["BUTTON", "LED"],
  ])("asks which one the net keeps, and %s replaces the other", async (kept, other) => {
    const { fake } = await connectBoth();
    expect(question()).toBe("This connects LED with BUTTON. Which name does the net keep?");
    expect(mainPage()?.wires).toHaveLength(1);
    await submit(kept);
    expect(sentSteps(fake)).toEqual([[drawn], [{ type: "rename_net", from: other, to: kept, joins: true }, drawn]]);
    expect(sentLabels(fake)).toEqual(["Draw wire", "Draw wire"]);
    expect(question()).toBeUndefined();
    expect(mainPage()?.labels.map(({ net }) => net)).toEqual([kept, kept]);
    expect(mainPage()?.wires).toHaveLength(1 + 2);
    await act(undo);
    expect(mainPage()?.labels.map(({ net }) => net)).toEqual(["LED", "BUTTON"]);
    expect(mainPage()?.wires).toHaveLength(1);
  });

  it.each(["Cancel", "Escape"])("changes nothing after %s", async (way) => {
    const { fake, renderer, mouse } = await connectBoth();
    mouse.move([200, 200]);
    expect(countGuides(renderer)).toBe(2 + 4);
    if (way === "Cancel") await submit("Cancel");
    else act(() => void screen.getByRole("dialog").dispatchEvent(new Event("cancel", { cancelable: true })));
    await settle();
    expect(question()).toBeUndefined();
    expect(sentSteps(fake)).toHaveLength(1);
    expect(countGuides(renderer)).toBe(4);
    expect(screen.queryByRole("alert")).toBeNull();
    expect(mainPage()?.labels.map(({ net }) => net)).toEqual(["LED", "BUTTON"]);
  });

  it("gives the name that is placed another one when that is what stays", async () => {
    const { fake, mouse } = await openPage();
    await key("l");
    fill("Net name", "SDA");
    await mouse.click([54.8, 80], WIRE);
    expect(question()).toBe("This connects LED with SDA. Which name does the net keep?");
    await submit("LED");
    expect(sentSteps(fake)[1]).toEqual([label("LED", [54.61, 80])]);
    expect(mainPage()?.labels.map(({ net }) => net)).toEqual(["LED", "LED"]);
  });

  it("is over when the circuit is closed", async () => {
    const { fake, view } = await connectBoth();
    view.unmount();
    await settle();
    expect(sentSteps(fake)).toHaveLength(1);
  });
});
