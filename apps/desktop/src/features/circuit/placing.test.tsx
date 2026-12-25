import { act, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { openPage, openTool } from "../../../test/support/circuitPage";
import { sentLabels, sentSteps, shownCircuit } from "../../../test/support/drawing";
import { ITEMS } from "../../../test/support/electronics";
import { lendRenderer, picture } from "../../../test/support/flat";
import { holdBackScenes } from "../../../test/support/flatPane";
import { press, submit } from "../../../test/support/form";
import { AT_R1 } from "../../../test/support/handling";
import { isLibraryOpen, takeFromLibrary } from "../../../test/support/library";
import { key } from "../../../test/support/mouse";
import { settle } from "../../../test/support/open";
import { undo } from "../../shared/state/session";

const PIN_1 = `pin:${ITEMS.r1}:1`;

/** Where they come in the stand-in's library, counted from its first symbol. */
const [RESISTOR, AMPLIFIER, GROUND] = [0, 2, 3];

describe("T-CIRCUITUI-01: placing a component", () => {
  const added = (at: [number, number], content: object = {}) => ({
    type: "add_components",
    components: [
      {
        symbol: "Device:R",
        reference: null,
        value: null,
        footprint: null,
        page: ITEMS.mainPage,
        at,
        turn: 0,
        mirrored: false,
        unit: 1,
        ...content,
      },
    ],
  });
  const references = () => shownCircuit().components.map(({ reference }) => reference);

  async function openLibrary() {
    const opened = await openPage();
    lendRenderer();
    await key("a");
    await settle();
    await settle();
    return opened;
  }

  it("takes one from the library, which follows the pointer, and the next number after it", async () => {
    const { fake, renderer, mouse } = await openLibrary();
    expect(isLibraryOpen()).toBe(true);
    await takeFromLibrary(RESISTOR);
    expect([isLibraryOpen(), openTool()]).toEqual([false, ["Place component"]]);
    mouse.move([10.3, 10.2]);
    expect(renderer.preview).toEqual({ "Device:R 1": "0" });
    expect(renderer.last("placePreview")).toEqual([10.16, 10.16, 0, false, 0, 0]);
    await mouse.click([10.3, 10.2]);
    await key("r");
    await mouse.click([20.4, 10.2]);
    expect(sentSteps(fake)).toEqual([[added([10.16, 10.16])], [added([20.32, 10.16], { turn: 90 })]]);
    expect(sentLabels(fake)).toEqual(["Place component", "Place component"]);
    expect(references()).toEqual(["R10", "R2", "R1", "R3", "R4"]);
    await act(undo);
    expect(references()).toEqual(["R10", "R2", "R1", "R3"]);
  });

  it("stays where it was dropped until the picture has it", async () => {
    const { fake, renderer, mouse } = await openLibrary();
    await takeFromLibrary(RESISTOR);
    const answer = holdBackScenes(fake);
    await mouse.click([10.16, 10.16]);
    mouse.move([50.8, 50.8]);
    expect(renderer.last("placePreview")).toEqual([10.16, 10.16, 0, false, 0, 0]);
    await answer();
    expect(renderer.last("placePreview")).toEqual([50.8, 50.8, 0, false, 0, 0]);
  });

  it("goes back with Escape step by step: the component, then the tool", async () => {
    const { fake, renderer, mouse } = await openLibrary();
    await takeFromLibrary(RESISTOR);
    mouse.move([10.16, 10.16]);
    await key("Escape");
    expect([renderer.preview, openTool()]).toEqual([undefined, ["Place component"]]);
    await mouse.click([10.16, 10.16]);
    expect(sentSteps(fake)).toEqual([]);
    await key("Escape");
    expect(openTool()).toEqual(["Select"]);
  });

  it("is over when the library is closed without a choice, unless there is one in hand", async () => {
    await openLibrary();
    await submit("Cancel");
    await settle();
    expect(openTool()).toEqual(["Select"]);

    press("Place component");
    await settle();
    await settle();
    await takeFromLibrary(RESISTOR);
    press("Choose…");
    await settle();
    await submit("Cancel");
    await settle();
    expect(openTool()).toEqual(["Place component"]);
    expect(picture().textContent).toContain("Click where R goes.");
  });

  it("places all units of a symbol before it begins another one", async () => {
    const { fake, renderer, mouse } = await openLibrary();
    await takeFromLibrary(AMPLIFIER);
    const name = "Amplifier_Operational:LM358";
    mouse.move([50.8, 50.8]);
    expect(renderer.preview).toEqual({ [`${name} 1`]: "0" });
    await mouse.click([50.8, 50.8]);
    await settle();
    expect(renderer.preview).toEqual({ [`${name} 2`]: "0" });
    expect(picture().textContent).toContain("Click where U1B goes.");
    await mouse.click([76.2, 50.8]);
    await settle();
    await mouse.click([101.6, 50.8]);
    await settle();
    expect(picture().textContent).toContain("Click where LM358 goes.");
    expect(renderer.preview).toEqual({ [`${name} 1`]: "0" });
    await mouse.click([50.8, 25.4]);
    const id = shownCircuit().components.find(({ reference }) => reference === "U1")?.id;
    const unit = (unit: number, x: number) => ({
      type: "place",
      component: id,
      unit,
      page: ITEMS.mainPage,
      at: [x, 50.8],
      turn: 0,
      mirrored: false,
    });
    expect(sentSteps(fake)).toEqual([
      [added([50.8, 50.8], { symbol: name })],
      [unit(2, 76.2)],
      [unit(3, 101.6)],
      [added([50.8, 25.4], { symbol: name })],
    ]);
    expect(references().slice(-2)).toEqual(["U1", "U2"]);
  });

  it("becomes the tool for supply symbols when one of those is taken", async () => {
    const { fake, mouse } = await openLibrary();
    await takeFromLibrary(GROUND);
    expect(openTool()).toEqual(["Supply"]);
    await mouse.click([10.16, 10.16]);
    expect(sentSteps(fake)).toMatchObject([[{ type: "add_supplies", supplies: [{ symbol: "power:GND", net: "GND" }] }]]);
  });

  it("is refused with a reason, and stays in hand", async () => {
    const { fake, renderer, mouse } = await openLibrary();
    await takeFromLibrary(RESISTOR);
    fake.refuse("change_draft", { code: "INVALID_ARGS", message: "R3 would lie on R1" });
    await mouse.click(AT_R1);
    expect(screen.getByRole("alert").textContent).toBe("R3 would lie on R1.");
    expect(renderer.preview).toEqual({ "Device:R 1": "0" });
    expect(openTool()).toEqual(["Place component"]);
  });
});

describe("T-CIRCUITUI-01: placing a supply symbol", () => {
  const offered = () => within(screen.getByRole("group", { name: "Supply symbols" })).getAllByRole("button");
  const lastPicture = (renderer: { last(name: string): unknown[] | undefined }) =>
    new TextDecoder().decode(renderer.last("setPreview")?.[0] as Uint8Array);

  it("offers the usual ones and those of the circuit, and the chosen one follows the pointer", async () => {
    const { fake, renderer, mouse } = await openPage();
    await key("p");
    expect(offered().map(({ textContent }) => textContent)).toEqual(["GND", "+5V", "+3V3", "VCC", "More…"]);
    await submit("+5V");
    mouse.move([10.3, 10.2]);
    expect(renderer.preview).toEqual({ "power:+5V 1": "0" });
    expect(renderer.last("placePreview")).toEqual([10.16, 10.16, 0, false, 0, 0]);

    await key("r");
    expect(lastPicture(renderer)).toBe('{"power:+5V 1":"90"}');
    await key("x");
    expect(lastPicture(renderer)).toBe('{"power:+5V 1":"90 mirrored"}');
    // The new picture is drawn turned and mirrored, so that nothing is left to do for the renderer.
    expect(renderer.last("placePreview")).toEqual([10.16, 10.16, 0, false, 0, 0]);
    await mouse.click([101.6, 105.2], PIN_1);
    expect(sentSteps(fake)).toEqual([
      [
        {
          type: "add_supplies",
          page: ITEMS.mainPage,
          supplies: [{ symbol: "power:+5V", net: "+5V", at: [101.6, 105.41], turn: 90, mirrored: true }],
        },
      ],
    ]);
    expect(sentLabels(fake)).toEqual(["Add supply symbol"]);
  });

  it("has all others in the library, and the one that was taken is offered as well", async () => {
    const { fake, mouse } = await openPage();
    lendRenderer();
    await key("p");
    await submit("More…");
    await settle();
    expect(screen.getByRole("combobox", { name: "Search" })).toHaveProperty("value", "power:");
    await takeFromLibrary(4);
    expect(offered().map(({ textContent }) => textContent)).toEqual(["GND", "+5V", "+3V3", "VCC", "+12V", "More…"]);
    await mouse.click([10.16, 10.16]);
    expect(sentSteps(fake)).toMatchObject([[{ supplies: [{ symbol: "power:+12V", net: "+12V" }] }]]);
    await submit("More…");
    await settle();
    await submit("Cancel");
    expect(openTool()).toEqual(["Supply"]);
  });

  it("is put away with Escape, and then the tool", async () => {
    const { fake, renderer, mouse } = await openPage();
    await key("p");
    await submit("GND");
    mouse.move([10.16, 10.16]);
    await key("Escape");
    expect(renderer.preview).toBeUndefined();
    await mouse.click([10.16, 10.16]);
    expect(sentSteps(fake)).toEqual([]);
    expect(openTool()).toEqual(["Supply"]);
    await key("Escape");
    expect(openTool()).toEqual(["Select"]);
  });

  it("works without a picture, and says why there is none", async () => {
    const { fake, mouse } = await openPage();
    fake.refuse("library_scene", { code: "LIBRARY_UNAVAILABLE", message: "the library cannot be read" });
    await key("p");
    await submit("VCC");
    expect(screen.getByRole("alert").textContent).toBe("There is no picture of VCC. The library cannot be read.");
    await mouse.click([10.16, 10.16]);
    expect(sentSteps(fake)).toHaveLength(1);
  });
});
