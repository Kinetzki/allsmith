import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { onScreen } from "../../../test/support/fakeRenderer";
import { fill, press, tick } from "../../../test/support/form";
import { readable } from "../../../test/support/ids";
import { settle } from "../../../test/support/open";
import { clickAt, emptied, open, target } from "../../../test/support/sketch";
import type { FakeBackend } from "../../dev/fakeBackend";
import { id } from "../../dev/sample";
import type { Project, SketchTool } from "../../shared/contract";
import { session } from "../../shared/state/session";

/** The sample's sketch is a plate of 80 by 50. Its corners are 100 to 103 and its sides 104 to 107, from below on. */
const [CORNER, TOP] = [id(102), id(106)];
const SIDES = [104, 105, 106, 107].map(id);

const asked = (fake: FakeBackend, command: string) =>
  readable(fake.calls.filter((call) => call.command === command).map(({ args }) => args));
const used = (fake: FakeBackend) => asked(fake, "tool_use_in_sketch");
const previewed = (fake: FakeBackend) => asked(fake, "tool_preview_in_sketch").at(-1)?.tool;
const request = (tool: Partial<SketchTool>, points: unknown[] = []) => ({ part: target.part, sketch: target.feature, points, tool });

async function moveTo(canvas: HTMLElement, x: number, y: number) {
  fireEvent.pointerMove(canvas, onScreen(x, y));
  await settle();
}

const shown = (canvas: HTMLElement, name: string) => canvas.querySelectorAll(`.sk-${name}`).length;
const label = () => session.get().snapshot?.undo?.label;
const box = (name: string) => within(screen.getByRole("group", { name: `${name} options` }));

const ends = (x: number, y: number) => ({ type: "add_entity", entity: { geometry: { type: "point", at: [x, y] } } });

