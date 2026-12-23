import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { onScreen } from "../../../test/support/fakeRenderer";
import { holdBack, holdBackChanges, press } from "../../../test/support/form";
import { settle } from "../../../test/support/open";
import { clickAt, emptied, entity, level, line, open, point, sent } from "../../../test/support/sketch";
import { id, IDS } from "../../dev/sample";
import type { Command, ConstraintRule, SketchEdit } from "../../shared/contract";
import { undo } from "../../shared/state/session";

const constraint = (name: string, rule: ConstraintRule): SketchEdit => ({
  type: "add_constraint",
  constraint: { id: name, rule },
});

const CHAIN: [number, number][] = [[10, 10], [30, 10], [40, 30], [10, 10]];
const CHAIN_EDITS: SketchEdit[][] = [
  [point("#1", 10, 10), point("#2", 30, 10), line("#3", "#1", "#2"), level("#4", "horizontal", "#3")],
  [point("#5", 40, 30), line("#6", "#2", "#5")],
  [line("#7", "#5", "#1")],
];

describe("T-SKETCHUI-01 drawing", () => {
  it.each([
    [
      "Rectangle",
      [[10, 10], [50, 30]],
      [
        point("#1", 10, 10),
        point("#2", 50, 10),
        point("#3", 50, 30),
        point("#4", 10, 30),
        line("#5", "#1", "#2"),
        level("#6", "horizontal", "#5"),
        line("#7", "#2", "#3"),
        level("#8", "vertical", "#7"),
        line("#9", "#3", "#4"),
        level("#10", "horizontal", "#9"),
        line("#11", "#4", "#1"),
        level("#12", "vertical", "#11"),
      ],
    ],
    [
      "Circle",
      [[20, 20], [26, 28]],
      [point("#1", 20, 20), entity("#2", { type: "circle", center: "#1", radius: 10 })],
    ],
    [
      "Arc",
      [[20, 20], [30, 20], [20, 35]],
      [
        point("#1", 20, 20),
        point("#2", 30, 20),
        point("#3", 20, 30),
        entity("#4", { type: "arc", center: "#1", start: "#2", end: "#3" }),
      ],
    ],
    ["Point", [[12, 7]], [point("#1", 12, 7)]],
  ] as [string, [number, number][], SketchEdit[]][])("T-SKETCHUI-01 draws a %s as one change", async (tool, clicks, edits) => {
    const { fake, canvas } = await open(emptied);
    press(tool);
    for (const [x, y] of clicks) await clickAt(canvas, x, y);
    expect(sent(fake)).toEqual([edits]);
  });

  it("T-SKETCHUI-01 draws a chain of lines that share their points", async () => {
    const { fake, canvas } = await open(emptied);
    press("Line");
    for (const [x, y] of CHAIN) await clickAt(canvas, x, y);
    // The chain is closed, so this click starts a new one.
    await clickAt(canvas, 60, 20);
    expect(sent(fake)).toEqual(CHAIN_EDITS);
  });

  it("T-SKETCHUI-01 closes a chain on a point that the session has not confirmed yet", async () => {
    const { fake, canvas } = await open(emptied);
    const answerNext = holdBackChanges(fake);
    press("Line");
    for (const [x, y] of CHAIN) await clickAt(canvas, x, y);
    for (const _ of CHAIN_EDITS) await answerNext();
    await clickAt(canvas, 60, 20);
    expect(sent(fake)).toEqual(CHAIN_EDITS);
  });

  it("T-SKETCHUI-01 begins a new chain after the last line was undone", async () => {
    const { fake, canvas } = await open(emptied);
    press("Line");
    await clickAt(canvas, 10, 10);
    await clickAt(canvas, 30, 10);
    await act(undo);
    await clickAt(canvas, 50, 40);
    expect(fake.applied).toHaveLength(1);
    await clickAt(canvas, 60, 20);
    expect(sent(fake)[1]).toEqual([point("#5", 50, 40), point("#6", 60, 20), line("#7", "#5", "#6")]);
  });

  it("T-SKETCHUI-01 undoes a line that was still on its way, not the change before it", async () => {
    const { fake, canvas } = await open(emptied);
    const answerNext = holdBackChanges(fake);
    press("Line");
    await clickAt(canvas, 10, 10);
    await clickAt(canvas, 30, 10);
    act(() => void undo());
    await settle();
    expect(fake.count("change_undo")).toBe(0);
    await answerNext();
    expect(fake.count("change_undo")).toBe(1);
    expect(fake.snapshot().redo?.label).toBe("Draw line");
  });

  it("T-SKETCHUI-01 keeps an arc's end on the curve it was clicked on", async () => {
    const { fake, canvas } = await open();
    press("Arc");
    for (const [x, y] of [[40, 25], [40, 45], [80, 35]] as const) await clickAt(canvas, x, y);
    expect(sent(fake)[0]).toEqual([
      point("#1", 40, 25),
      point("#2", 40, 45),
      point("#3", 80, 35),
      constraint("#4", { type: "point_on", point: "#3", curve: id(105) }),
      entity("#5", { type: "arc", center: "#1", start: "#3", end: "#2" }),
    ]);
  });

  it("T-SKETCHUI-01 waits for another click when an arc would start on its own centre", async () => {
    const { fake, canvas } = await open(emptied);
    press("Arc");
    for (const [x, y] of [[20, 20], [20, 20], [30, 20], [20, 35]] as const) await clickAt(canvas, x, y);
    expect(sent(fake)[0]?.at(-1)).toEqual(entity("#4", { type: "arc", center: "#1", start: "#2", end: "#3" }));
  });

  it.each<[string, [number, number], ConstraintRule]>([
    ["a curve", [80, 35], { type: "point_on", point: "#3", curve: id(105) }],
    ["the middle of a line", [80, 25], { type: "midpoint", point: "#3", line: id(105) }],
  ])("T-SKETCHUI-01 keeps a circle on %s it was drawn through, without a place to drill", async (_, rim, rule) => {
    const { fake, canvas } = await open();
    press("Circle");
    await clickAt(canvas, 40, 20);
    await clickAt(canvas, ...rim);
    expect(sent(fake)[0]).toEqual([
      point("#1", 40, 20),
      entity("#2", { type: "circle", center: "#1", radius: expect.closeTo(Math.hypot(40, rim[1] - 20), 3) }),
      { type: "add_entity", entity: { id: "#3", construction: true, geometry: { type: "point", at: rim } } },
      constraint("#4", rule),
      constraint("#5", { type: "point_on", point: "#3", curve: "#2" }),
    ]);
  });

  it("T-SKETCHUI-01 lets clicks through dimensions and symbols while a shape is drawn", async () => {
    await open();
    const isInTheWay = () => screen.getByRole("button", { name: "Distance 80" }).closest('[pointer-events="none"]') === null;
    expect(isInTheWay()).toBe(true);
    press("Line");
    expect(isInTheWay()).toBe(false);
  });

  it("T-SKETCHUI-01 draws an arc clockwise when the pointer went around that way", async () => {
    const { fake, canvas } = await open(emptied);
    press("Arc");
    await clickAt(canvas, 20, 20);
    await clickAt(canvas, 30, 20);
    // Clockwise over the lower half, a little past the upper point, and back to it.
    for (const [x, y] of [[20, 10], [10, 20], [24, 30]] as const) fireEvent.pointerMove(canvas, onScreen(x, y));
    await clickAt(canvas, 20, 30);
    expect(sent(fake)[0]?.at(-1)).toEqual(entity("#4", { type: "arc", center: "#1", start: "#3", end: "#2" }));
  });

  it("T-SKETCHUI-01 pins a point drawn on the origin and shares a point it hits", async () => {
    const { fake, canvas } = await open(emptied);
    press("Circle");
    await clickAt(canvas, 0.6, -0.6);
    await clickAt(canvas, 0, 10);
    expect(sent(fake)[0]).toEqual([
      point("#1", 0, 0),
      { type: "add_constraint", constraint: { id: "#2", rule: { type: "fixed", point: "#1", at: [0, 0] } } },
      entity("#3", { type: "circle", center: "#1", radius: 10 }),
    ]);
  });

  it("T-SKETCHUI-01 draws construction geometry when that is switched on", async () => {
    const { fake, canvas } = await open(emptied);
    press("Construction");
    press("Line");
    await clickAt(canvas, 10, 10);
    await clickAt(canvas, 40, 30);
    expect(sent(fake)[0]?.at(-1)).toMatchObject({ entity: { construction: true, geometry: { type: "line" } } });
  });

  it("T-SKETCHUI-01 shows shapes where the solver put them, not where they were drawn", async () => {
    const { fake, view, canvas } = await open(emptied);
    fake.solve = (_, state) => {
      const [first] = Object.keys(state.sketch_points[IDS.outline] ?? {});
      if (first) state.sketch_points[IDS.outline]![first] = [12, 10];
    };
    press("Line");
    await clickAt(canvas, 10, 10);
    await clickAt(canvas, 30, 10);
    const drawn = view.container.querySelector("path[data-entity]");
    expect(drawn?.getAttribute("d")).toBe("M460.00 250.00L550.00 250.00");
  });

  it("T-SKETCHUI-01 shows nothing new while the change is only on its way, or after it was refused", async () => {
    const { fake, view, canvas } = await open(emptied);
    const field = "edits[0].entities";
    const reason = "a sketch can have at most 9 points and curves";
    fake.refuse("change_apply", { code: "INVALID_ARGS", message: `invalid value for ${field}: ${reason}`, details: { field } });
    press("Point");
    await clickAt(canvas, 10, 10);
    expect(view.container.querySelector("[data-entity]")).toBeNull();
    expect(screen.getByRole("alert").textContent).toBe("A sketch can have at most 9 points and curves.");
  });

  it("T-SKETCHUI-01 still says that a shape was refused when the next one is accepted", async () => {
    const { fake, canvas } = await open(emptied);
    let isFirst = true;
    const answerNext = holdBack(fake, "change_apply", ({ commands }) => {
      if (!isFirst) return fake.change("user", commands as Command[]);
      isFirst = false;
      throw { code: "BUILD_FAILED", message: "the point cannot be added", details: null };
    });
    press("Point");
    await clickAt(canvas, 10, 10);
    await clickAt(canvas, 30, 20);
    await answerNext();
    await answerNext();
    expect(fake.revision).toBe(2);
    expect(screen.getByRole("alert").textContent).toContain("The point cannot be added.");
    await clickAt(canvas, 50, 30);
    expect(screen.queryByRole("alert")).toBeNull();
    await answerNext();
  });
});
