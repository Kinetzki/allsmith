import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { openBoard, sentBoardEdits, sentBoardLabels, shownBoard, withoutEdge } from "../../../../test/support/boardPage";
import { enter, noteAt, reasons } from "../../../../test/support/details";
import { ITEMS } from "../../../../test/support/electronics";
import { doubleClick, fill, press, submit, tick } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import type { BoardEdit, CopperThickness, Project, Rules, Shape } from "../../../shared/contract";
import { USUAL_COPPER } from "../../../shared/model/copper";

const HOLE: Shape = { type: "circle", center: [3, 3], radius: 1.1 };
const FAR_HOLE: Shape = { type: "circle", center: [33, 21], radius: 1.1 };
const EDGE: Shape = { type: "rectangle", from: [0, 0], to: [36, 24] };

const withEdge = ({ boards }: Project) =>
  Object.assign(boards[0] ?? {}, { outline: { type: "own", shapes: [HOLE, EDGE, FAR_HOLE] } });

const withRules =
  (change: (rules: Rules) => void) =>
  ({ boards }: Project): void => {
    if (boards[0]) change(boards[0].rules);
  };

const power = { name: "Power", class: { clearance: 0.3, track_width: 0.8, via_diameter: 0.8, via_hole: 0.4 }, nets: ["GND"] };
const signal = { name: "Signal", class: { clearance: 0.2, track_width: 0.2, via_diameter: 0.6, via_hole: 0.3 }, nets: [] };
const withClasses = withRules((rules) => (rules.classes = [structuredClone(power), structuredClone(signal)]));

/** Opens the setup of the board at one of its tabs. */
async function openSetup(tab: string, ...prepare: ((project: Project) => void)[]) {
  const opened = await openBoard(...prepare);
  await submit("Board setup");
  fireEvent.click(screen.getByRole("tab", { name: tab }));
  return opened;
}

const last = (edits: BoardEdit[][]) => edits.at(-1);
const facts = () => [...document.querySelectorAll("dialog dd")].map(({ textContent }) => textContent);

/** Types into a field of one class, and says what is wrong with it afterwards. */
async function enterIn(group: string, label: string, value: string): Promise<string | null> {
  const input = within(screen.getByRole("group", { name: group })).getByLabelText(label);
  fireEvent.change(input, { target: { value } });
  fireEvent.keyDown(input, { key: "Enter" });
  await settle();
  await settle();
  const note = input.getAttribute("aria-describedby");
  return note && (document.getElementById(note)?.textContent ?? null);
}

describe("T-BOARDUI-04: the edge of a board", () => {
  it.each([
    ["", "", [edgeOf(40, 30)]],
    ["1.5748in", "30 mm", [edgeOf(39.99992, 30)]],
    ["1000 mil", '1"', [edgeOf(25.4, 25.4)]],
  ])("becomes a rectangle of %s by %s", async (width, height, shapes) => {
    const { fake } = await openSetup("Edge", withoutEdge);
    expect(facts()).toEqual(["None yet"]);
    fill("Width", width || "40");
    fill("Height", height || "30");
    await submit("Set the edge");
    expect(sentBoardEdits(fake)).toEqual([[{ type: "set_outline", outline: { type: "own", shapes } }]]);
    expect(sentBoardLabels(fake)).toEqual(["Set the edge"]);
  });

  it("starts with what the board has, and keeps the cut-outs that still fit", async () => {
    const { fake } = await openSetup("Edge", withEdge);
    expect(facts()).toEqual(["36 \u00d7 24\u00a0mm, 2 cut-outs"]);
    expect(screen.getByLabelText<HTMLInputElement>("Width").value).toBe("36");
    expect(screen.getByText("2 cut-outs stay.")).toBeDefined();
    fill("Width", "30");
    expect(screen.getByText("1 cut-out stays. 1 cut-out would lie outside and goes.")).toBeDefined();
    await submit("Set the edge");
    expect(last(sentBoardEdits(fake))).toEqual([
      { type: "set_outline", outline: { type: "own", shapes: [edgeOf(30, 24), HOLE] } },
    ]);
    expect(facts()).toEqual(["30 \u00d7 24\u00a0mm, 1 cut-out"]);
  });

  it("can have round corners", async () => {
    const { fake } = await openSetup("Edge", withoutEdge);
    fill("Width", "30");
    fill("Height", "20");
    fill("Corner radius", "2");
    await submit("Set the edge");
    const [edit] = last(sentBoardEdits(fake)) ?? [];
    expect(edit?.type === "set_outline" && edit.outline.type === "own" && edit.outline.shapes.map(({ type }) => type)).toEqual([
      "arc", "lines", "arc", "lines", "arc", "lines", "arc", "lines",
    ]);
  });

  it.each([
    ["Width", "0", "Must be above 0 and at most 1000 mm."],
    ["Height", "1001", "Must be above 0 and at most 1000 mm."],
    ["Corner radius", "16", "Must be at most 15 mm, half of the shorter side."],
  ])("says at the field %s what is wrong with %s, and sends nothing", async (label, text, reason) => {
    const { fake } = await openSetup("Edge", withoutEdge);
    fill("Width", "40");
    fill("Height", "30");
    fill(label, text);
    expect(noteAt(label)).toBe(reason);
    await submit("Set the edge");
    expect(sentBoardEdits(fake)).toEqual([]);
  });

  it("can be removed again", async () => {
    const { fake } = await openSetup("Edge", withEdge);
    await submit("Remove the edge");
    expect(last(sentBoardEdits(fake))).toEqual([{ type: "set_outline", outline: { type: "none" } }]);
    expect(facts()).toEqual(["None yet"]);
    expect(screen.queryByRole("button", { name: "Remove the edge" })).toBeNull();
  });
});

