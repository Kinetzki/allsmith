import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { ASSEMBLY, open } from "../../../../test/support/assembly";
import { onlyBoard, withBoard } from "../../../../test/support/boardInAssembly";
import { board, ITEMS } from "../../../../test/support/electronics";
import { fill, press, submit } from "../../../../test/support/form";
import { readable } from "../../../../test/support/ids";
import { id } from "../../../dev/sample";
import type { Project } from "../../../shared/contract";
import { startTask, workspace } from "../../../shared/state/workspace";

const POWER = id(580);
const MEMBERS = "Parts and boards in this assembly";

const PLACES = {
  "the toolbar": () => screen.getByRole("toolbar", { name: "Assembly" }),
  "the list": () => screen.getByRole("region", { name: MEMBERS }),
};
type Place = keyof typeof PLACES;

const button = (place: Place, name: string) =>
  within(PLACES[place]()).getByRole<HTMLButtonElement>("button", { name });
const field = (label: string) => screen.getByLabelText<HTMLSelectElement>(label);
const offered = (label: string) => [...field(label).options].map(({ text }) => text);

function withTwoBoards(project: Project): void {
  withBoard(project);
  project.boards.push(board(POWER, "Power board"));
}

const withoutParts = (project: Project) => (project.parts = []);
const emptied = ({ assemblies }: Project) => assemblies.forEach((assembly) => (assembly.instances = []));

describe("T-PANEL-43 inserting a board", () => {
  it.each<Place>(["the toolbar", "the list"])("T-PANEL-43 offers only boards and puts in the chosen one, from %s", async (place) => {
    const fake = await open(withTwoBoards);
    fireEvent.click(button(place, "Insert board"));
    expect(offered("Board")).toEqual(["Blinker board", "Power board"]);
    fill("Board", "Power board");
    await submit("Insert");
    const instance = { ...onlyBoard(), id: "#1", board: POWER, placement: { translation: [0, 0, 0], rotation: [0, 0, 0, 1] } };
    expect(readable(fake.applied.map(({ commands }) => commands))).toEqual([
      [{ type: "add_instance", assembly: ASSEMBLY, instance }],
    ]);
    // It has no name of its own, so it goes by that of the board.
    expect(button("the list", "Power board")).toBeDefined();
    expect(workspace.get().task).toEqual({ type: "none" });
  });

  it("T-PANEL-43 offers only parts under the other button", async () => {
    await open(withBoard);
    fireEvent.click(button("the toolbar", "Insert part"));
    expect(offered("Part")).toEqual(["Bracket plate", "Pin block"]);
  });

  it("T-PANEL-43 begins anew when the user goes from parts to boards", async () => {
    const fake = await open(withBoard);
    fireEvent.click(button("the toolbar", "Insert part"));
    fireEvent.click(button("the toolbar", "Insert board"));
    await submit("Insert");
    expect(fake.applied[0]?.commands[0]).toMatchObject({ instance: { board: ITEMS.board } });
  });

  it("T-PANEL-43 fixes the first one in place", async () => {
    const fake = await open((project) => {
      withBoard(project);
      withoutParts(project);
      emptied(project);
    });
    act(() => startTask({ type: "insert_board" }));
    await submit("Insert");
    expect(fake.applied[0]?.commands[0]).toMatchObject({ instance: { board: ITEMS.board, grounded: true } });
  });

  it("T-PANEL-43 changes nothing when it is cancelled", async () => {
    const fake = await open(withBoard);
    act(() => startTask({ type: "insert_board" }));
    press("Cancel");
    expect(fake.applied).toEqual([]);
    expect(screen.queryByLabelText("Board")).toBeNull();
  });
});

describe("T-PANEL-44 what cannot be inserted", () => {
  const NO_PARTS = "Insert part: The project has no parts";
  const NO_BOARDS = "Insert board: The project has no boards";

  it.each<[string, (project: Project) => unknown, string[]]>([
    ["only parts", () => undefined, ["Insert part", NO_BOARDS]],
    ["only boards", (project) => [withBoard(project), withoutParts(project)], [NO_PARTS, "Insert board"]],
    ["neither", withoutParts, [NO_PARTS, NO_BOARDS]],
    ["both", withBoard, ["Insert part", "Insert board"]],
  ])("T-PANEL-44 is grey and says why, in a project with %s", async (_, prepare, titles) => {
    await open((project) => void prepare(project));
    for (const place of ["the toolbar", "the list"] as const) {
      const buttons = ["Insert part", "Insert board"].map((name) => button(place, name));
      expect(buttons.map(({ title }) => title)).toEqual(titles);
      expect(buttons.map(({ disabled }) => disabled)).toEqual(titles.map((title) => title.includes("no ")));
    }
  });

  it("T-PANEL-44 names parts and boards in an assembly without anything", async () => {
    await open(emptied);
    expect(PLACES["the list"]().textContent).toContain("Insert a part or a board to start.");
    expect(within(PLACES["the list"]()).getByRole("list", { name: MEMBERS }).children).toHaveLength(0);
  });
});
