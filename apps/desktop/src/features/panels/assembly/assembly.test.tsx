import { act, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { ASSEMBLY, BRACKET, joint, open, PIN } from "../../../../test/support/assembly";
import { doubleClick, fill, holdBackChanges, press, submit } from "../../../../test/support/form";
import { readable } from "../../../../test/support/ids";
import { settle } from "../../../../test/support/open";
import { IDS } from "../../../dev/sample";
import { completeUpdate } from "../../../dev/snapshotUpdate";
import { startTask, workspace } from "../../../shared/state/workspace";
import { type Quaternion, toQuaternion, toTurns, type Turns } from "./rotation";

describe("T-PANEL-04 parts", () => {
  it("T-PANEL-23 are deleted one at a time, also by a double click", async () => {
    const fake = await open();
    const parts = within(screen.getByRole("list", { name: "Parts and boards in this assembly" }));
    await doubleClick(() => parts.getAllByRole("button", { name: /^Delete / })[0]);
    expect(fake.applied.map(({ commands }) => commands)).toEqual([
      [{ type: "delete_instance", assembly: ASSEMBLY, instance: BRACKET }],
    ]);
  });

  it("T-PANEL-04 moves only the axes that were entered and shows where others put the part", async () => {
    const fake = await open();
    act(() => startTask({ type: "place_instance", instance: PIN }));
    fill("Position X", "10");
    const rotation: Quaternion = [0, 0, 0, 1];
    const moved = { type: "place_instance", assembly: ASSEMBLY, instance: PIN, grounded: true } as const;
    act(() => void fake.change("agent", [{ ...moved, placement: { translation: [33, 40, 12], rotation } }]));
    await settle();
    expect(screen.getByLabelText<HTMLInputElement>("Position Y").value).toBe("40");
    await submit("Apply");
    expect(fake.applied[0]?.commands).toEqual([{ ...moved, placement: { translation: [10, 40, 12], rotation } }]);
  });

  it.each<[string, () => unknown, string]>([
    [
      "a joint",
      () => {
        press("Add joint");
        fill("Fixed side", "Origin of Bracket plate 1");
        fill("Moving side", "Origin of Pin block 1");
      },
      "Add",
    ],
    ["an inserted part", () => act(() => startTask({ type: "insert_part" })), "Insert"],
    ["a placement", () => act(() => startTask({ type: "place_instance", instance: PIN })), "Apply"],
  ])("T-PANEL-04 leaves the next task alone when %s is accepted late", async (_, enter, button) => {
    const fake = await open();
    const answerNext = holdBackChanges(fake);
    enter();
    await submit(button);
    press("Materials");
    await answerNext();
    expect(fake.revision).toBe(2);
    expect(workspace.get().task).toEqual({ type: "bill_of_materials" });
  });

  it.each<[string, { grounded: string[]; isBroken?: boolean }, string[]]>([
    ["the part beside a fixed one", { grounded: [BRACKET] }, [PIN]],
    ["the part beside a fixed one, whichever side it is on", { grounded: [PIN] }, [BRACKET]],
    ["the moving part when nothing is fixed", { grounded: [] }, [PIN]],
    ["no part when both are fixed", { grounded: [BRACKET, PIN] }, []],
    ["no part while the joint is broken", { grounded: [BRACKET], isBroken: true }, []],
  ])("T-PANEL-04 says of %s that a joint positions it", async (_, { grounded, isBroken }, positioned) => {
    const fake = await open((project) => {
      const [assembly] = project.assemblies;
      assembly?.joints.push(joint);
      assembly?.instances.forEach((instance) => (instance.grounded = grounded.includes(instance.id)));
    });
    if (isBroken) {
      const snapshot = fake.snapshot();
      snapshot.assemblies[ASSEMBLY]!.broken_joints[IDS.joint] = "The face it used is gone.";
      fake.on("query_snapshot", () => completeUpdate(snapshot));
      await fake.emit({ type: "saved", revision: fake.revision });
      await settle();
    }
    const found = [BRACKET, PIN].filter((instance) => {
      act(() => startTask({ type: "place_instance", instance }));
      return screen.queryByText("A joint positions this part. Change the joint to move it.") !== null;
    });
    expect(found).toEqual(positioned);
  });

  it("T-PANEL-04 inserts, places and fixes parts", async () => {
    const fake = await open();
    act(() => startTask({ type: "insert_part" }));
    fill("Part", "Pin block");
    await submit("Insert");
    act(() => startTask({ type: "place_instance", instance: PIN }));
    fill("Position X", "10");
    fill("Turn about Z", "90");
    await submit("Apply");
    press("Release Bracket plate 1");
    await settle();
    const half = Math.SQRT1_2;
    expect(readable(fake.applied.map(({ commands: [command] }) => command))).toEqual([
      {
        type: "add_instance",
        assembly: ASSEMBLY,
        instance: {
          id: "#1",
          name: "",
          part: IDS.pin,
          grounded: false,
          placement: { translation: [0, 0, 0], rotation: [0, 0, 0, 1] },
        },
      },
      {
        type: "place_instance",
        assembly: ASSEMBLY,
        instance: PIN,
        placement: { translation: [10, 18, 12], rotation: readable([0, 0, half, half]) },
        grounded: false,
      },
      {
        type: "place_instance",
        assembly: ASSEMBLY,
        instance: BRACKET,
        placement: { translation: [0, 0, 0], rotation: [0, 0, 0, 1] },
        grounded: false,
      },
    ]);
  });

  it("T-PANEL-04 marks an instance whose part was deleted", async () => {
    await open((project) => void project.parts.pop());
    const item = screen.getByRole("button", { name: "Pin block 1" }).closest("li")!;
    expect(item.textContent).toContain("Its part was deleted.");
  });

  it.each([
    [[90, 0, 0], [Math.SQRT1_2, 0, 0, Math.SQRT1_2]],
    [[0, 90, 0], [0, Math.SQRT1_2, 0, Math.SQRT1_2]],
    // First about X, then about the fixed Z axis.
    [[90, 0, 90], [0.5, 0.5, 0.5, 0.5]],
    // The product of the three single turns, worked out separately.
    [[30, 40, 50], [0.080804688690840, 0.402198493534110, 0.303371774471260, 0.860042173697679]],
  ] as [Turns, Quaternion][])("T-PANEL-04 turns %j into a rotation and back", (turns, quaternion) => {
    toQuaternion(turns).forEach((value, index) => expect(value).toBeCloseTo(quaternion[index]!, 12));
    toTurns(quaternion).forEach((value, index) => expect(value).toBeCloseTo(turns[index]!, 6));
  });
});

describe("T-PANEL-04 checks", () => {
  const cells = () => {
    const [, ...rows] = screen.getAllByRole("row");
    return rows.map((row) => within(row).getAllByRole("cell").map(({ textContent }) => textContent));
  };

  it("T-PANEL-04 lists overlaps with names and volumes, and marks them once they are outdated", async () => {
    const fake = await open();
    const overlap = { a: BRACKET, a_component: null, b: PIN, b_component: null, volume: 1234.5 };
    const nothing = { too_close: [], unknown_heights: [], uncertain_heights: [], boxes: [], without_body: {} };
    fake.on("query_interference", () => ({ overlaps: [overlap], ...nothing }));
    press("Interference");
    await settle();
    expect(fake.calls.at(-1)?.args).toEqual({ assembly: ASSEMBLY, gap: 0 });
    expect(cells()).toEqual([["Bracket plate 1 and Pin block 1", "1234.5\u00a0mm³"]]);
    await act(async () => void fake.change("agent", [{ type: "rename_project", name: "New" }]));
    await settle();
    expect(screen.getByText("The assembly has changed since this was checked.")).toBeDefined();
    fake.off("query_interference");
    await submit("Check again");
    expect(screen.getByText("No parts overlap.")).toBeDefined();
    expect(screen.queryByText("The assembly has changed since this was checked.")).toBeNull();
  });

  it("T-PANEL-04 lists the quantity of every part", async () => {
    const fake = await open();
    fake.on("query_bill_of_materials", () => [
      { number: 1, part: IDS.bracket, name: "Bracket plate", quantity: 1 },
      { number: 2, part: IDS.pin, name: "Pin block", quantity: 4 },
    ]);
    press("Materials");
    await settle();
    expect(cells()).toEqual([["1", "Bracket plate", "1"], ["2", "Pin block", "4"]]);
    await act(async () => void fake.change("agent", [{ type: "rename_project", name: "New" }]));
    await settle();
    expect(screen.getByText("The assembly has changed since this list was made.")).toBeDefined();
    fake.off("query_bill_of_materials");
    await submit("Update list");
    expect(cells()).toEqual([["1", "Bracket plate", "1"], ["2", "Pin block", "1"]]);
  });

  it("T-PANEL-04 shows why a check failed", async () => {
    const fake = await open();
    fake.refuse("query_interference", { code: "KERNEL_TIMEOUT", message: "the geometry kernel took too long" });
    press("Interference");
    await settle();
    expect(screen.getByRole("alert").textContent).toBe("The geometry kernel took too long.");
  });
});
