import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { onScreen } from "../../../test/support/fakeRenderer";
import { holdBack, holdBackChanges } from "../../../test/support/form";
import { readable } from "../../../test/support/ids";
import { settle } from "../../../test/support/open";
import { dragTo, emptied, open, sent } from "../../../test/support/sketch";
import type { FakeBackend } from "../../dev/fakeBackend";
import { id, IDS } from "../../dev/sample";
import type { Project, SketchEdit, SketchEntity } from "../../shared/contract";
import { editor } from "./editor";

const grab = (canvas: HTMLElement, x: number, y: number) => fireEvent.pointerDown(canvas, { button: 0, ...onScreen(x, y) });

async function letGo(canvas: HTMLElement, x: number, y: number): Promise<void> {
  fireEvent.pointerUp(canvas, { button: 0, ...onScreen(x, y) });
  await settle();
}

const move = (point: number, x: number, y: number): SketchEdit => ({ type: "move_point", point: id(point), to: [x, y] });

const lastPreview = (fake: FakeBackend) =>
  readable(fake.calls.filter(({ command }) => command === "change_preview").at(-1)?.args);
const asking = (edits: SketchEdit[]) => ({
  part: IDS.bracket,
  commands: [{ type: "edit_sketch", part: IDS.bracket, sketch: IDS.outline, edits }],
});

const drawn = (...entities: SketchEntity[]) => (project: Project) => {
  emptied(project);
  const kind = project.parts[0]?.features[0]?.kind;
  if (kind?.type === "sketch") kind.sketch.entities = entities;
};
const dotAt = (number: number, x: number, y: number): SketchEntity => ({
  id: id(number),
  construction: false,
  geometry: { type: "point", at: [x, y] },
});
const [centre, right, top] = [dotAt(150, 10, 10), dotAt(151, 30, 10), dotAt(152, 10, 30)];

