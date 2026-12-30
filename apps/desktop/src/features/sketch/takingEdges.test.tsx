import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { onScreen } from "../../../test/support/fakeRenderer";
import { pick, press, submit } from "../../../test/support/form";
import { readable } from "../../../test/support/ids";
import { changeAs, openSample, settle } from "../../../test/support/open";
import { clickAt, dragTo, open as openSketch } from "../../../test/support/sketch";
import type { FakeBackend } from "../../dev/fakeBackend";
import { id, IDS } from "../../dev/sample";
import { solidsOf } from "../../dev/solids";
import type { SketchEdit, SketchEntity } from "../../shared/contract";
import { selection } from "../../shared/state/selection";
import { session } from "../../shared/state/session";
import { SketchPanel } from "./SketchPanel";

/** The sketch of the holes comes after the plate of 80 by 50, and before the holes. It has two points. */
const LID = IDS.holeSketch;
const [TOP, FRONT] = [1, 2];
const [TOP_IN_FRONT, TOP_AT_RIGHT, RIM_OF_HOLE] = [1, 4, 13];

const open = () => openSketch(undefined, LID);
const taken = (canvas: HTMLElement, kind: "path" | "circle") => [...canvas.querySelectorAll(`${kind}.sk-taken`)];
const asked = (fake: FakeBackend) =>
  fake.calls.filter(({ command }) => command === "tool_take_edges").map(({ args }) => args);
const isAsking = () => selection.get().request !== null;
const chosen = () => screen.getByRole("button", { name: "Take edges" }).getAttribute("aria-pressed");

async function take(kind: "face" | "edge", index: number) {
  const shape = await pick(IDS.bracket, kind, index);
  await settle();
  return shape;
}

/** All edges of the plate's upper side, without the window's help. */
async function withTop(fake: FakeBackend): Promise<SketchEntity[]> {
  const [plate] = solidsOf(fake.project.parts[0]!);
  const shapes = [plate!.topology.faces[TOP]!.reference];
  let made: SketchEntity[] = [];
  act(() => void ({ made } = fake.takeEdges("user", IDS.bracket, LID, shapes, false)));
  await settle();
  await settle();
  return made;
}

async function drag(canvas: HTMLElement, from: [number, number], to: [number, number]) {
  fireEvent.pointerDown(canvas, { button: 0, ...onScreen(...from) });
  dragTo(canvas, ...to);
  fireEvent.pointerUp(canvas, { button: 0, ...onScreen(...to) });
  await settle();
}

const changes = (fake: FakeBackend): SketchEdit[][] =>
  readable(fake.applied.map(({ commands }) => commands)).map(([command]) => {
    if (command?.type !== "edit_sketch" || command.sketch !== LID) throw new Error(`Sent ${command?.type}.`);
    return command.edits;
  });

