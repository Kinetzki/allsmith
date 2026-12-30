import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { camera } from "../../../test/support/fakeRenderer";
import { doubleClick, fill, holdBack, holdBackChanges, pick, press, submit } from "../../../test/support/form";
import { openSample, settle } from "../../../test/support/open";
import { clickAt, editsOf, emptied, open, sent, target } from "../../../test/support/sketch";
import { id, IDS } from "../../dev/sample";
import type { Command, FeatureStatus } from "../../shared/contract";
import { loadTopology } from "../../shared/state/topology";
import { startTask, workspace } from "../../shared/state/workspace";
import { editor } from "./editor";
import { SketchPanel } from "./index";

describe("T-SKETCHUI-01 constraining", () => {
  it("T-SKETCHUI-01 constrains the lines that were picked", async () => {
    const { fake, canvas } = await open();
    expect(screen.getByRole<HTMLButtonElement>("button", { name: /^Parallel:/ }).disabled).toBe(true);
    await clickAt(canvas, 30, 0);
    await clickAt(canvas, 30, 50, { ctrlKey: true });
    press(/^Parallel:/);
    await settle();
    expect(sent(fake)).toEqual([
      [{ type: "add_constraint", constraint: { id: "#1", rule: { type: "parallel", a: id(104), b: id(106) } } }],
    ]);
  });

  it("T-SKETCHUI-01 adds a dimension typed in inches and stores millimetres", async () => {
    const { fake, canvas } = await open();
    await clickAt(canvas, 80, 25);
    press("Dimension");
    const field = screen.getByRole<HTMLInputElement>("textbox", { name: "Length" });
    expect(field.value).toBe("50");
    fireEvent.change(field, { target: { value: "1 1/2 in" } });
    fireEvent.submit(field);
    await settle();
    const rule = { type: "distance", a: id(101), b: id(102), value: 38.1 };
    expect(sent(fake)).toEqual([[{ type: "add_constraint", constraint: { id: "#1", rule } }]]);
    expect(screen.queryByRole("textbox", { name: "Length" })).toBeNull();
  });

  it("T-SKETCHUI-01 keeps the field of a dimension in view when its number would stand outside", async () => {
    const { canvas } = await open();
    await clickAt(canvas, 80, 25);
    press("Dimension");
    const { left, top } = screen.getByRole("textbox", { name: "Length" }).closest("form")!.style;
    expect(parseFloat(left)).toBeLessThan(camera.width - 100);
    expect(parseFloat(top)).toBeLessThan(camera.height);
  });

  it("T-SKETCHUI-01 takes a click for a dimension on its number, not on the lines at the points it measures", async () => {
    await open();
    const dimension = screen.getByRole("button", { name: "Distance 80" });
    const takesClicks = (part: Element) => part.closest('[pointer-events="none"]') === null;
    expect(takesClicks(dimension.querySelector("text")!)).toBe(true);
    expect([...dimension.querySelectorAll("line")].map(takesClicks)).toEqual([false, false, false]);
  });

  it("T-SKETCHUI-01 changes a dimension in place and keeps a refused number open", async () => {
    const { fake } = await open();
    fireEvent.doubleClick(screen.getByRole("button", { name: "Distance 80" }));
    const field = screen.getByRole("textbox", { name: "Length" });
    fireEvent.change(field, { target: { value: "0" } });
    fake.refuse("change_apply", {
      code: "INVALID_ARGS",
      message: "invalid value for edits[0].value: must be greater than 0",
      details: { field: "edits[0].value" },
    });
    fireEvent.submit(field);
    await settle();
    expect(within(field.closest("form")!).getByRole("alert").textContent).toBe("Must be greater than 0.");
    fake.off("change_apply");
    fireEvent.change(field, { target: { value: "95" } });
    fireEvent.submit(field);
    await settle();
    expect(sent(fake).at(-1)).toEqual([{ type: "set_constraint_value", constraint: id(115), value: 95 }]);
    expect(screen.getByRole("button", { name: "Distance 95" })).toBeDefined();
  });

  it("T-SKETCHUI-01 measures along one axis of the sketch when that is chosen", async () => {
    const { fake, canvas } = await open();
    await clickAt(canvas, 80, 50);
    await clickAt(canvas, 0, 0, { ctrlKey: true });
    press("Dimension");
    const field = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Length" });
    expect(field().value).toBe("94.34");
    fill("Measured", "Vertical");
    expect(field().value).toBe("50");
    fireEvent.change(field(), { target: { value: "55" } });
    fireEvent.submit(field());
    await settle();
    const rule = { type: "vertical_distance", a: id(100), b: id(102), value: 55 };
    expect(sent(fake)).toEqual([[{ type: "add_constraint", constraint: { id: "#1", rule } }]]);
  });

  it("T-SKETCHUI-01 keeps a number that was typed before the direction was chosen", async () => {
    const { canvas } = await open();
    await clickAt(canvas, 80, 25);
    press("Dimension");
    fill("Length", "1 1/2 in");
    fill("Measured", "Vertical");
    expect(screen.getByRole<HTMLInputElement>("textbox", { name: "Length" }).value).toBe("1 1/2 in");
  });

  it("T-SKETCHUI-01 leaves out an axis along which the points do not differ", async () => {
    const { canvas } = await open();
    await clickAt(canvas, 80, 25);
    press("Dimension");
    const choices = [...screen.getByLabelText<HTMLSelectElement>("Measured").options].map(({ text }) => text);
    expect(choices).toEqual(["Aligned", "Vertical"]);
  });

  it("T-SKETCHUI-01 leaves the next number open when the answer to the last one comes late", async () => {
    const { fake, canvas } = await open();
    const answerNext = holdBackChanges(fake);
    fireEvent.doubleClick(screen.getByRole("button", { name: "Distance 80" }));
    const field = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Length" });
    fireEvent.change(field(), { target: { value: "95" } });
    fireEvent.submit(field());
    await clickAt(canvas, 80, 25);
    press("Dimension");
    await answerNext();
    expect(fake.applied).toHaveLength(1);
    expect(field().value).toBe("50");
  });
});