describe("T-SKETCHUI-02 dragging", () => {
  const positionOf = (view: { container: HTMLElement }, point: number) => {
    const dot = view.container.querySelector(`circle[data-entity="${id(point)}"]`);
    return ["cx", "cy"].map((axis) => Math.round(Number(dot?.getAttribute(axis))));
  };

  it("T-SKETCHUI-02 previews while a point is dragged and commits once on release", async () => {
    const { fake, view, canvas } = await open();
    // The solver keeps the point on its upright line, whatever the pointer does.
    fake.solve = (_, state) => {
      const at = state.sketch_points[IDS.outline]?.[id(102)];
      if (at) state.sketch_points[IDS.outline]![id(102)] = [80, at[1]];
    };
    grab(canvas, 80, 50);
    dragTo(canvas, 84, 56);
    await settle();
    expect(fake.applied).toEqual([]);
    expect(positionOf(view, 102)).toEqual([800, 20]);
    dragTo(canvas, 85, 60);
    await settle();
    await letGo(canvas, 85, 60);
    expect(sent(fake)).toEqual([[move(102, 85, 60)]]);
    expect(lastPreview(fake)).toEqual(asking([move(102, 85, 60)]));
    expect(fake.revision).toBe(2);
    expect(fake.snapshot().undo).toEqual({ actor: "user", label: "Move sketch geometry" });
  });

  it.each<[string, (project: Project) => void, [number, number], SketchEdit[]]>([
    ["a line", () => undefined, [80, 25], [move(101, 85, 2), move(102, 85, 52)]],
    [
      "a circle",
      drawn(centre, { id: id(153), construction: false, geometry: { type: "circle", center: id(150), radius: 20 } }),
      [30, 10],
      [{ type: "set_circle_radius", circle: id(153), radius: 25.08 }],
    ],
    [
      "an arc",
      drawn(centre, right, top, {
        id: id(153),
        construction: false,
        geometry: { type: "arc", center: id(150), start: id(151), end: id(152) },
      }),
      [24.142, 24.142],
      [move(150, 15, 12), move(151, 35, 12), move(152, 15, 32)],
    ],
  ])("T-SKETCHUI-02 asks for the same with %s in the preview and on release", async (_, prepare, [x, y], edits) => {
    const { fake, canvas } = await open(prepare);
    grab(canvas, x, y);
    dragTo(canvas, x + 5, y + 2);
    await settle();
    expect(lastPreview(fake)).toEqual(asking(edits));
    await letGo(canvas, x + 5, y + 2);
    expect(sent(fake)).toEqual([edits]);
  });

  it("T-SKETCHUI-02 changes nothing when a point is only clicked", async () => {
    const { fake, canvas } = await open();
    grab(canvas, 80, 50);
    dragTo(canvas, 80.2, 50.2);
    await letGo(canvas, 80.2, 50.2);
    expect(fake.count("change_preview")).toBe(0);
    expect(fake.applied).toEqual([]);
  });

  it("T-SKETCHUI-02 asks for one preview at a time and skips overtaken positions", async () => {
    const { fake, canvas } = await open();
    const answerNext = holdBack(fake, "change_preview", () => fake.snapshot().parts[IDS.bracket]);
    grab(canvas, 80, 50);
    for (const y of [51, 52, 53, 54]) dragTo(canvas, 80, y);
    await settle();
    expect(fake.count("change_preview")).toBe(1);
    await answerNext();
    expect(fake.count("change_preview")).toBe(2);
    expect(lastPreview(fake)).toEqual(asking([move(102, 80, 54)]));
  });

  it("T-SKETCHUI-02 returns to the session's sketch when the move is refused", async () => {
    const { fake, view, canvas } = await open();
    grab(canvas, 80, 50);
    dragTo(canvas, 80, 58);
    await settle();
    fake.refuse("change_apply", { code: "KERNEL_TIMEOUT", message: "The kernel took too long." });
    await letGo(canvas, 80, 58);
    expect(positionOf(view, 102)).toEqual([800, 50]);
    expect(screen.getByRole("alert").textContent).toContain("The kernel took too long.");
  });

  it("T-SKETCHUI-02 shows the last preview until the move is answered, also while the next drag runs", async () => {
    const { fake, view, canvas } = await open();
    const answerNext = holdBackChanges(fake);
    grab(canvas, 80, 50);
    dragTo(canvas, 80, 56);
    await settle();
    await letGo(canvas, 80, 56);
    expect(positionOf(view, 102)).toEqual([800, 20]);

    grab(canvas, 80, 56);
    dragTo(canvas, 80, 58);
    await settle();
    await answerNext();
    expect(positionOf(view, 102)).toEqual([800, 10]);
    await letGo(canvas, 80, 58);
    await answerNext();
    expect(sent(fake)).toEqual([[move(102, 80, 56)], [move(102, 80, 58)]]);
    expect(positionOf(view, 102)).toEqual([800, 10]);
    expect(editor.get().preview).toBeNull();
  });

  it("T-SKETCHUI-02 lets go when another button hides that the left one was released", async () => {
    const { fake, canvas } = await open();
    grab(canvas, 80, 50);
    dragTo(canvas, 84, 56);
    fireEvent.pointerMove(canvas, { buttons: 2, ...onScreen(90, 60) });
    await settle();
    expect(sent(fake)).toEqual([[move(102, 84, 56)]]);
    fireEvent.pointerMove(canvas, { buttons: 0, ...onScreen(95, 60) });
    await letGo(canvas, 95, 60);
    expect(fake.applied).toHaveLength(1);
  });

  it("T-SKETCHUI-02 leaves nothing behind when the sketch is closed during a drag", async () => {
    const { fake, view, canvas } = await open();
    const answerNext = holdBack(fake, "change_preview", () => fake.snapshot().parts[IDS.bracket]);
    grab(canvas, 80, 50);
    dragTo(canvas, 84, 56);
    view.unmount();
    await answerNext();
    expect(editor.get().preview).toBeNull();
    expect(fake.applied).toEqual([]);
  });

  it("T-SKETCHUI-02 keeps the session's colours, because a held point only looks constrained", async () => {
    const { fake, view, canvas } = await open(drawn(centre, right));
    fake.on("change_preview", () => {
      const state = fake.snapshot().parts[IDS.bracket]!;
      return { ...state, features: { [IDS.outline]: { type: "ok", under_constrained: [] } } };
    });
    grab(canvas, 30, 10);
    dragTo(canvas, 34, 12);
    await settle();
    expect(editor.get().preview).not.toBeNull();
    expect(view.container.querySelector(`circle[data-entity="${id(151)}"]`)?.classList).toContain("sk-free");
  });
});
