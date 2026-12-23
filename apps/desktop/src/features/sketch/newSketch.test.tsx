import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { fill, holdBackChanges, pick, press, submit } from "../../../test/support/form";
import { readable } from "../../../test/support/ids";
import { openSample } from "../../../test/support/open";
import { IDS } from "../../dev/sample";
import type { PlaneRef } from "../../shared/contract";
import { selection } from "../../shared/state/selection";
import { startTask, workspace } from "../../shared/state/workspace";
import { NewSketchPanel } from "./NewSketchPanel";

const show = () => render(<NewSketchPanel part={IDS.bracket} />);
const start = () => screen.getByRole<HTMLButtonElement>("button", { name: "Start sketch" });

const added = (plane: PlaneRef) => [
  {
    type: "add_feature",
    part: IDS.bracket,
    feature: { id: "#1", name: "", kind: { type: "sketch", sketch: { plane, entities: [], constraints: [] } } },
    after: null,
  },
];

describe("T-PANEL-02 a new sketch", () => {
  it.each<[string, string, PlaneRef]>([
    ["Top (XY)", "0", { type: "xy", offset: 0 }],
    ["Front (XZ)", "1/2 in", { type: "xz", offset: 12.7 }],
    ["Right (YZ)", "-4", { type: "yz", offset: -4 }],
  ])("T-PANEL-02 starts on the %s plane at %s and opens for drawing", async (name, offset, plane) => {
    const fake = await openSample();
    show();
    fill("Plane", name);
    fill("Offset", offset);
    await submit("Start sketch");
    expect(readable(fake.applied.map(({ commands }) => commands))).toEqual([added(plane)]);
    const command = fake.applied[0]?.commands[0];
    expect(workspace.get().task).toEqual({ type: "sketch", feature: command?.type === "add_feature" && command.feature.id });
  });

  it("T-PANEL-02 starts on the flat face that was picked before", async () => {
    const fake = await openSample();
    const face = await pick(IDS.bracket, "face", 1);
    show();
    await submit("Start sketch");
    expect(readable(fake.applied.map(({ commands }) => commands))).toEqual([added({ type: "face", face })]);
  });

  it("T-PANEL-02 no longer marks the picked face once the sketch is open", async () => {
    const fake = await openSample();
    await pick(IDS.bracket, "face", 1);
    show();
    await submit("Start sketch");
    const command = fake.applied[0]?.commands[0];
    expect(selection.get().shapes).toEqual([]);
    expect(selection.get().feature).toBe(command?.type === "add_feature" && command.feature.id);
  });

  it("T-PANEL-02 waits for a flat face when a round one was picked", async () => {
    await openSample();
    show();
    fill("Plane", "Flat face");
    expect(start().disabled).toBe(true);
    await pick(IDS.bracket, "face", 6);
    expect(screen.getByRole("alert").textContent).toBe("Pick a flat face.");
    expect(start().disabled).toBe(true);
    await pick(IDS.bracket, "face", 1);
    expect(start().disabled).toBe(false);
  });

  it("T-PANEL-02 does not start at an offset that is no length", async () => {
    await openSample();
    show();
    fill("Offset", "ten");
    expect(start().disabled).toBe(true);
  });

  it("T-PANEL-02 stays where it is and says why when the sketch is refused", async () => {
    const fake = await openSample();
    startTask({ type: "new_sketch" });
    show();
    fake.refuse("change_apply", { code: "BUILD_FAILED", message: "the face no longer exists" });
    await submit("Start sketch");
    expect(screen.getByRole("alert").textContent).toBe("The face no longer exists.");
    expect(workspace.get().task).toEqual({ type: "new_sketch" });
  });

  it("T-PANEL-02 does not open a sketch that the user has turned away from meanwhile", async () => {
    const fake = await openSample();
    startTask({ type: "new_sketch" });
    show();
    const answerNext = holdBackChanges(fake);
    await submit("Start sketch");
    press("Cancel");
    await answerNext();
    expect(fake.revision).toBe(2);
    expect(workspace.get().task).toEqual({ type: "none" });
  });
});
