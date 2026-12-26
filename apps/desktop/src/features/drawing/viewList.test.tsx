import { fireEvent, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import { press } from "../../../test/support/form";
import { settle } from "../../../test/support/open";
import { openSheet as open, sizeWindow } from "../../../test/support/sheet";
import { editor } from "./editor";

beforeEach(sizeWindow);

const rows = () => within(screen.getByRole("region", { name: /^Views/ })).queryAllByRole("button");
const names = () => rows().map(({ textContent }) => textContent);
const marked = () => rows().flatMap((row) => (row.getAttribute("aria-current") === "true" ? [row.textContent] : []));
const first = () => names()[0] ?? "";

function chooseFirst(): void {
  const [row] = rows();
  if (row) fireEvent.click(row);
}

describe("T-DRAWUI-02 the list of views", () => {
  it("T-DRAWUI-02 names all views on the sheet, none of them marked at first", async () => {
    const { fake } = await open();
    const views = fake.project.drawings[0]?.views ?? [];
    expect(views.length).toBeGreaterThan(1);
    expect(names()).toEqual(views.map(({ name }) => name));
    expect(screen.getByRole("region", { name: `Views (${views.length})` })).toBeDefined();
    expect(marked()).toEqual([]);
  });

  it("T-DRAWUI-02 selects a view at a click and shows its details", async () => {
    await open();
    chooseFirst();
    expect(marked()).toEqual([first()]);
    expect(screen.getByLabelText<HTMLInputElement>("Name").value).toBe(first());
  });

  it("T-DRAWUI-02 puts away the open tool", async () => {
    await open();
    press("Base view");
    chooseFirst();
    expect(editor.get().tool).toEqual({ type: "select" });
    expect(marked()).toEqual([first()]);
  });

  it("T-DRAWUI-02 follows when the selected view is deleted", async () => {
    await open((drawing) => {
      drawing.views = drawing.views.slice(0, 1);
      drawing.dimensions = [];
    });
    chooseFirst();
    fireEvent.keyDown(window, { key: "Delete" });
    await settle();
    expect(names()).toEqual([]);
    expect(screen.getByText("There are no views yet.")).toBeDefined();
  });

  it("T-DRAWUI-02 marks a view that cannot be drawn, with the reason", async () => {
    await open((_, project) => {
      project.parts = [];
    });
    const [row] = rows();
    expect(row?.className).toBe("dw-view-failed");
    expect(row?.title).toBe("The part it shows was deleted.");
  });
});