describe("T-SKETCHUI-23 edges of the body in a sketch", () => {
  it("T-SKETCHUI-23 takes all edges of a face as lines of their own colour, in one step", async () => {
    const { fake, canvas } = await open();
    press("Take edges");
    const face = await take("face", TOP);
    expect(asked(fake)).toEqual([{ part: IDS.bracket, sketch: LID, shapes: [face], construction: false }]);
    expect([taken(canvas, "path").length, taken(canvas, "circle").length]).toEqual([4, 4]);
    expect(taken(canvas, "path").every(({ classList }) => classList.contains("sk-fixed"))).toBe(true);
    expect(session.get().snapshot?.undo).toEqual({ label: "Take edges", actor: "user" });
    expect(screen.getByText("Purple geometry follows edges of the body.")).toBeDefined();
    expect(screen.queryByText("Left out")).toBeNull();
  });

  it("T-SKETCHUI-23 takes construction lines where those are asked for", async () => {
    const { fake, canvas } = await open();
    press("Construction");
    press("Take edges");
    await take("edge", TOP_IN_FRONT);
    expect(asked(fake)).toMatchObject([{ construction: true }]);
    expect(taken(canvas, "path").map(({ classList }) => classList.contains("sk-construction"))).toEqual([true]);
  });

  it("T-SKETCHUI-23 takes an edge once at a double click, and the next one from the same corner", async () => {
    vi.spyOn(performance, "now").mockReturnValue(1_000);
    const { fake, canvas } = await open();
    press("Take edges");
    await take("edge", TOP_IN_FRONT);
    await take("edge", TOP_IN_FRONT);
    expect(asked(fake)).toHaveLength(1);
    expect(screen.queryByRole("alert")).toBeNull();
    await take("edge", TOP_AT_RIGHT);
    expect([taken(canvas, "path").length, taken(canvas, "circle").length]).toEqual([2, 3]);
  });

  it("T-SKETCHUI-23 names what it leaves out, until the next click", async () => {
    await open();
    press("Take edges");
    await take("face", FRONT);
    const lines = [...screen.getByRole("status").querySelectorAll("p")].map(({ textContent }) => textContent);
    expect(lines).toEqual([
      "1 edge that would lie on another one.",
      "2 edges, each of which stands at a right angle to the sketch.",
    ]);
    await take("edge", TOP_AT_RIGHT);
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("T-SKETCHUI-23 says why the sketch cannot take an edge", async () => {
    const { fake } = await open();
    const before = structuredClone(fake.project);
    press("Take edges");
    await take("edge", RIM_OF_HOLE);
    expect(screen.getByRole("alert").textContent).toBe(
      "The edge is made after the sketch, which can only follow what is there before it.",
    );
    expect(fake.project).toEqual(before);
    expect(isAsking(), "the next click takes another one").toBe(true);
  });

  it("T-SKETCHUI-23 cannot be dragged, and moves only the other end of a line that begins there", async () => {
    const { fake, canvas } = await open();
    const made = await withTop(fake);
    expect(taken(canvas, "path")).toHaveLength(4);
    await drag(canvas, [40, 0], [40, 10]);
    await drag(canvas, [80, 50], [75, 45]);
    expect([fake.count("change_preview"), fake.count("change_apply")]).toEqual([0, 0]);

    const isOrigin = ({ geometry }: SketchEntity) => geometry.type === "point" && Math.hypot(...geometry.at) === 0;
    const start = made.find(isOrigin)!.id;
    const line: SketchEntity = { id: id(130), construction: false, geometry: { type: "line", start, end: id(120) } };
    const edits: SketchEdit[] = [{ type: "add_entity", entity: line }];
    await changeAs(fake, "agent", [{ type: "edit_sketch", part: IDS.bracket, sketch: LID, edits }]);
    await drag(canvas, [10, 12.5], [13, 12.5]);
    expect(changes(fake)).toEqual([[{ type: "move_point", point: id(120), to: [23, 25] }]]);
  });

  it("T-SKETCHUI-23 asks for shapes of the model only as long as it is chosen", async () => {
    const { view } = await open();
    fireEvent.keyDown(document.body, { key: "e" });
    expect([chosen(), isAsking()]).toEqual(["true", true]);
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect([chosen(), isAsking()]).toEqual(["false", false]);

    press("Take edges");
    press("Change plane");
    expect(chosen()).toBe("false");
    expect(screen.getByRole("button", { name: "Move sketch" })).toBeDefined();
    press("Take edges");
    expect(screen.queryByRole("button", { name: "Move sketch" })).toBeNull();
    expect(isAsking()).toBe(true);
    view.unmount();
    expect(isAsking()).toBe(false);
  });

  it("T-SKETCHUI-23 is not offered before there is a body", async () => {
    await openSketch();
    const button = screen.getByRole<HTMLButtonElement>("button", { name: "Take edges: no body comes before this sketch" });
    expect(button.disabled).toBe(true);
    fireEvent.keyDown(document.body, { key: "e" });
    expect(isAsking()).toBe(false);
  });

  it("T-SKETCHUI-23 lets go of the selected ones, which are ordinary lines then", async () => {
    const { fake, canvas } = await open();
    expect(screen.queryByRole("button", { name: /^Let go/ })).toBeNull();
    await withTop(fake);
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Let go of edges" }).disabled).toBe(true);
    await clickAt(canvas, 40, 0);
    const line = canvas.querySelector("path.sk-selected")!.getAttribute("data-entity")!;
    await submit("Let go of edges");
    expect(fake.applied.map(({ commands }) => commands)).toEqual([
      [{ type: "edit_sketch", part: IDS.bracket, sketch: LID, edits: [{ type: "let_go", entity: line }] }],
    ]);
    expect(session.get().snapshot?.undo?.label).toBe("Let go of edges");
    expect(taken(canvas, "path")).toHaveLength(3);
    expect(canvas.querySelector(`path[data-entity="${line}"]`)?.classList).not.toContain("sk-taken");
  });

  it("T-SKETCHUI-23 lets go of all lost edges at once when the sketch cannot be drawn on", async () => {
    const fake = await openSample();
    const made = await withTop(fake);
    const lost = made.filter(({ follows }) => follows).slice(0, 2).map((curve) => curve.id);
    fake.solve = (_, state) => {
      const message = "2 edges that the sketch follows are gone or have another form";
      state.features[LID] = { type: "failed", code: "REF_LOST", message };
      state.strays[LID] = lost;
      delete state.sketch_planes[LID];
    };
    await changeAs(fake, "agent", [{ type: "rename_project", name: "New" }]);
    render(<SketchPanel target={{ part: IDS.bracket, feature: LID }} plane={undefined} />);
    expect(screen.getByRole("alert").textContent).toBe("2 edges that the sketch follows are gone or have another form.");
    expect(screen.getByText("Let go of the lost edges to draw on it again. Their lines stay where they were.")).toBeDefined();
    await submit("Let go of lost edges");
    expect(fake.applied.at(-1)?.commands).toEqual([
      { type: "edit_sketch", part: IDS.bracket, sketch: LID, edits: lost.map((entity) => ({ type: "let_go", entity })) },
    ]);
  });
});