describe("T-BOARDUI-04: the layers of a board", () => {
  it("are two or four, and KiCad's further ones only as long as the board has them", async () => {
    const offered = () => [...screen.getByLabelText<HTMLSelectElement>("Copper layers").options].map(({ text }) => text);
    const { fake } = await openSetup("Layers", ({ boards }) => Object.assign(boards[0] ?? {}, { copper_layers: 8 }));
    expect(offered()).toEqual(["2", "4", "6", "8"]);
    fill("Copper layers", "4");
    await settle();
    await settle();
    expect(sentBoardEdits(fake)).toEqual([[{ type: "set_layers", copper_layers: 4, thickness: 1.6, copper_thickness: USUAL_COPPER }]]);
    expect(offered()).toEqual(["2", "4"]);
  });

  it("say at the field what still lies on a layer that would vanish", async () => {
    await openSetup("Layers", ({ boards }) => {
      const [board] = boards;
      if (!board) return;
      board.copper_layers = 4;
      board.tracks = [{ id: ITEMS.track, net: null, layer: "In1.Cu", width: 0.2, from: [1, 1], to: [2, 2] }];
    });
    fill("Copper layers", "2");
    await settle();
    expect(noteAt("Copper layers")).toBe("1 track pieces and 0 vias need a layer that would vanish.");
    expect(shownBoard().copper_layers).toBe(4);
  });

  it.each([
    ["1", 1],
    ["31.5 mil", 0.8001],
    ["1/16 in", 1.5875],
  ])("make a board %s thick", async (text, thickness) => {
    const { fake } = await openSetup("Layers");
    await enter("Thickness", text);
    expect(sentBoardEdits(fake)).toEqual([[{ type: "set_layers", copper_layers: 2, thickness, copper_thickness: USUAL_COPPER }]]);
  });

  it("say at the field why a thickness is refused", async () => {
    await openSetup("Layers");
    await enter("Thickness", "0");
    expect(noteAt("Thickness")).toBe("Must be above 0 and at most 1000 mm.");
  });
});

