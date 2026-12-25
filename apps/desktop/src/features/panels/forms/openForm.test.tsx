import { act, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { fill, holdBackChanges, submit, tick } from "../../../../test/support/form";
import { settle } from "../../../../test/support/open";
import { chosen, edge, edit, input, open, optionsOf, plate, POST, start } from "../../../../test/support/partForm";
import { id, IDS, rectangle } from "../../../dev/sample";
import type { Feature, FeatureKind, FeatureStatus, PlaneRef, ShapeRef } from "../../../shared/contract";
import { selection } from "../../../shared/state/selection";
import { loadTopology, topology } from "../../../shared/state/topology";
import { workspace } from "../../../shared/state/workspace";

describe("T-PANEL-02 what an open form takes from the model", () => {
  describe("T-PANEL-02 with a body that a later step uses up", () => {
    const tools = [{ feature: POST, index: 0 }];
    const cut: Feature = { id: id(17), name: "Cut", kind: { type: "boolean", target: plate, tools, operation: "cut" } };
    const openCut = async () => {
      const fake = await open("millimeters", cut);
      fake.solve = (_, state) => {
        state.bodies = state.bodies.filter(({ feature }) => feature !== POST);
      };
      await fake.emit({ type: "saved", revision: fake.revision });
      await settle();
      return fake;
    };

    it("T-PANEL-02 still offers it to that step, also after it was unticked", async () => {
      const fake = await openCut();
      edit(cut.id);
      tick("Post");
      expect(input("Post").checked).toBe(false);
      tick("Post");
      await submit("Apply");
      expect(fake.applied[0]?.commands).toEqual([{ type: "edit_feature", part: IDS.bracket, feature: cut.id, kind: cut.kind }]);
    });

    it("T-PANEL-02 offers it to a step before that one, but not to one after it", async () => {
      await openCut();
      start("extrude");
      fill("Result", "Cut from a body");
      expect(optionsOf("Body")).toEqual(["The latest body", "Plate"]);
      fill("Insert", "After Post");
      expect(optionsOf("Body")).toEqual(["The latest body", "Plate", "Post"]);
    });
  });

  it("T-PANEL-02 changes only what the user entered and shows what others changed meanwhile", async () => {
    const fake = await open();
    const kind = structuredClone(fake.project.parts[0]!.features[1]!.kind) as Extract<FeatureKind, { type: "extrude" }>;
    edit(IDS.plate);
    fill("Direction", "Both sides");
    act(() => {
      const thicker = { type: "edit_feature", part: IDS.bracket, feature: IDS.plate, kind: { ...kind, distance: 20 } } as const;
      fake.change("agent", [thicker]);
    });
    await settle();
    expect(input("Distance").value).toBe("20");
    await submit("Apply");
    expect(fake.applied[0]?.commands).toEqual([
      { type: "edit_feature", part: IDS.bracket, feature: IDS.plate, kind: { ...kind, distance: 20, direction: "symmetric" } },
    ]);
  });

  it("T-PANEL-02 leaves the next form and the selection alone when a step is accepted late", async () => {
    const fake = await open();
    const answerNext = holdBackChanges(fake);
    start("extrude");
    await submit("Add");
    start("hole");
    await answerNext();
    expect(fake.revision).toBe(2);
    expect(workspace.get().task).toEqual({ type: "add_feature", kind: "hole" });
    expect(selection.get().feature).toBeNull();
  });

  it("T-PANEL-02 names the lines of a sketch by the length they have, not the one they were drawn with", async () => {
    const fake = await open();
    fake.solve = (_, state) => {
      const points = state.sketch_points[IDS.outline];
      if (points) points[id(102)] = [80, 60];
    };
    await fake.emit({ type: "saved", revision: fake.revision });
    await settle();
    start("linear_pattern");
    expect(optionsOf("Along")).toContain("Sketch 1: line 2, 60\u00a0mm");
  });

  describe("T-PANEL-02 the first axis of a revolve", () => {
    const sketchOn = (number: number, plane: PlaneRef): Feature => ({
      id: id(number),
      name: `On ${plane.type}`,
      kind: { type: "sketch", sketch: { plane, entities: rectangle(400, 10, 10), constraints: [] } },
    });

    it.each<[PlaneRef, string]>([
      [{ type: "xy", offset: 0 }, "Y axis"],
      [{ type: "xz", offset: 0 }, "Z axis"],
      [{ type: "yz", offset: 0 }, "Z axis"],
      // No model axis lies in this plane, so the user has to choose a line or an edge.
      [{ type: "xy", offset: 5 }, "An edge"],
    ])("T-PANEL-02 lies in the plane of the sketch: %j", async (plane, axis) => {
      await open("millimeters", sketchOn(17, plane));
      start("revolve");
      expect(chosen("Axis")).toBe(axis);
    });

    it("T-PANEL-02 follows the chosen sketch until the user chooses an axis", async () => {
      await open("millimeters", sketchOn(17, { type: "xz", offset: 0 }));
      start("revolve");
      fill("Sketch", "Sketch 1");
      expect(chosen("Axis")).toBe("Y axis");
      fill("Axis", "X axis");
      fill("Sketch", "On xz");
      expect(chosen("Axis")).toBe("X axis");
    });
  });

  describe("T-PANEL-02 a step that lost a face or an edge", () => {
    const LOST: FeatureStatus = { type: "failed", code: "REF_LOST", message: "the referenced edge no longer exists" };
    const face = (name: string): ShapeRef => ({ kind: "face", name: `${IDS.plate}/${name}`, neighbors: [] });
    // The plate has a face of this name, but no edge.
    const fillet: FeatureKind = { type: "fillet", edges: [edge("bottom/0"), edge("top")], radius: 1 };

    const editStep = async (kind: FeatureKind, status: FeatureStatus) => {
      const step: Feature = { id: id(17), name: "Under test", kind };
      const fake = await open("millimeters", step);
      fake.statuses.set(step.id, status);
      await fake.emit({ type: "saved", revision: fake.revision });
      await act(() => loadTopology({ part: IDS.bracket }));
      edit(step.id);
    };
    const chosenShapes = () => screen.getAllByRole("listitem").map(({ textContent }) => textContent);

    it.each<[string, FeatureKind, string[]]>([
      ["the edges of a fillet", fillet, ["Edge of Plate", "Edge of Plate, no longer there"]],
      [
        "the openings of a shell",
        { type: "shell", openings: [face("gone"), face("top")], thickness: 2 },
        ["Face of Plate, no longer there", "Face of Plate"],
      ],
      [
        "the axis of a pattern",
        { type: "circular_pattern", source: IDS.hole, axis: { type: "edge", edge: edge("gone") }, angle: 360, count: 4 },
        ["Edge of Plate, no longer there"],
      ],
      [
        "the plane of a mirror",
        { type: "mirror", source: IDS.hole, plane: { type: "face", face: face("gone") } },
        ["Face of Plate, no longer there"],
      ],
    ])("T-PANEL-02 marks what is lost in %s", async (_, kind, shapes) => {
      await editStep(kind, LOST);
      expect(chosenShapes()).toEqual(shapes);
    });

    it.each<[string, FeatureStatus]>([
      ["works, because it uses up its own edges", { type: "ok", under_constrained: [] }],
      ["failed for another reason", { type: "failed", code: "BUILD_FAILED", message: "the radius is too large" }],
    ])("T-PANEL-02 marks nothing in a step that %s", async (_, status) => {
      await editStep(fillet, status);
      expect(chosenShapes()).toEqual(["Edge of Plate", "Edge of Plate"]);
    });

    it("T-PANEL-02 marks nothing while the model is being read again", async () => {
      await editStep(fillet, LOST);
      act(() => topology.set({ known: {} }));
      expect(chosenShapes()).toEqual(["Edge of Plate", "Edge of Plate"]);
    });
  });
});