describe("T-SKETCHUI-01 deleting", () => {
  const removed = (...numbers: number[]) => numbers.map((number) => ({ type: "remove_entity", entity: id(number) }));
  const pressDelete = () => fireEvent.keyDown(window, { key: "Delete" });

  it("T-SKETCHUI-01 takes along what needs a deleted point and the points nothing uses any more", async () => {
    const { fake, canvas } = await open();
    await clickAt(canvas, 80, 50);
    await clickAt(canvas, 80, 25, { ctrlKey: true });
    await clickAt(canvas, 0, 25, { ctrlKey: true });
    pressDelete();
    await settle();
    expect(sent(fake)).toEqual([removed(105, 106, 107, 102, 103)]);
  });

  it("T-SKETCHUI-01 keeps the points that other lines share, and points that were drawn as such", async () => {
    const { fake, canvas } = await open((project) => {
      const kind = project.parts[0]?.features[0]?.kind;
      if (kind?.type === "sketch") {
        kind.sketch.entities.push({ id: id(150), construction: false, geometry: { type: "point", at: [40, 20] } });
      }
    });
    await clickAt(canvas, 30, 0);
    pressDelete();
    await settle();
    expect(sent(fake)).toEqual([removed(104)]);
  });

  it("T-SKETCHUI-01 sends a deletion once, however long the key is held", async () => {
    const { fake, canvas } = await open();
    const answerNext = holdBackChanges(fake);
    await clickAt(canvas, 30, 0);
    pressDelete();
    pressDelete();
    await answerNext();
    expect(fake.applied).toHaveLength(1);
    expect(editor.get().selected).toEqual([]);
  });
});

