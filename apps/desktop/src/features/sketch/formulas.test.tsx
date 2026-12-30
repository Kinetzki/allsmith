import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { fill, press, submit } from "../../../test/support/form";
import { clickAt, open as openSketch, sent } from "../../../test/support/sketch";
import { settle } from "../../../test/support/open";
import { id } from "../../dev/sample";
import type { Project } from "../../shared/contract";
import { editor } from "./editor";

const withNumbers = (project: Project) => {
  project.numbers = [
    { name: "width", formula: "80", value: 80 },
    { name: "height", formula: "width / 2", value: 40 },
  ];
};

const open = () => openSketch(withNumbers);
const field = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Length" });
const dimension = (name: string) => screen.getByRole("button", { name });
const shown = (name: string) => dimension(name).querySelector("text")?.textContent;

async function enter(text: string): Promise<void> {
  fireEvent.change(field(), { target: { value: text } });
  fireEvent.submit(field());
  await settle();
}

describe("T-SKETCHUI-21 formulas in a sketch", () => {
  it("T-SKETCHUI-21 lets a new dimension follow a formula, and shows its result with a sign", async () => {
    const { fake, canvas } = await open();
    await clickAt(canvas, 80, 25);
    press("Dimension");
    fireEvent.change(field(), { target: { value: "= height + 5" } });
    expect(within(field().closest("form")!).getByRole("status").textContent).toBe("45\u00a0mm");
    fireEvent.submit(field());
    await settle();
    const rule = { type: "distance", a: id(101), b: id(102), value: 45 };
    expect(sent(fake)).toEqual([
      [{ type: "add_constraint", constraint: { id: "#1", rule, formula: "height + 5" } }],
    ]);
    expect(shown("Distance 45")).toBe("ƒ 45");
    expect(shown("Distance 80")).toBe("80");
    expect(dimension("Distance 45").querySelector("title")?.textContent).toBe("= height + 5");
    expect(screen.getByRole("button", { name: "Edit Distance 45\u00a0mm" }).textContent).toBe("ƒ 45\u00a0mm");
  });

  it("T-SKETCHUI-21 changes the formula of a dimension, and ends it with a plain number", async () => {
    const { fake } = await open();
    fireEvent.doubleClick(dimension("Distance 80"));
    await enter("= width");
    fireEvent.doubleClick(dimension("Distance 80"));
    expect(field().value).toBe("= width");
    fireEvent.submit(field());
    await settle();
    fireEvent.doubleClick(dimension("Distance 80"));
    await enter("80");
    expect(sent(fake)).toEqual([
      [{ type: "set_constraint_formula", constraint: id(115), formula: "width" }],
      [{ type: "set_constraint_value", constraint: id(115), value: 80 }],
    ]);
    expect(shown("Distance 80")).toBe("80");
  });

  it("T-SKETCHUI-21 shows a mistake at the field and keeps it open", async () => {
    const { fake } = await open();
    fireEvent.doubleClick(dimension("Distance 80"));
    await enter("= with");
    const alert = () => within(field().closest("form")!).getByRole("alert").textContent;
    expect(alert()).toBe('There is no number called "with".');
    fake.refuse("change_apply", {
      code: "INVALID_ARGS",
      message: "invalid value for edits[0].formula: must be greater than 0",
      details: { field: "edits[0].formula" },
    });
    await enter("= width - 80");
    expect(alert()).toBe("Must be greater than 0.");
    expect(sent(fake)).toHaveLength(1);
    expect(shown("Distance 80")).toBe("80");
  });

  it("T-SKETCHUI-21 offers the names, and Escape puts them away before it closes the field", async () => {
    await open();
    fireEvent.doubleClick(dimension("Distance 80"));
    fireEvent.change(field(), { target: { value: "= he" } });
    fireEvent.click(screen.getByRole("option"));
    expect(field().value).toBe("= height");
    fireEvent.change(field(), { target: { value: "= wi" } });
    fireEvent.keyDown(field(), { key: "Escape" });
    expect(screen.queryByRole("option")).toBeNull();
    fireEvent.keyDown(field(), { key: "Escape" });
    expect(screen.queryByRole("textbox", { name: "Length" })).toBeNull();
  });

  it("T-SKETCHUI-21 keeps measuring in the same direction when a formula takes the place of a number", async () => {
    const { fake } = await open();
    const rule = { type: "horizontal_distance", a: id(101), b: id(100), value: -80 } as const;
    act(() => editor.set({ input: { rule, constraint: id(115) } }));
    expect(field().value).toBe("80");
    await enter("= height");
    expect(sent(fake)).toEqual([[{ type: "set_constraint_formula", constraint: id(115), formula: "-(height)" }]]);
  });

  it("T-SKETCHUI-21 lets the plane of a sketch follow a formula", async () => {
    const { fake } = await open();
    press("Change plane");
    fill("Offset", "= height");
    await submit("Move sketch");
    const formulas = { "sketch.plane.offset": "height" };
    expect(sent(fake)).toEqual([[{ type: "set_plane", plane: { type: "xy", offset: 40 }, formulas }]]);
    press("Change plane");
    expect(screen.getByLabelText<HTMLInputElement>("Offset").value).toBe("= height");
    fill("Offset", "40");
    await submit("Move sketch");
    expect(sent(fake).at(-1)).toEqual([{ type: "set_plane", plane: { type: "xy", offset: 40 }, formulas: {} }]);
  });
});
