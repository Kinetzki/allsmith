import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { noteAt, reasons } from "../../../../test/support/details";
import { circuit, electronics, ITEMS } from "../../../../test/support/electronics";
import { fill, press, submit, tick, turnTo } from "../../../../test/support/form";
import { changeAs, openSample, settle } from "../../../../test/support/open";
import { id } from "../../../dev/sample";
import type { Project, Shape } from "../../../shared/contract";
import { workspace } from "../../../shared/state/workspace";
import { ModeTabs } from "./ModeTabs";
import { ProjectBrowser } from "./ProjectBrowser";

const LAMP = id(570);

async function open(...changes: ((project: Project) => void)[]) {
  const fake = await openSample((project) => {
    Object.assign(project, electronics());
    for (const change of changes) change(project);
  });
  render(
    <>
      <ModeTabs />
      <ProjectBrowser />
    </>,
  );
  await turnTo("Boards");
  return fake;
}

const withoutBoards = (project: Project) => (project.boards = []);
const withLamp = ({ circuits }: Project) => circuits.push(circuit(LAMP, "Lamp"));
const button = () => screen.getByRole<HTMLButtonElement>("button", { name: /^New board/ });
const field = (label: string) => screen.getByLabelText<HTMLInputElement>(label);

describe("a new board", () => {
  it.each<[string, ((project: Project) => void)[], string, boolean]>([
    ["there is no circuit", [withoutBoards, (project) => (project.circuits = [])], "New board: needs a circuit", true],
    ["every circuit has one", [], "New board: every circuit has one", true],
    ["a circuit has none", [withLamp], "New board", false],
  ])("is offered or explained when %s", async (_, changes, label, isDisabled) => {
    await open(...changes);
    expect([button().getAttribute("aria-label"), button().disabled]).toEqual([label, isDisabled]);
  });

  it("belongs to the only circuit without one, has KiCad's rules, and is opened at once", async () => {
    const fake = await open(withoutBoards);
    press("New board");
    expect(screen.queryByLabelText("Circuit")).toBeNull();
    fill("Width", "40");
    fill("Height", "1in");
    await submit("Make the board");
    await settle();
    const board = fake.project.boards[0];
    expect(fake.applied).toEqual([{ commands: [{ type: "add_board", board }], label: "Add board" }]);
    const edge: Shape = { type: "rectangle", from: [0, 0], to: [40, 25.4] };
    expect(board).toMatchObject({
      name: "Blinker",
      circuit: ITEMS.circuit,
      copper_layers: 2,
      thickness: 1.6,
      outline: { type: "own", shapes: [edge] },
      placements: [],
    });
    expect(board?.rules.default).toEqual({ clearance: 0.2, track_width: 0.2, via_diameter: 0.6, via_hole: 0.3 });
    expect(workspace.get().document).toEqual({ type: "board", id: board?.id });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("can have four layers and no edge yet, and asks for the circuit when there are several", async () => {
    const fake = await open(withoutBoards, withLamp);
    press("New board");
    fill("Circuit", "Lamp");
    fill("Copper layers", "4");
    tick("Give it a rectangular edge");
    expect(screen.queryByLabelText("Width")).toBeNull();
    await submit("Make the board");
    expect(fake.project.boards).toMatchObject([{ name: "Lamp", circuit: LAMP, copper_layers: 4, outline: { type: "none" } }]);
  });

  it("is not made while a side cannot be, and says so at its field", async () => {
    await open(withLamp);
    press("New board");
    fill("Height", "0");
    expect(noteAt("Height")).toBe("Must be above 0 and at most 1000 mm.");
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Make the board" }).disabled).toBe(true);
  });

  it("tells why it is refused, and keeps what was entered", async () => {
    const fake = await open(withLamp);
    fake.refuse("change_apply", { code: "INVALID_ARGS", message: "no room" });
    press("New board");
    fill("Width", "40");
    await submit("Make the board");
    expect(reasons()).toEqual(["No room."]);
    expect(field("Width").value).toBe("40");
  });

  it("says so when an agent makes the board of the last circuit meanwhile", async () => {
    const fake = await open(withoutBoards);
    press("New board");
    const [board] = electronics().boards;
    if (!board) throw new Error("The sample has no board.");
    await changeAs(fake, "agent", [{ type: "add_board", board }]);
    expect(reasons()).toEqual(["Every circuit has a board by now."]);
  });
});