describe("T-BOARDUI-17: the copper of a board", () => {
  const withLayers = (copper_layers: number, copper_thickness?: CopperThickness) => ({ boards }: Project) =>
    Object.assign(boards[0] ?? {}, { copper_layers }, copper_thickness && { copper_thickness });
  const field = (label: string) => screen.getByLabelText<HTMLSelectElement>(label);
  const chosen = (label: string) => plain(field(label).selectedOptions[0]?.text);
  const offered = (label: string) => [...field(label).options].map(({ text }) => plain(text));
  const plain = (text = "") => text.replaceAll("\u00a0", " ");
  const SOLD = [
    "17.5 µm (½ oz)", "35 µm (1 oz)", "70 µm (2 oz)", "87.5 µm (2½ oz)",
    "105 µm (3 oz)", "122.5 µm (3½ oz)", "140 µm (4 oz)", "157.5 µm (4½ oz)",
  ];

  async function choose(label: string, text: string): Promise<void> {
    fill(label, [...field(label).options].find((option) => plain(option.text) === text)?.text ?? text);
    await settle();
    await settle();
  }

  it("is the usual one when the board says nothing, and only asked for where there is some", async () => {
    const { fake } = await openSetup("Layers");
    expect(shownBoard().copper_thickness).toBeUndefined();
    expect([chosen("Copper outside"), offered("Copper outside")]).toEqual(["35 µm (1 oz)", SOLD]);
    expect(screen.queryByLabelText("Copper inside")).toBeNull();
    await choose("Copper layers", "4");
    expect([chosen("Copper inside"), offered("Copper inside")]).toEqual(["17.5 µm (½ oz)", SOLD]);
    expect(sentBoardEdits(fake)).toHaveLength(1);
  });

  it.each([
    ["Copper outside", "70 µm (2 oz)", { outer: 0.07, inner: 0.05 }],
    ["Copper inside", "35 µm (1 oz)", { outer: 0.105, inner: 0.035 }],
  ])("changes with %s, and everything else stays", async (label, text, copper_thickness) => {
    const { fake } = await openSetup("Layers", withLayers(4, { outer: 0.105, inner: 0.05 }));
    await choose(label, text);
    expect(sentBoardEdits(fake)).toEqual([[{ type: "set_layers", copper_layers: 4, thickness: 1.6, copper_thickness }]]);
    expect(sentBoardLabels(fake)).toEqual(["Change copper thickness"]);
    expect(shownBoard()).toMatchObject({ copper_layers: 4, thickness: 1.6, copper_thickness });
    expect(chosen(label)).toBe(text);
  });

  it("stays when the number of layers or the thickness changes", async () => {
    const copper_thickness = { outer: 0.07, inner: 0.05 };
    const { fake } = await openSetup("Layers", withLayers(4, copper_thickness));
    await enter("Thickness", "2");
    await choose("Copper layers", "2");
    expect(sentBoardEdits(fake)).toEqual([
      [{ type: "set_layers", copper_layers: 4, thickness: 2, copper_thickness }],
      [{ type: "set_layers", copper_layers: 2, thickness: 2, copper_thickness }],
    ]);
    expect(shownBoard().copper_thickness).toEqual(copper_thickness);
  });

  it("can be something else that nobody sells, for as long as the board has it", async () => {
    await openSetup("Layers", withLayers(4, { outer: 0.05, inner: 0.0175 }));
    const [half, one, ...thicker] = SOLD;
    expect([chosen("Copper outside"), offered("Copper outside")]).toEqual(["50 µm", [half, one, "50 µm", ...thicker]]);
    expect(offered("Copper inside")).toEqual(SOLD);
    await choose("Copper outside", "35 µm (1 oz)");
    expect([chosen("Copper outside"), offered("Copper outside")]).toEqual(["35 µm (1 oz)", SOLD]);
    expect(shownBoard().copper_thickness).toBeUndefined();
  });

  it("says at the field why it is refused, and shows what the board still has", async () => {
    const { fake } = await openSetup("Layers", withLayers(4));
    const message = "edits[0].copper_thickness.inner: must be above 0 and at most 1 mm";
    fake.refuse("change_apply", { code: "INVALID_ARGS", message, details: { field: "edits[0].copper_thickness.inner" } });
    await choose("Copper inside", "70 µm (2 oz)");
    expect(noteAt("Copper inside")).toBe("Must be above 0 and at most 1 mm.");
    expect(noteAt("Copper outside")).toBeNull();
    expect(chosen("Copper inside")).toBe("17.5 µm (½ oz)");
  });
});

