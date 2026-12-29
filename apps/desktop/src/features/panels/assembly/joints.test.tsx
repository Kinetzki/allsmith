import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { ASSEMBLY, BRACKET, joint, open, PIN, shape } from "../../../../test/support/assembly";
import { doubleClick, fill, pick, press, submit, tick } from "../../../../test/support/form";
import { readable } from "../../../../test/support/ids";
import { settle } from "../../../../test/support/open";
import { id, IDS } from "../../../dev/sample";
import { completeUpdate } from "../../../dev/snapshotUpdate";
import { workspace } from "../../../shared/state/workspace";

describe("T-PANEL-04 joints", () => {
  it("T-PANEL-04 joins two picked faces", async () => {
    const fake = await open();
    press("Joint");
    await pick(IDS.bracket, "face", 1, BRACKET);
    await pick(IDS.pin, "face", 0, PIN);
    fill("Motion", "Cylindrical (turns and moves)");
    fill("Angle", "45");
    fill("Distance", "2.5");
    tick("Faces look at each other");
    await submit("Add");
    expect(readable(fake.applied)).toEqual([
      {
        label: null,
        commands: [
          {
            type: "add_joint",
            assembly: ASSEMBLY,
            joint: {
              id: "#1",
              name: "",
              parent: { instance: BRACKET, at: shape("face", `${IDS.plate}/top`) },
              child: { instance: PIN, at: shape("face", `${IDS.pinBody}/bottom`) },
              flip: false,
              motion: { type: "cylindrical", angle: 45, distance: 2.5 },
            },
          },
        ],
      },
    ]);
  });

  it.each([
    ["Rigid", [], { type: "rigid" }],
    ["Revolute (turns)", [["Angle", "-90"]], { type: "revolute", angle: -90 }],
    ["Slider (moves)", [["Distance", "1/2 in"]], { type: "slider", distance: 12.7 }],
    ["Planar (moves on a plane)", [["X", "3"], ["Y", "-4"], ["Angle", "10"]], { type: "planar", x: 3, y: -4, angle: 10 }],
  ] as const)("T-PANEL-04 sends the values of a %s joint between two origins", async (label, entries, motion) => {
    const fake = await open();
    press("Add joint");
    fill("Fixed side", "Origin of Bracket plate 1");
    fill("Moving side", "Origin of Pin block 1");
    fill("Motion", label);
    for (const [field, value] of entries) fill(field, value);
    await submit("Add");
    expect(fake.applied[0]?.commands[0]).toMatchObject({
      joint: {
        parent: { instance: BRACKET, at: { type: "origin" } },
        child: { instance: PIN, at: { type: "origin" } },
        motion,
      },
    });
  });

  it("T-PANEL-04 sends nothing for a joint without a side, or of a part with itself", async () => {
    const fake = await open();
    press("Add joint");
    fill("Fixed side", "Origin of Pin block 1");
    await submit("Add");
    expect(screen.getByRole("alert").textContent).toBe("Pick a face or edge, or an origin.");
    await pick(IDS.pin, "face", 1, PIN);
    await submit("Add");
    expect(screen.getByRole("alert").textContent).toBe("Pick a different part than the fixed side.");
    expect(fake.applied).toEqual([]);
  });

  it("T-PANEL-04 changes a joint and shows why one is broken", async () => {
    const fake = await open((project) => project.assemblies[0]?.joints.push(joint));
    press("Hinge");
    fill("Angle", "75");
    await submit("Apply");
    expect(fake.applied.at(-1)?.commands).toEqual([
      { type: "edit_joint", assembly: ASSEMBLY, joint: { ...joint, motion: { type: "revolute", angle: 75 } } },
    ]);
    const snapshot = fake.snapshot();
    snapshot.assemblies[ASSEMBLY]!.broken_joints[IDS.joint] = "The face it used is gone.";
    fake.on("query_snapshot", () => completeUpdate(snapshot));
    await fake.emit({ type: "saved", revision: fake.revision });
    await settle();
    const item = screen.getByRole("button", { name: "Hinge" }).closest("li")!;
    expect(item.className).toContain("pn-failed");
    expect(item.textContent).toContain("The face it used is gone.");
  });

  it("T-PANEL-04 shows a refused loop in the form", async () => {
    const fake = await open((project) => project.assemblies[0]?.joints.push(joint));
    press("Add joint");
    fill("Fixed side", "Origin of Pin block 1");
    fill("Moving side", "Origin of Bracket plate 1");
    fake.refuse("change_apply", { code: "JOINT_CYCLE", message: "the joints form a loop" });
    await submit("Add");
    expect(screen.getByRole("alert").textContent).toBe("The joints form a loop.");
    expect(workspace.get().task).toEqual({ type: "add_joint" });
  });

  it("T-PANEL-04 changes only what was entered and shows what others changed meanwhile", async () => {
    const fake = await open((project) => project.assemblies[0]?.joints.push(joint));
    press("Hinge");
    fill("Angle", "75");
    act(() => void fake.change("agent", [{ type: "edit_joint", assembly: ASSEMBLY, joint: { ...joint, flip: false } }]));
    await settle();
    expect(screen.getByLabelText<HTMLInputElement>("Faces look at each other").checked).toBe(false);
    await submit("Apply");
    expect(fake.applied[0]?.commands).toEqual([
      { type: "edit_joint", assembly: ASSEMBLY, joint: { ...joint, flip: false, motion: { type: "revolute", angle: 75 } } },
    ]);
  });

  it("T-PANEL-04 renames a joint and leaves the rest of it as it is", async () => {
    const fake = await open((project) => project.assemblies[0]?.joints.push(joint));
    press("Rename Hinge");
    const field = screen.getByRole("textbox", { name: "New name for Hinge" });
    fireEvent.change(field, { target: { value: "Door" } });
    fireEvent.keyDown(field, { key: "Enter" });
    await settle();
    expect(fake.applied[0]?.commands).toEqual([{ type: "edit_joint", assembly: ASSEMBLY, joint: { ...joint, name: "Door" } }]);
    expect(screen.getByRole("button", { name: "Door" })).toBeDefined();
  });

  it("T-PANEL-23 deletes one joint at a double click, although the next one has moved up by then", async () => {
    const fake = await open((project) => project.assemblies[0]?.joints.push(joint, { ...joint, id: id(950), name: "Slide" }));
    await doubleClick(() => screen.getAllByRole("button", { name: /^Delete (Hinge|Slide)$/ })[0]);
    expect(fake.applied.map(({ commands }) => commands)).toEqual([
      [{ type: "delete_joint", assembly: ASSEMBLY, joint: IDS.joint }],
    ]);
  });

  const pickedSides = () => screen.queryAllByRole("button", { name: "Remove" }).length;

  it("T-PANEL-04 takes a face that was selected before for one side only", async () => {
    const fake = await open();
    await pick(IDS.bracket, "face", 1, BRACKET);
    press("Joint");
    expect(pickedSides()).toBe(1);
    await pick(IDS.bracket, "face", 0, BRACKET);
    expect(pickedSides()).toBe(1);
    expect(screen.getByRole("alert").textContent).toBe("Pick a different part than the fixed side.");
    await pick(IDS.pin, "face", 0, PIN);
    await submit("Add");
    expect(fake.applied[0]?.commands[0]).toMatchObject({
      joint: {
        parent: { instance: BRACKET, at: shape("face", `${IDS.plate}/top`) },
        child: { instance: PIN, at: shape("face", `${IDS.pinBody}/bottom`) },
      },
    });
  });

  it("T-PANEL-04 leaves a side empty that was emptied, and waits for the next pick", async () => {
    await open();
    await pick(IDS.bracket, "face", 1, BRACKET);
    press("Joint");
    press("Remove");
    expect(pickedSides()).toBe(0);
    expect(screen.getByRole("button", { name: "Pick the fixed side" })).toBeDefined();
  });

  it("T-PANEL-04 says why a part cannot be joined to itself by its origin", async () => {
    const fake = await open();
    press("Add joint");
    fill("Fixed side", "Origin of Pin block 1");
    fill("Moving side", "Origin of Pin block 1");
    await submit("Add");
    expect(screen.getByRole("alert").textContent).toBe("Pick a different part than the fixed side.");
    expect(fake.applied).toEqual([]);
  });
});