describe("T-SKETCHUI-01 leaving a sketch", () => {
  const drawPoint = async (canvas: HTMLElement) => {
    press("Point");
    await clickAt(canvas, 10, 10);
  };
  const taskType = () => workspace.get().task.type;

  it("T-SKETCHUI-01 waits until the last change is accepted", async () => {
    const { fake, canvas } = await open(emptied);
    const answerNext = holdBackChanges(fake);
    await drawPoint(canvas);
    await submit("Finish sketch");
    expect(taskType()).toBe("sketch");
    await answerNext();
    expect(taskType()).toBe("none");
  });

  it("T-SKETCHUI-01 stays when the last change is refused, and goes when asked again", async () => {
    const { fake, canvas } = await open(emptied);
    const answerNext = holdBack(fake, "change_apply", () => {
      throw { code: "BUILD_FAILED", message: "the point cannot be added", details: null };
    });
    await drawPoint(canvas);
    await submit("Finish sketch");
    await answerNext();
    expect(taskType()).toBe("sketch");
    expect(screen.getByRole("alert").textContent).toContain("The point cannot be added.");
    await submit("Finish sketch");
    expect(taskType()).toBe("none");
  });

  it("T-SKETCHUI-01 does not blame the next sketch for a late refusal", async () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    const { fake, view, canvas } = await open(emptied);
    const answerNext = holdBack(fake, "change_apply", () => {
      throw { code: "BUILD_FAILED", message: "the point cannot be added", details: null };
    });
    await drawPoint(canvas);
    view.unmount();
    startTask({ type: "sketch", feature: IDS.holeSketch });
    await answerNext();
    expect(editor.get().failure).toBeNull();
  });

  it("T-SKETCHUI-01 closes the form for another plane on Escape and stays in the sketch", async () => {
    await open();
    press("Change plane");
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect(screen.queryByRole("button", { name: "Move sketch" })).toBeNull();
    expect(taskType()).toBe("sketch");
  });

  it("T-SKETCHUI-01 moves to a face that is picked through the open sketch", async () => {
    const { fake } = await open();
    press("Change plane");
    fill("Plane", "Flat face");
    const face = await pick(IDS.bracket, "face", 1);
    await submit("Move sketch");
    expect(sent(fake)).toEqual([[{ type: "set_plane", plane: { type: "face", face, offset: 0 } }]]);
    expect(screen.queryByRole("button", { name: "Move sketch" })).toBeNull();
  });
});

describe("T-PANEL-64 another plane for a sketch", () => {
  it("T-PANEL-64 only turns it around lines of earlier sketches", async () => {
    const { fake } = await open(undefined, IDS.holeSketch);
    press("Change plane");
    fill("Plane", "At an angle");
    const axes = [...screen.getByLabelText<HTMLSelectElement>("Around").options].map(({ text }) => text);
    expect(axes).toEqual([
      "X axis",
      "Y axis",
      "Z axis",
      "An edge",
      ...[1, 2, 3, 4].map((line) => `Sketch 1: line ${line}, ${line % 2 ? 80 : 50}\u00a0mm`),
    ]);
    fill("Around", "Y axis");
    fill("Offset", "0");
    await submit("Move sketch");
    const plane = { type: "turned", from: { type: "xy" }, around: { type: "y" }, angle: 45, offset: 0 };
    expect(fake.applied.at(-1)?.commands).toMatchObject([{ sketch: IDS.holeSketch, edits: [{ type: "set_plane", plane }] }]);
  });

  it("T-PANEL-64 says once why it is refused, beside the field", async () => {
    const { fake } = await open();
    press("Change plane");
    fill("Offset", "20000");
    const message = "invalid value for edits[0].plane.offset: must be nearer";
    fake.refuse("change_apply", { code: "INVALID_ARGS", message, details: { field: "edits[0].plane.offset" } });
    await submit("Move sketch");
    expect(screen.getAllByRole("alert").map(({ textContent }) => textContent)).toEqual(["Must be nearer."]);
    expect(screen.getByRole("alert").closest(".ui-field")?.firstElementChild?.textContent).toBe("Offset");
    press("Cancel");
    expect(screen.getByRole("alert").textContent).toBe("Must be nearer.");
  });
});