describe("T-BOARDUI-04: the rules of a board", () => {
  it.each([
    ["Track width", "6 mil", "track_width", 0.1524],
    ["Copper to edge", "0.01in", "copper_to_edge", 0.254],
    ["Hole to hole", "0", "hole_to_hole", 0],
    ["Spokes of a pad", "4", "spokes", 4],
  ])("take %s %s as a smallest value", async (label, text, name, value) => {
    const { fake } = await openSetup("Rules");
    const { rules } = shownBoard();
    expect(await enterIn("Smallest values", label, text)).toBeNull();
    expect(last(sentBoardEdits(fake))).toEqual([
      { type: "set_rules", rules: { ...rules, minimum: { ...rules.minimum, [name]: value } } },
    ]);
  });

  it.each([
    ["Smallest values", "Distance", "-1", "Must be from 0 to 100 mm."],
    ["Smallest values", "Spokes of a pad", "100", "Must be at most 99."],
    ["Smallest values", "Spokes of a pad", "1.5", "Enter a whole number."],
    ["Currents", "Warmer by (K)", "9", "Must be from 10 to 100 K."],
    ["Default", "Track width", "0", "Must be above 0 and at most 100 mm."],
    ["Default", "Via hole", "0.6", "Must be smaller than the via."],
    ["Default", "Current", "0", "Must be above 0 and at most 100 A."],
    ["Power", "Current", "2,5", "Use a dot for decimals."],
    ["Power", "Via diameter", "0.4", "Must be larger than the hole."],
    ["Power", "Name", "Signal", "Is already the name of a class."],
    ["Power", "Name", "Default", "Is the class of all nets that are in no other one."],
    ["Signal", "Add a net", "GND", "GND is already in a class."],
  ])("say in %s at the field %s why %s is refused", async (group, label, text, reason) => {
    await openSetup("Rules", withClasses);
    const before = shownBoard().rules;
    const said = await enterIn(group, label, text);
    // What cannot be read is only marked once the field is left.
    const note = said ?? (fireEvent.blur(within(screen.getByRole("group", { name: group })).getByLabelText(label)), reasons()[0]);
    expect(note).toBe(reason);
    expect(shownBoard().rules).toEqual(before);
  });

  it("have further classes, which begin with the values of Default", async () => {
    const { fake } = await openSetup("Rules");
    await submit("Add class");
    await settle();
    const { rules } = shownBoard();
    expect(rules.classes).toEqual([{ name: "Class 1", class: rules.default, nets: [] }]);
    await enterIn("Class 1", "Name", "Power");
    await enterIn("Power", "Track width", "32 mil");
    await enterIn("Power", "Add a net", "GND");
    await enterIn("Power", "Add a net", "+5V");
    expect(shownBoard().rules.classes).toEqual([
      { name: "Power", class: { ...rules.default, track_width: 0.8128 }, nets: ["GND", "+5V"] },
    ]);
    await submit("Take GND out of Power");
    await settle();
    expect(shownBoard().rules.classes[0]?.nets).toEqual(["+5V"]);
    await submit("Delete class");
    await settle();
    expect(shownBoard().rules.classes).toEqual([]);
    expect(sentBoardLabels(fake)).toEqual([
      "Add class",
      "Rename class",
      "Change rules",
      "Change nets of class",
      "Change nets of class",
      "Change nets of class",
      "Delete class Power",
    ]);
  });

  it.each(["Add class", "Take GND out of Power", "Delete class"])("say why the app refuses %j", async (name) => {
    const { fake } = await openSetup("Rules", withRules((rules) => (rules.classes = [structuredClone(power)])));
    fake.refuse("change_apply", { code: "NOT_ALLOWED", message: "An agent is working on this project." });
    await submit(name);
    await settle();
    expect(within(screen.getByRole("dialog")).getByRole("alert").textContent).toBe("An agent is working on this project.");
    expect(shownBoard().rules.classes).toEqual([power]);
  });

  it("T-PANEL-23: lose one class at a double click, although the next one has moved up by then", async () => {
    await openSetup("Rules", withClasses);
    await doubleClick(() => screen.getAllByRole("button", { name: "Delete class" })[0]);
    expect(shownBoard().rules.classes).toEqual([signal]);
  });

  it("T-PANEL-23: take one net out of a class at a double click", async () => {
    await openSetup("Rules", withRules((rules) => (rules.classes = [{ ...structuredClone(power), nets: ["GND", "LED"] }])));
    await doubleClick(() => screen.getAllByRole("button", { name: / out of Power$/ })[0]);
    expect(shownBoard().rules.classes[0]?.nets).toEqual(["LED"]);
  });

  it("offer only nets that are in no class yet", async () => {
    await openSetup("Rules", withClasses);
    const input = within(screen.getByRole("group", { name: "Signal" })).getByLabelText<HTMLInputElement>("Add a net");
    expect([...(input.list?.options ?? [])].map(({ value }) => value)).toEqual(["LED"]);
  });
});

