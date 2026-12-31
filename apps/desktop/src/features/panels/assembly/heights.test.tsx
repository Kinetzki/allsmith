import { act, fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { open } from "../../../../test/support/assembly";
import { COIL, HEADER, heightOf, ON_BOARD, PLACE, withBoardInAssembly } from "../../../../test/support/boardInAssembly";
import { enter, noteAt, reasons } from "../../../../test/support/details";
import { fill, press, submit } from "../../../../test/support/form";
import { settle } from "../../../../test/support/open";
import { clearSelection, selectComponent } from "../../../shared/state/selection";

const J1 = { instance: PLACE, item: ON_BOARD.j1 };
const L1 = { instance: PLACE, item: ON_BOARD.l1 };

async function check() {
  press("Interference");
  await settle();
  await settle();
}

it("T-LIBRARYUI-07 offers a component on a board in an assembly a 3D shape from a file", async () => {
  const fake = await open(withBoardInAssembly);
  act(() => selectComponent(L1));
  fake.shapes.file = "coil.step";
  await submit("Choose a file…");
  await settle();
  const withFile = fake.project.footprints.filter(({ models }) => models.some(({ origin }) => origin?.type === "file"));
  expect(withFile.map(({ id }) => id)).toEqual([COIL]);
  expect(screen.getByRole("button", { name: "Remove coil.step" })).toBeDefined();
});

describe("T-PANEL-06 entering a height", () => {
  const PLACES: [string, () => Promise<unknown>][] = [
    ["the list of what is missing", async () => press("Show the list")],
    ["the details of a component", async () => act(() => selectComponent(L1))],
    ["the result of a check", check],
  ];
  /** Two kinds of components are in the list, and the coils come last. */
  const field = () => screen.getAllByLabelText<HTMLInputElement>("Height").at(-1)!;

  async function type(value: string) {
    fireEvent.change(field(), { target: { value } });
    fireEvent.keyDown(field(), { key: "Enter" });
    await settle();
    await settle();
  }

  it.each(PLACES)("T-PANEL-06 sends one step for all components with the footprint from %s", async (_, show) => {
    const fake = await open(withBoardInAssembly);
    await show();
    expect(field().placeholder).toBe("Not known");
    const note = document.getElementById(field().getAttribute("aria-describedby") ?? "");
    expect(note?.textContent).toBe("For both with this footprint.");
    await type("0.1in");
    expect(fake.applied).toEqual([{ commands: [heightOf(COIL, 2.54)], label: "Set the height of Coil 5 mm" }]);
    expect(fake.project.footprints.find(({ id }) => id === COIL)?.height).toBe(2.54);
  });

  it.each(PLACES.slice(0, 2))("T-PANEL-06 takes an empty field in %s as not known", async (_, show) => {
    const fake = await open((project) => {
      withBoardInAssembly(project);
      for (const footprint of project.footprints) if (footprint.id === COIL) footprint.height = 4;
    });
    await show();
    expect(field().value).toBe("4");
    await type("");
    expect(fake.applied.map(({ commands }) => commands)).toEqual([[heightOf(COIL, null)]]);
    expect(field().value).toBe("");
    fireEvent.blur(field());
    await settle();
    expect(fake.applied).toHaveLength(1);
  });

  it("T-PANEL-06 counts components in all circuits and loose footprints, because the height is that of the footprint", async () => {
    await open((project) => {
      withBoardInAssembly(project);
      for (const loose of project.boards[0]?.loose ?? []) loose.footprint = COIL;
    });
    act(() => selectComponent(L1));
    expect(noteAt("Height")).toBe("For all 3 with this footprint.");
    act(() => selectComponent(J1));
    expect(noteAt("Height")).toBe("For this component only.");
  });

  it("T-PANEL-06 shows a refusal at the field and keeps what was typed", async () => {
    const fake = await open(withBoardInAssembly);
    act(() => selectComponent(J1));
    await enter("Height", "2000");
    expect(noteAt("Height")).toBe("Must be from 0 to 1000 mm.");
    expect(screen.getByLabelText<HTMLInputElement>("Height").value).toBe("2000");
    expect(fake.project.footprints.find(({ id }) => id === HEADER)?.height).toBe(8.5);
  });

  it("T-PANEL-06 does not lose a refusal when something else is selected right after", async () => {
    await open(withBoardInAssembly);
    act(() => selectComponent(J1));
    fill("Height", "2000");
    fireEvent.blur(screen.getByLabelText("Height"));
    act(() => clearSelection());
    await settle();
    await settle();
    expect(reasons()).toEqual(["The height of Header 1x02 stays as it was. Must be from 0 to 1000 mm."]);
    press("Dismiss");
    expect(reasons()).toEqual([]);
  });

  it("T-PANEL-06 takes a height of 0 for a component that has no body, and lists it no longer", async () => {
    const fake = await open(withBoardInAssembly);
    press("Show the list");
    await type("0");
    expect(fake.applied.map(({ commands }) => commands)).toEqual([[heightOf(COIL, 0)]]);
    expect(screen.getByText("1 component has no 3D shape.")).toBeDefined();
    expect(screen.queryByRole("group", { name: "Coil 5 mm" })).toBeNull();
  });

  it("T-PANEL-06 sends nothing that cannot be read as a length", async () => {
    const fake = await open(withBoardInAssembly);
    act(() => selectComponent(J1));
    await enter("Height", "tall");
    expect(fake.applied).toEqual([]);
    expect(screen.getByLabelText<HTMLInputElement>("Height").value).toBe("tall");
  });
});
