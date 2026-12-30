import { screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import { fill, holdBack, press, submit } from "../../../test/support/form";
import { settle } from "../../../test/support/open";
import { openSheet, sizeWindow } from "../../../test/support/sheet";
import { id, IDS } from "../../dev/sample";
import type { Dimension, DimensionKind, DimensionTarget, DimensionTolerance, Drawing } from "../../shared/contract";
import { backend } from "../../shared/ipc/backend";

beforeEach(sizeWindow);

const edge = (name: string): DimensionTarget => ({ instance: null, shape: { kind: "edge", name, neighbors: [] } });
const [TOP_EDGE, RIGHT_EDGE] = [`${IDS.plate}/top/2`, `${IDS.plate}/top/1`];
const [RIM, OTHER_RIM] = [`${IDS.hole}/top/0`, `${IDS.hole}/top/1`];

type Sheet = Awaited<ReturnType<typeof openSheet>>;

const isPressed = (name: string) => screen.getByRole("button", { name }).getAttribute("aria-pressed") === "true";
const optionsOf = (label: string) => [...screen.getByLabelText<HTMLSelectElement>(label).options].map(({ text }) => text);
const canApply = () => !screen.getByRole<HTMLButtonElement>("button", { name: "Apply" }).disabled;

const shapesOf = ({ container }: Sheet, dimension: string) => container.querySelector(`[data-dimension="${dimension}"]`)!;
const labelOf = (sheet: Sheet, dimension: string) => shapesOf(sheet, dimension).getAttribute("aria-label");

async function select(sheet: Sheet, dimension: string): Promise<void> {
  await sheet.clickAt(0, 0, shapesOf(sheet, dimension));
}

/** The dimension that the last change adds or edits. */
function lastSent({ sent }: Sheet): Dimension {
  const command = sent().at(-1)?.[0];
  if (command?.type !== "add_dimension" && command?.type !== "edit_dimension") throw new Error("No dimension was changed.");
  return command.dimension;
}

/** Adds one more dimension to the sheet. */
const having = (kind: DimensionKind, tolerance?: DimensionTolerance) => (drawing: Drawing) => {
  drawing.dimensions.push({ id: ADDED, view: IDS.topView, kind, text_at: [0, 40], tolerance });
};
const ADDED = id(950);

describe("T-DRAWUI-11 callouts at holes", () => {
  it("T-DRAWUI-11 take a round edge and a place for their text", async () => {
    const sheet = await openSheet();
    const { clickAt, container, find } = sheet;
    press("Hole callout");
    await settle();
    expect([isPressed("Hole callout"), isPressed("Dimension")]).toEqual([true, false]);
    expect(container.querySelector(`[data-edge="${TOP_EDGE}"]`)).toBeNull();
    expect(screen.getByText("Pick the round edge of a hole.")).toBeDefined();

    await clickAt(0, 0, find(`[data-edge="${RIM}"]`));
    await clickAt(0, 0, find(`[data-edge="${OTHER_RIM}"]`));
    expect(screen.getByText("Click where the text goes.")).toBeDefined();
    await clickAt(150, 190);
    expect(lastSent(sheet)).toEqual({
      id: "#1",
      view: IDS.topView,
      kind: { type: "hole", edge: edge(OTHER_RIM) },
      text_at: [50, 60],
    });
    await settle();
    expect([...container.querySelectorAll("[data-dimension]")].map((shown) => shown.getAttribute("aria-label"))).toContain(
      "Dimension 2× ⌀10",
    );
    expect(isPressed("Hole callout")).toBe(true);
  });

  it("T-DRAWUI-11 are one way to show a round edge that is picked for a dimension", async () => {
    const sheet = await openSheet();
    press("Dimension");
    await settle();
    await sheet.clickAt(0, 0, sheet.find(`[data-edge="${RIM}"]`));
    fill("Show as", "Hole callout");
    expect([isPressed("Hole callout"), isPressed("Dimension")]).toEqual([true, false]);
    await submit("Place above the view");
    expect(lastSent(sheet).kind).toEqual({ type: "hole", edge: edge(RIM) });
  });

  it("T-DRAWUI-11 say that there is nothing to pick on a sheet without round edges", async () => {
    await openSheet((drawing) => {
      drawing.views = drawing.views.slice(0, 1);
      drawing.views[0]!.kind = { type: "base", model: { type: "part", id: IDS.pin }, direction: "top" };
      drawing.dimensions = [];
    });
    press("Hole callout");
    await settle();
    expect(screen.getByText("No round edges can be picked on this sheet.")).toBeDefined();
    press("Dimension");
    expect(screen.getByText("Pick an edge in a view.")).toBeDefined();
  });

  it("T-DRAWUI-11 leave out arcs, which can still be picked for a dimension and shown as one", async () => {
    const { fake, container, clickAt, find } = await openSheet();
    const shapes = structuredClone(await backend.query.topology({ part: IDS.bracket }));
    const arc = shapes.topology.bodies.flatMap(({ edges }) => edges).find(({ reference }) => reference.name === RIM)!;
    arc.length /= 2;
    arc.end = arc.origin.map((middle, axis) => 2 * middle - arc.start[axis]!) as typeof arc.end;
    fake.on("query_topology", () => shapes);
    press("Hole callout");
    await settle();
    const offered = () => [RIM, OTHER_RIM].map((rim) => container.querySelector(`[data-edge="${rim}"]`) !== null);
    expect(offered()).toEqual([false, true]);

    press("Dimension");
    await settle();
    expect(offered()).toEqual([true, true]);
    await clickAt(0, 0, find(`[data-edge="${RIM}"]`));
    fill("Show as", "Hole callout");
    expect(offered()).toEqual([true, true]);
    expect(find(`[data-edge="${RIM}"]`).classList).toContain("dw-edge-picked");
  });

  it("T-DRAWUI-11 say nothing about edges that are still on their way", async () => {
    const { fake, container } = await openSheet();
    const shapes = await backend.query.topology({ part: IDS.bracket });
    const arrive = holdBack(fake, "query_topology", () => shapes);
    press("Hole callout");
    await settle();
    expect(container.querySelector(".dw-hint")).toBeNull();
    await arrive();
    expect(screen.getByText("Pick the round edge of a hole.")).toBeDefined();
  });

  it.each(["Hole callout", "Dimension"])("T-DRAWUI-11 say nothing about a sheet that is still being drawn: %s", async (tool) => {
    const { fake, container } = await openSheet();
    fake.on("drawing_render", () => new Promise(() => undefined));
    const { sheet, views } = fake.project.drawings[0]!;
    const [next, view] = [id(951), { ...views.find(({ id }) => id === IDS.topView)!, id: id(952) }];
    fake.change("agent", [
      { type: "add_drawing", id: next, name: "Next", sheet },
      { type: "add_view", drawing: next, view },
      { type: "delete_drawing", drawing: IDS.drawing },
    ]);
    await settle();
    press(tool);
    await settle();
    expect([isPressed(tool), screen.queryByText("Drawing the sheet…") !== null]).toEqual([true, true]);
    expect(container.querySelector(".dw-hint")).toBeNull();
  });

  it("T-DRAWUI-11 have a row for the head of the hole", async () => {
    const sheet = await openSheet((drawing, project) => {
      having({ type: "hole", edge: edge(RIM) })(drawing);
      const step = project.parts[0]!.features.find(({ id }) => id === IDS.hole)!.kind;
      if (step.type !== "hole") throw new Error("The sample has no hole.");
      step.style = { type: "counterbore", diameter: 16, depth: 4 };
      step.depth = { type: "blind", depth: 9 };
    });
    expect(labelOf(sheet, ADDED)).toBe("Dimension 2× ⌀10 ↧9 ⌴ ⌀16 ↧4");
    const texts = [...shapesOf(sheet, ADDED).querySelectorAll("text")].map((text) => text.textContent);
    expect(texts).toEqual(["2×", "⌀10", "↧9", "⌴ ⌀16 ↧4"]);
  });
});

describe("T-DRAWUI-11 tolerances of a dimension", () => {
  it.each([
    ["One value with ±", { "Off by at most": "0.1" }, { type: "both", value: 0.1 }, "80 ±0.1"],
    ["Two values", { "Upper value": "+0.2", "Lower value": "-0.1" }, { type: "limits", upper: 0.2, lower: -0.1 }, "80 +0.2/−0.1"],
    ["Fit", { Fit: "g6, slides with hardly any play" }, { type: "fit", code: "g6" }, "80 g6"],
  ])("T-DRAWUI-11 are set, shown and taken away again: %s", async (name, fields, tolerance, text) => {
    const sheet = await openSheet();
    await select(sheet, IDS.widthDimension);
    expect(canApply()).toBe(false);
    fill("Tolerance", name);
    for (const [label, value] of Object.entries(fields)) fill(label, value);
    await submit("Apply");
    await settle();
    expect(lastSent(sheet)).toMatchObject({ id: IDS.widthDimension, tolerance });
    expect(labelOf(sheet, IDS.widthDimension)).toBe(`Dimension ${text}`);
    expect(canApply()).toBe(false);

    fill("Tolerance", "None");
    await submit("Apply");
    await settle();
    expect(lastSent(sheet).tolerance).toBeUndefined();
    expect(labelOf(sheet, IDS.widthDimension)).toBe("Dimension 80");
  });

  it("T-DRAWUI-11 offer fits by name for lengths, diameters and holes, and not for the rest", async () => {
    const all = ["None", "One value with ±", "Two values", "Fit"];
    for (const [kind, choices] of [
      [{ type: "linear", a: edge(TOP_EDGE), b: null }, all],
      [{ type: "diameter", edge: edge(RIM) }, all],
      [{ type: "hole", edge: edge(RIM) }, all],
      [{ type: "radial", edge: edge(RIM) }, all.slice(0, 3)],
      [{ type: "angle", a: edge(TOP_EDGE), b: edge(RIGHT_EDGE) }, all.slice(0, 3)],
    ] as [DimensionKind, string[]][]) {
      const sheet = await openSheet(having(kind));
      await select(sheet, ADDED);
      expect(optionsOf("Tolerance"), kind.type).toEqual(choices);
      document.body.replaceChildren();
    }
    const sheet = await openSheet();
    await select(sheet, IDS.widthDimension);
    fill("Tolerance", "Fit");
    expect(optionsOf("Fit").map((text) => text.split(",")[0])).toEqual(["H7", "H8", "f7", "g6", "h6", "k6", "n6", "p6", "s6"]);
  });

  it("T-DRAWUI-11 are typed in the unit of the size", async () => {
    const angle: DimensionKind = { type: "angle", a: edge(TOP_EDGE), b: edge(RIGHT_EDGE) };
    const sheet = await openSheet((drawing, project) => {
      having(angle)(drawing);
      project.units = "inches";
    });
    await select(sheet, IDS.widthDimension);
    fill("Tolerance", "One value with ±");
    fill("Off by at most", "0.005");
    await submit("Apply");
    await select(sheet, ADDED);
    fill("Tolerance", "One value with ±");
    fill("Off by at most", "0.5");
    await submit("Apply");
    expect(sheet.sent().flat()).toMatchObject([
      { dimension: { tolerance: { type: "both", value: 0.127 } } },
      { dimension: { tolerance: { type: "both", value: 0.5 } } },
    ]);
  });

  it("T-DRAWUI-11 have a general one in the title block, with the usual texts to choose from", async () => {
    const { sent, container } = await openSheet();
    const field = screen.getByLabelText<HTMLInputElement>("General tolerance");
    expect([...field.list!.options].map(({ value }) => value)).toEqual(["ISO 2768-m", "ISO 2768-f"]);
    expect([field.value, canApply()]).toEqual(["", false]);
    fill("General tolerance", "ISO 2768-m");
    await submit("Apply");
    await settle();
    expect(sent().at(-1)).toMatchObject([{ type: "set_title_block", title_block: { tolerances: "ISO 2768-m" } }]);
    expect(container.querySelector(".dw-border")!.textContent).toContain("General toleranceISO 2768-m");
  });

  it("T-DRAWUI-11 wait for both values", async () => {
    const sheet = await openSheet();
    await select(sheet, IDS.widthDimension);
    fill("Tolerance", "Two values");
    expect(canApply()).toBe(false);
    fill("Upper value", "0.2");
    expect(canApply()).toBe(false);
    fill("Lower value", "0");
    expect(canApply()).toBe(true);
    fill("Upper value", "much");
    expect(canApply()).toBe(false);
  });

  it("T-DRAWUI-11 stay in the form when the session refuses them, which says why", async () => {
    const sheet = await openSheet();
    await select(sheet, IDS.widthDimension);
    fill("Tolerance", "One value with ±");
    fill("Off by at most", "0");
    sheet.fake.refuse("change_apply", { code: "INVALID_ARGS", message: "a tolerance is at least 0.001" });
    await submit("Apply");
    expect(screen.getByRole("alert").textContent).toBe("A tolerance is at least 0.001.");
    expect(screen.getByLabelText<HTMLInputElement>("Off by at most").value).toBe("0");
  });

  it("T-DRAWUI-11 follow a change by someone else", async () => {
    const sheet = await openSheet();
    await select(sheet, IDS.widthDimension);
    const [width] = sheet.fake.project.drawings[0]!.dimensions;
    const tolerance: DimensionTolerance = { type: "limits", upper: 0.3, lower: 0.1 };
    sheet.fake.change("agent", [{ type: "edit_dimension", drawing: IDS.drawing, dimension: { ...width!, tolerance } }]);
    await settle();
    expect(["Upper value", "Lower value"].map((label) => screen.getByLabelText<HTMLInputElement>(label).value)).toEqual(["0.3", "0.1"]);
  });

  it.each([
    ["hole", "Take its tolerance away, or delete it and add it again."],
    ["diameter", "Delete it and add it again."],
  ] as const)("T-DRAWUI-11 can be why a callout has no value, but no other dimension: %s", async (type, advice) => {
    const sheet = await openSheet(having({ type, edge: edge("gone") }, { type: "both", value: 0.1 }));
    await select(sheet, ADDED);
    expect(screen.getByRole("alert").textContent).toBe(`It has no value: the edge it measures is gone. ${advice}`);
  });
});
