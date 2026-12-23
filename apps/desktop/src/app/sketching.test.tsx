import { act, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { startWithView } from "../../test/support/app";
import { pick, press, submit } from "../../test/support/form";
import { settle } from "../../test/support/open";
import { IDS } from "../dev/sample";
import type { Command } from "../shared/contract";
import { workspace } from "../shared/state/workspace";

const drawPoint = (sketch: string): Command => ({
  type: "edit_sketch",
  part: IDS.bracket,
  sketch,
  edits: [{ type: "add_entity", entity: { id: IDS.joint, construction: false, geometry: { type: "point", at: [5, 5] } } }],
});

describe("a sketch on a face", () => {
  it("T-SKETCHUI-01 turns the view to the face once and then leaves it alone while drawing", async () => {
    const { fake, renderer } = await startWithView();
    await pick(IDS.bracket, "face", 1);
    press("Sketch");
    await submit("Start sketch");
    await settle();
    const { task } = workspace.get();
    if (task.type !== "sketch") throw new Error(`The task is ${task.type}.`);
    const canvas = screen.getByRole("group", { name: /^Sketch / });
    expect(renderer.count("lookAtPlane")).toBe(1);
    const moves = renderer.count("fit");
    expect(renderer.last("setHighlight")).toEqual([undefined, []]);

    act(() => fake.change("user", [drawPoint(task.feature)]));
    await settle();
    await settle();
    expect(renderer.count("lookAtPlane")).toBe(1);
    expect(renderer.count("fit")).toBe(moves);
    expect(renderer.count("zoom")).toBe(0);
    expect(screen.getByRole("group", { name: /^Sketch / })).toBe(canvas);
  });

  it("T-SKETCHUI-01 is not drawn any more once its face is gone", async () => {
    const { fake } = await startWithView();
    await pick(IDS.bracket, "face", 1);
    press("Sketch");
    await submit("Start sketch");
    await settle();
    expect(screen.getByRole("group", { name: /^Sketch / })).toBeDefined();
    act(() => fake.change("user", [{ type: "delete_feature", part: IDS.bracket, feature: IDS.plate }]));
    await settle();
    await settle();
    expect(workspace.get().task.type).toBe("sketch");
    expect(screen.queryByRole("group", { name: /^Sketch / })).toBeNull();
  });
});