describe("T-SKETCHUI-22 tools of the sketch", () => {
  it.each<[string, [number, number][], SketchTool, string]>([
    [
      "Slot",
      [[20, 20], [50, 20.5]],
      { type: "slot", from: [20, 20], to: [50, 20], width: 5, construction: false },
      "Draw slot",
    ],
    [
      "Polygon",
      [[40, 25]],
      { type: "polygon", center: [40, 25], sides: 6, across: 10, angle: 90, construction: false },
      "Draw polygon",
    ],
    ["Round corner", [[80, 50]], { type: "round_corner", point: CORNER, radius: 2 }, "Round corner"],
    ["Bevel corner", [[79.8, 50.1]], { type: "bevel_corner", point: CORNER, size: 1 }, "Bevel corner"],
    ["Trim", [[30, 50.1]], { type: "trim", curve: TOP, at: [30, 50] }, "Trim curve"],
    [
      "Offset curves",
      [[80, 20]],
      { type: "offset", curves: [SIDES[1]!, SIDES[2]!, SIDES[3]!, SIDES[0]!], distance: 2, closed: false },
      "Offset curves",
    ],
  ])("T-SKETCHUI-22 shows what %s will do, and the click sends one request", async (name, clicks, wish, step) => {
    const { fake, canvas } = await open();
    press(name);
    const last = clicks.at(-1)!;
    for (const [x, y] of clicks.slice(0, -1)) await clickAt(canvas, x, y);
    await moveTo(canvas, ...last);
    expect(previewed(fake)).toEqual(wish);
    expect([shown(canvas, "proposed") > 0, shown(canvas, "going")]).toEqual([wish.type !== "trim", expected(wish.type)]);
    expect(used(fake)).toEqual([]);

    await clickAt(canvas, ...last);
    expect(used(fake)).toEqual([request(wish)]);
    expect(label()).toBe(step);
    expect([shown(canvas, "proposed"), shown(canvas, "going")], "nothing new until the pointer moves").toEqual([0, 0]);
  });

  it("T-SKETCHUI-22 mirrors what was selected before", async () => {
    const { fake, canvas } = await open();
    const mirror = screen.getByRole<HTMLButtonElement>("button", { name: "Mirror: select what to copy first" });
    expect(mirror.disabled).toBe(true);
    fireEvent.keyDown(window, { key: "m" });
    expect(screen.queryByRole("group", { name: "Mirror options" })).toBeNull();

    await clickAt(canvas, 40, 50);
    press("Mirror");
    await clickAt(canvas, 80, 30);
    expect(used(fake)).toEqual([request({ type: "mirror", entities: [TOP], line: SIDES[1]! })]);
    expect(label()).toBe("Mirror in sketch");
  });

  it("T-SKETCHUI-22 lets a shape hold on to what was clicked, in the same step", async () => {
    const { fake, canvas } = await open();
    press("Slot");
    await clickAt(canvas, 80, 50);
    await clickAt(canvas, 40, 0);
    const [{ points, tool }] = used(fake) as [{ points: unknown[]; tool: SketchTool }];
    expect(tool).toMatchObject({ from: CORNER, to: "#1" });
    expect(points).toMatchObject([ends(40, 0), { constraint: { rule: { type: "midpoint", point: "#1", line: SIDES[0] } } }]);
    expect(label()).toBe("Draw slot");
  });

  it("T-SKETCHUI-22 holds a polygon at the origin", async () => {
    const { fake, canvas } = await open(emptied);
    press("Polygon");
    await moveTo(canvas, 0.2, 0);
    expect(previewed(fake)).toMatchObject({ center: [0, 0] });
    await clickAt(canvas, 0.2, 0);
    const [{ points, tool }] = used(fake) as [{ points: unknown[]; tool: SketchTool }];
    expect(tool).toMatchObject({ center: "#1" });
    expect(points).toMatchObject([ends(0, 0), { constraint: { rule: { type: "fixed", point: "#1", at: [0, 0] } } }]);
  });

  it("T-SKETCHUI-22 takes the numbers that are typed beside the picture, and keeps them", async () => {
    const { fake, canvas } = await open();
    press("Polygon");
    fill("Sides", "5");
    fill("Across flats", "12.5");
    fill("Turn", "-30");
    await moveTo(canvas, 40, 25);
    expect(previewed(fake)).toMatchObject({ sides: 5, across: 12.5, angle: 60 });

    fill("Across flats", "wide");
    await moveTo(canvas, 40, 26);
    expect(shown(canvas, "proposed")).toBe(0);
    await clickAt(canvas, 40, 26);
    expect(used(fake)).toEqual([]);

    fill("Across flats", "8");
    press("Trim");
    press("Polygon");
    expect(box("Polygon").getByLabelText<HTMLInputElement>("Across flats").value).toBe("8");
    await clickAt(canvas, 40, 25);
    expect(used(fake)).toMatchObject([{ tool: { sides: 5, across: 8 } }]);
  });

  it("T-SKETCHUI-22 begins with round numbers in inches as well", async () => {
    const { fake, canvas } = await open((project: Project) => void (project.units = "inches"));
    press("Slot");
    expect(box("Slot").getByLabelText<HTMLInputElement>("Width").value).toBe("0.25");
    await clickAt(canvas, 20, 20);
    await clickAt(canvas, 60, 20);
    expect(used(fake)).toMatchObject([{ tool: { width: 6.35 } }]);
  });

  it("T-SKETCHUI-22 says beside the tool why it does not work, until it does", async () => {
    const { canvas } = await open();
    press("Round corner");
    fill("Radius", "60");
    await moveTo(canvas, 80, 50);
    expect(box("Round corner").getByRole("alert").textContent).toBe("This does not fit, at most 49.999 mm do.");
    expect([shown(canvas, "proposed"), shown(canvas, "going")]).toEqual([0, 0]);
    fill("Radius", "10");
    await settle();
    expect(box("Round corner").queryByRole("alert")).toBeNull();
    expect(shown(canvas, "proposed")).toBeGreaterThan(0);
  });

  it("T-SKETCHUI-22 names the constraints that had to go", async () => {
    const { canvas } = await open();
    press("Trim");
    await moveTo(canvas, 30, 50);
    expect(canvas.querySelector(`[data-constraint="${id(112)}"]`)!.classList).toContain("sk-conflict");
    await clickAt(canvas, 30, 50);
    expect(box("Trim").getByRole("status").textContent).toBe("Went with it: horizontal.");
    press("Offset curves");
    expect(box("Offset curves").queryByRole("status")).toBeNull();
  });

  it("T-SKETCHUI-22 does nothing twice when a click is one too many", async () => {
    const { fake, canvas } = await open();
    press("Offset curves");
    await clickAt(canvas, 80, 20);
    await clickAt(canvas, 80, 20);
    expect(used(fake)).toHaveLength(1);
    await clickAt(canvas, 80, 30);
    expect(used(fake)).toHaveLength(2);
  });

  it("T-SKETCHUI-22 goes along a chain up to where it ends or branches", async () => {
    const { fake, canvas } = await open((project) => {
      const { kind } = project.parts[0]!.features[0]!;
      if (kind.type !== "sketch") return;
      kind.sketch.entities = kind.sketch.entities.filter((entity) => entity.id !== TOP);
      kind.sketch.constraints = [];
    });
    press("Offset curves");
    tick("Closed wall");
    await moveTo(canvas, 80, 20);
    expect(previewed(fake)).toEqual({ type: "offset", curves: [SIDES[3], SIDES[0], SIDES[1]], distance: 2, closed: true });
    tick("Other side");
    await moveTo(canvas, 40, 0);
    expect(previewed(fake)).toMatchObject({ distance: -2 });
  });

  it("T-SKETCHUI-22 steps back with Escape: from the first click, then from the tool", async () => {
    const { fake, canvas } = await open();
    const isPressed = () => screen.getByRole("button", { name: "Slot" }).getAttribute("aria-pressed") === "true";
    fireEvent.keyDown(window, { key: "u" });
    expect(isPressed()).toBe(true);
    screen.getByText("Click the centre of one end.");
    await clickAt(canvas, 20, 20);
    screen.getByText("Click the centre of the other end.");
    await moveTo(canvas, 40, 20);
    expect(shown(canvas, "proposed")).toBeGreaterThan(0);
    fireEvent.keyDown(window, { key: "Escape" });
    await settle();
    expect(shown(canvas, "proposed")).toBe(0);
    expect(isPressed()).toBe(true);
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByRole("group", { name: "Slot options" })).toBeNull();
    expect(used(fake)).toEqual([]);
  });

  it("T-SKETCHUI-22 draws slots and polygons as construction lines while that is chosen", async () => {
    const { fake, canvas } = await open(emptied);
    press("Construction");
    press("Polygon");
    await moveTo(canvas, 40, 25);
    expect(shown(canvas, "helping")).toBeGreaterThan(0);
    await clickAt(canvas, 40, 25);
    expect(used(fake)).toMatchObject([{ tool: { construction: true } }]);
  });
});

/** How many curves the picture shows as going. */
function expected(tool: SketchTool["type"]): number {
  return { slot: 0, polygon: 0, offset: 0, mirror: 0, trim: 1, round_corner: 2, bevel_corner: 2 }[tool];
}