describe("T-BOARDUI-45 the currents of a board", () => {
  const UNBROKEN = "Needs unbroken ground, like USB or clocks";

  it.each([
    ["5", 5],
    ["500 mA", 0.5],
  ])("T-BOARDUI-45 belong to a class: %s", async (text, current) => {
    const { fake } = await openSetup("Rules", withClasses);
    expect(await enterIn("Power", "Current", text)).toBeNull();
    const { rules } = shownBoard();
    expect(rules.classes).toEqual([{ ...power, class: { ...power.class, current } }, signal]);
    expect(sentBoardEdits(fake)).toEqual([[{ type: "set_rules", rules }]]);
  });

  it("T-BOARDUI-45 go when the field is emptied, as if there had never been one", async () => {
    await openSetup("Rules", withClasses);
    await enterIn("Power", "Current", "5");
    await enterIn("Power", "Current", "");
    expect(shownBoard().rules.classes).toStrictEqual([power, signal]);
  });

  it("T-BOARDUI-45 may make copper warmer than usual", async () => {
    const { fake } = await openSetup("Rules");
    const { rules } = shownBoard();
    expect(screen.getByLabelText<HTMLInputElement>("Warmer by (K)").value).toBe("10");
    await enterIn("Currents", "Warmer by (K)", "20");
    expect(sentBoardEdits(fake)).toEqual([[{ type: "set_rules", rules: { ...rules, warmer_by: 20 } }]]);
  });

  it("T-BOARDUI-45 stand beside the wish for unbroken ground, which only two layers need", async () => {
    await openSetup("Rules", withClasses);
    fireEvent.click(within(screen.getByRole("group", { name: "Signal" })).getByLabelText(UNBROKEN));
    await settle();
    await settle();
    const { rules } = shownBoard();
    expect([rules.default, ...rules.classes.map((named) => named.class)].map((values) => values.needs_ground)).toEqual([
      undefined,
      undefined,
      true,
    ]);
    fireEvent.click(screen.getByRole("tab", { name: "Layers" }));
    fill("Copper layers", "4");
    await settle();
    await settle();
    fireEvent.click(screen.getByRole("tab", { name: "Rules" }));
    expect(screen.getAllByLabelText("Current")).toHaveLength(3);
    expect(screen.queryByLabelText(UNBROKEN)).toBeNull();
  });
});

describe("T-BOARDUI-04: openings in solder mask and paste", () => {
  it.each([
    ["Solder mask", "Margin", "2 mil", { mask_margin: 0.0508 }],
    ["Solder paste", "Margin", "-0.05", { paste_margin: -0.05 }],
    ["Solder paste", "Share", "-7.5", { paste_ratio: -0.075 }],
  ])("change %s, %s to %s", async (group, label, text, changed) => {
    const { fake } = await openSetup("Openings");
    const { openings } = shownBoard();
    expect(await enterIn(group, label, text)).toMatch(/opening reaches|less paste|pad's size/);
    expect(last(sentBoardEdits(fake))).toEqual([{ type: "set_openings", openings: { ...openings, ...changed } }]);
  });

  it("cover vias on each side or not", async () => {
    await openSetup("Openings");
    tick("Covers vias on the back");
    await settle();
    await settle();
    expect(shownBoard().openings.covers_vias).toEqual([true, false]);
  });

  it("say at the field why a margin is refused", async () => {
    await openSetup("Openings");
    expect(await enterIn("Solder paste", "Margin", "-1001")).toBe("Must be from -1000 to 1000 mm.");
  });
});

describe("the setup of a board", () => {
  it("shows over the board what is refused after it was closed", async () => {
    await openSetup("Layers");
    fill("Thickness", "0");
    fireEvent.blur(screen.getByLabelText("Thickness"));
    press("Done");
    await settle();
    await settle();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(reasons()).toEqual([expect.stringContaining("must be above 0 and at most 1000 mm")]);
  });

  it("follows what an agent changes meanwhile, and goes with the board", async () => {
    const { fake } = await openSetup("Layers");
    const edits: BoardEdit[] = [{ type: "set_layers", copper_layers: 4, thickness: 1, copper_thickness: USUAL_COPPER }];
    await changeAs(fake, "agent", [{ type: "edit_board", board: ITEMS.board, edits }]);
    expect(screen.getByLabelText<HTMLInputElement>("Thickness").value).toBe("1");
    await changeAs(fake, "agent", [{ type: "delete_board", board: ITEMS.board }]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

function edgeOf(width: number, height: number): Shape {
  return { type: "rectangle", from: [0, 0], to: [width, height] };
}
