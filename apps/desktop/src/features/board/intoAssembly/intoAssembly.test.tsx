import { act, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { openBoard } from "../../../../test/support/boardPage";
import { reasons } from "../../../../test/support/details";
import { board, BOARD, ITEMS } from "../../../../test/support/electronics";
import { fill, press, submit, tick } from "../../../../test/support/form";
import { readable } from "../../../../test/support/ids";
import { changeAs, settle } from "../../../../test/support/open";
import { id, IDS } from "../../../dev/sample";
import type { Assembly, Instance, Project } from "../../../shared/contract";
import { openDocument, workspace } from "../../../shared/state/workspace";

const BUTTON = "Put into an assembly…";
const IN_THERE = "This board is in there already. Another one is added.";
const CASE = { type: "assembly", id: IDS.assembly } as const;
const [DRONE, STAND, OTHER] = [id(581), id(582), id(583)];

const field = (label: string) => screen.getByLabelText<HTMLSelectElement>(label);
const isTicked = () => screen.getByLabelText<HTMLInputElement>("Fixed in place").checked;
const insert = () => screen.getByRole<HTMLButtonElement>("button", { name: "Insert" });

const instance = (content: Partial<Instance>): Instance =>
  ({
    id: "#1",
    name: "",
    board: ITEMS.board,
    grounded: false,
    placement: { translation: [0, 0, 0], rotation: [0, 0, 0, 1] },
    ...content,
  }) as Instance;

const withoutAssemblies = (project: Project) => void (project.assemblies = []);
const withAssembly = (name: string, key: string, instances: Instance[] = []) => ({ assemblies }: Project) =>
  void assemblies.push({ id: key, name, instances, joints: [] } satisfies Assembly);

describe("T-BOARDUI-15 putting the open board into an assembly", () => {
  it("T-BOARDUI-15 adds it at the origin, and opens the assembly", async () => {
    const { fake } = await openBoard();
    press(BUTTON);
    expect(field("Assembly").selectedOptions[0]?.text).toBe("Bracket with pin");
    expect(isTicked()).toBe(false);
    await submit("Insert");
    expect(readable(fake.applied)).toEqual([
      { commands: [{ type: "add_instance", assembly: IDS.assembly, instance: instance({}) }], label: "Put board into assembly" },
    ]);
    expect(workspace.get().document).toEqual(CASE);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it.each<[string, ((project: Project) => void)[], string]>([
    ["there is none", [withoutAssemblies], "Assembly 1"],
    ["the user wants a new one", [withAssembly("Assembly 1", OTHER)], "Assembly 2"],
  ])("T-BOARDUI-15 makes the assembly in the same step when %s", async (_, changes, name) => {
    const { fake } = await openBoard(...changes);
    press(BUTTON);
    fill("Assembly", "New assembly");
    expect(isTicked()).toBe(true);
    await submit("Insert");
    expect(readable(fake.applied.map(({ commands }) => commands))).toEqual([
      [
        { type: "add_assembly", id: "#1", name },
        { type: "add_instance", assembly: "#1", instance: instance({ id: "#2", grounded: true }) },
      ],
    ]);
    expect(workspace.get().document).toEqual({ type: "assembly", id: fake.project.assemblies.at(-1)?.id });
  });

  it("T-BOARDUI-15 offers the one that was open last first, and a new one last", async () => {
    await openBoard(withAssembly("Drone", DRONE), withAssembly("Test stand", STAND));
    act(() => openDocument({ type: "assembly", id: DRONE }));
    act(() => openDocument(BOARD));
    press(BUTTON);
    expect([...field("Assembly").options].map(({ text }) => text)).toEqual([
      "Drone",
      "Bracket with pin",
      "Test stand",
      "New assembly",
    ]);
    expect(field("Assembly").value).toBe(DRONE);
  });

  it("T-BOARDUI-15 fixes the first thing in an assembly in place, unless the user has said otherwise", async () => {
    await openBoard(withAssembly("Drone", DRONE));
    press(BUTTON);
    const seen = ["Drone", "Bracket with pin"].map((name) => {
      fill("Assembly", name);
      return isTicked();
    });
    expect(seen).toEqual([true, false]);
    tick("Fixed in place");
    fill("Assembly", "Drone");
    fill("Assembly", "Bracket with pin");
    expect(isTicked()).toBe(true);
  });

  it("T-BOARDUI-15 says when it is in there already, and adds another one all the same", async () => {
    const { fake } = await openBoard(withAssembly("Drone", DRONE, [instance({ id: OTHER, grounded: true })]));
    press(BUTTON);
    expect(screen.queryByText(IN_THERE)).toBeNull();
    fill("Assembly", "Drone");
    expect(screen.getByText(IN_THERE)).toBeDefined();
    await submit("Insert");
    expect(fake.project.assemblies.find((one) => one.id === DRONE)?.instances).toHaveLength(2);
  });

  it("T-BOARDUI-15 tells why it is refused, and stays", async () => {
    const { fake } = await openBoard();
    fake.refuse("change_apply", { code: "INVALID_ARGS", message: "no room" });
    press(BUTTON);
    await submit("Insert");
    expect(reasons()).toEqual(["No room."]);
    expect(workspace.get().document).toEqual(BOARD);
  });

  it("T-BOARDUI-15 changes nothing when it is cancelled", async () => {
    const { fake } = await openBoard();
    press(BUTTON);
    press("Cancel");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(fake.applied).toEqual([]);
    expect(workspace.get().document).toEqual(BOARD);
  });

  it("T-BOARDUI-15 waits for another choice when an agent deletes the chosen assembly", async () => {
    const { fake } = await openBoard();
    press(BUTTON);
    await changeAs(fake, "agent", [{ type: "delete_assembly", assembly: IDS.assembly }]);
    expect(insert().disabled).toBe(true);
    fill("Assembly", "New assembly");
    expect(insert().disabled).toBe(false);
  });

  it("T-BOARDUI-15 does not go on with another board when an agent deletes this one", async () => {
    const { fake } = await openBoard(({ boards }) => void boards.push(board(OTHER, "Power board")));
    press(BUTTON);
    await changeAs(fake, "agent", [{ type: "delete_board", board: ITEMS.board }]);
    await settle();
    expect(workspace.get().document).toEqual({ type: "board", id: OTHER });
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