describe("T-SKETCHUI-03 contradictions", () => {
  it("T-SKETCHUI-03 refuses a contradicting constraint and points at the ones in its way", async () => {
    const { fake, view, canvas } = await open();
    const before = structuredClone(fake.project);
    fake.on("change_apply", ({ commands }) => {
      const [added] = editsOf((commands as Command[])[0]);
      const own = added?.type === "add_constraint" ? added.constraint.id : "";
      const details = { constraints: [id(111), own], feature: IDS.outline };
      throw { code: "SKETCH_CONFLICT", message: "These constraints contradict each other.", details };
    });
    await clickAt(canvas, 30, 0);
    press(/^Vertical:/);
    await settle();
    expect(screen.getByRole("alert").textContent).toContain("These constraints contradict each other.");
    expect(screen.getAllByRole("listitem").filter((item) => within(item).queryByText("Conflict"))).toHaveLength(1);
    expect(screen.getAllByRole("listitem")[1]?.textContent).toBe("HorizontalConflict");
    expect(view.container.querySelector(`path[data-entity="${id(104)}"]`)?.classList).toContain("sk-conflict");
    expect(view.container.querySelector(`path[data-entity="${id(105)}"]`)?.classList).not.toContain("sk-conflict");
    expect(view.container.querySelector(`[data-constraint="${id(111)}"]`)?.classList).toContain("sk-conflict");
    expect(fake.project).toEqual(before);

    fake.off("change_apply");
    press("Delete Distance");
    await settle();
    expect(screen.queryByText("Conflict")).toBeNull();
  });
});

describe("T-PANEL-23 the list of constraints", () => {
  it("T-PANEL-23 loses one at a double click, although the next one has moved up by then", async () => {
    const { fake } = await open();
    const list = within(screen.getByRole("region", { name: "Constraints (6)" }));
    await doubleClick(() => list.getAllByRole("button", { name: /^Delete / })[0]);
    expect(sent(fake)).toEqual([[{ type: "remove_constraint", constraint: id(110) }]]);
  });
});

describe("a sketch that could not be built", () => {
  const failed = (code: "REF_LOST" | "SKETCH_CONFLICT", message: string): FeatureStatus => ({ type: "failed", code, message });

  it.each([
    [failed("REF_LOST", "the face is gone"), "The face is gone.", "Choose another plane"],
    [failed("SKETCH_CONFLICT", "two constraints contradict"), "Two constraints contradict.", "once this is repaired"],
    [{ type: "skipped", blocked_by: id(1) } satisfies FeatureStatus, "An earlier step", "once this is repaired"],
  ])("says why it cannot be drawn on: %j", async (status, reason, advice) => {
    const fake = await openSample();
    fake.statuses.set(target.feature, status);
    fake.change("agent", [{ type: "rename_project", name: "New" }]);
    await settle();
    render(<SketchPanel target={target} plane={undefined} />);
    expect(screen.getByRole("alert").textContent).toContain(reason);
    expect(screen.getByText(advice, { exact: false })).toBeDefined();
    expect(screen.queryByText("Fully constrained", { exact: false })).toBeNull();
  });

  it("T-PANEL-66 says that it is switched off, which is no failure", async () => {
    await openSample(({ parts: [bracket] }) => (bracket!.features[0]!.off = true));
    render(<SketchPanel target={target} plane={undefined} />);
    expect(screen.getByText("This sketch, or a step that it needs, is switched off.")).toBeDefined();
    expect(screen.getByText("The sketch can be drawn on again once the step is switched on.")).toBeDefined();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("marks the lost face where another plane is chosen", async () => {
    const fake = await openSample((project) => {
      const kind = project.parts[0]?.features.find((step) => step.id === IDS.holeSketch)?.kind;
      if (kind?.type !== "sketch") return;
      kind.sketch.plane = { type: "face", face: { kind: "face", name: `${IDS.plate}/gone`, neighbors: [] } };
    });
    fake.statuses.set(IDS.holeSketch, failed("REF_LOST", "the face is gone"));
    await fake.emit({ type: "saved", revision: fake.revision });
    await act(() => loadTopology({ part: IDS.bracket }));
    render(<SketchPanel target={{ part: IDS.bracket, feature: IDS.holeSketch }} plane={undefined} />);
    press("Change plane");
    expect(screen.getByText("Face of Plate, no longer there")).toBeDefined();
  });
});
