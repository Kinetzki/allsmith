import { fireEvent, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import { fill, press, submit } from "../../../test/support/form";
import { settle } from "../../../test/support/open";
import { exported, openSheet as open, sizeWindow } from "../../../test/support/sheet";
import { IDS } from "../../dev/sample";
import { backend } from "../../shared/ipc/backend";
import type { CuttingLine, DimensionTarget, DrawingSheet } from "../../shared/contract";

beforeEach(sizeWindow);

const edge = (name: string): DimensionTarget => ({ instance: null, shape: { kind: "edge", name, neighbors: [] } });
const [TOP_EDGE, RIGHT_EDGE] = [`${IDS.plate}/top/2`, `${IDS.plate}/top/1`];
const RIM = `${IDS.hole}/top/0`;

const cellOf = (container: HTMLElement, label: string) =>
  [...container.querySelectorAll(".dw-border g")].find((group) => group.textContent?.startsWith(label));

describe("T-DRAWUI-01 placing views", () => {
  it("T-DRAWUI-01 places a base view where the sheet is clicked", async () => {
    const { clickAt, sent } = await open();
    press("Base view");
    fill("Model", "Pin block");
    fill("Seen from", "Top");
    await clickAt(240, 60);
    expect(sent()).toEqual([
      [
        {
          type: "add_view",
          drawing: IDS.drawing,
          view: {
            id: "#1",
            name: "Top 2",
            position: [240, 60],
            kind: { type: "base", model: { type: "part", id: IDS.pin }, direction: "top" },
          },
        },
      ],
    ]);
    expect(screen.getByRole("region", { name: "View" })).toBeDefined();
    expect(screen.getByRole("button", { name: "Select" }).getAttribute("aria-pressed")).toBe("true");
  });

  it("T-DRAWUI-01 places a projected view in line with its parent", async () => {
    const { clickAt, sent } = await open();
    press("Projected");
    await clickAt(110, 70);
    expect(sent()[0]).toMatchObject([
      { type: "add_view", view: { position: [100, 70], kind: { type: "projected", parent: IDS.topView, side: "below" } } },
    ]);
  });

  it("T-DRAWUI-01 places a section through the point clicked on its parent", async () => {
    const { clickAt, sent } = await open();
    press("Section");
    await settle();
    // The plate's corner lies at (60, 105) on the sheet, so this is 20 from the model's origin.
    await clickAt(80, 130);
    expect(screen.getByLabelText<HTMLInputElement>("Position").value).toBe("20");
    await clickAt(200, 50);
    expect(sent()).toEqual([
      [
        {
          type: "add_view",
          drawing: IDS.drawing,
          view: {
            id: "#1",
            name: "Section A-A",
            position: [200, 50],
            kind: { type: "section", parent: IDS.topView, origin: [20, 0, 0], normal: [-1, 0, 0] },
          },
        },
      ],
    ]);
  });

  it("T-DRAWUI-01 places views without the pointer", async () => {
    const { sent } = await open();
    press("Base view");
    press("Place in the middle");
    await settle();
    press("Projected");
    fill("From view", "Top");
    press("Below");
    await settle();
    press("Section");
    fill("From view", "Top");
    fill("Cutting line", "Horizontal");
    fill("Position", "1 in");
    press("Place beside the view");
    await settle();
    expect(sent().flat()).toMatchObject([
      { view: { name: "Front", position: [148.5, 105] } },
      { view: { position: [100, 40], kind: { side: "below" } } },
      { view: { position: [100, 220], kind: { type: "section", origin: [0, 25.4, 0], normal: [0, -1, 0] } } },
    ]);
  });

  it("T-DRAWUI-01 keeps the tool and says why when a view is refused", async () => {
    const { fake, clickAt } = await open();
    fake.refuse("change_apply", { code: "INVALID_ARGS", message: "the sheet has too many views" });
    press("Base view");
    await clickAt(240, 60);
    expect(screen.getByRole("alert").textContent).toBe("The sheet has too many views.");
    expect(screen.getByRole("button", { name: "Base view" }).getAttribute("aria-pressed")).toBe("true");
  });
});

describe("T-DRAWUI-01 placing dimensions", () => {
  it("T-DRAWUI-01 measures one picked edge with the text where the sheet is clicked", async () => {
    const { clickAt, find, sent } = await open();
    press("Dimension");
    await settle();
    await clickAt(100, 155, find(`[data-view="${IDS.topView}"] ~ .dw-edges [data-edge="${TOP_EDGE}"]`));
    await clickAt(105, 170);
    expect(sent()).toEqual([
      [
        {
          type: "add_dimension",
          drawing: IDS.drawing,
          dimension: { id: "#1", view: IDS.topView, kind: { type: "linear", a: edge(TOP_EDGE), b: null }, text_at: [5, 40] },
        },
      ],
    ]);
  });

  it.each([
    [[TOP_EDGE, RIGHT_EDGE], { type: "angle", a: edge(TOP_EDGE), b: edge(RIGHT_EDGE) }],
    [[TOP_EDGE, `${IDS.plate}/top/0`], { type: "linear", a: edge(TOP_EDGE), b: edge(`${IDS.plate}/top/0`) }],
    [[RIM], { type: "diameter", edge: edge(RIM) }],
    [[RIM, `${IDS.hole}/top/1`], { type: "linear", a: edge(RIM), b: edge(`${IDS.hole}/top/1`) }],
  ])("T-DRAWUI-01 chooses the kind of dimension from the picked edges %j", async (names, kind) => {
    const { clickAt, find, sent } = await open();
    press("Dimension");
    await settle();
    for (const name of names) await clickAt(0, 0, find(`[data-edge="${name}"]`));
    await clickAt(150, 190);
    expect(sent()[0]).toMatchObject([{ type: "add_dimension", dimension: { kind } }]);
  });

  it("T-DRAWUI-01 shows a round edge as a radius on request, placed from the panel", async () => {
    const { clickAt, find, sent } = await open();
    press("Dimension");
    await settle();
    await clickAt(0, 0, find(`[data-edge="${RIM}"]`));
    fill("Show as", "Radius");
    await submit("Place above the view");
    expect(sent()[0]).toMatchObject([{ type: "add_dimension", dimension: { kind: { type: "radial", edge: edge(RIM) } } }]);
  });
});

describe("T-DRAWUI-01 the sheet", () => {
  it("T-DRAWUI-01 sets dimensions without geometry apart from the others", async () => {
    const { container } = await open();
    const [good, dangling] = [IDS.widthDimension, IDS.lostDimension].map(
      (dimension) => container.querySelector(`[data-dimension="${dimension}"]`)!,
    );
    expect(good!.getAttribute("aria-label")).toBe("Dimension 80");
    expect(good!.classList).not.toContain("dw-dangling");
    expect(good!.querySelector(".dw-dimension-lines")).not.toBeNull();
    expect(dangling!.getAttribute("aria-label")).toBe("Dimension without a value: the edge it measures is gone");
    expect(dangling!.classList).toContain("dw-dangling");
    expect(dangling!.textContent).toContain("?");
    expect(dangling!.querySelector(".dw-dimension-lines")).toBeNull();
    press("Dimension in Top: the edge it measures is gone");
    expect(screen.getByRole("alert").textContent).toBe(
      "It has no value: the edge it measures is gone. Delete it and add it again.",
    );
  });

  it("T-DRAWUI-01 prints the engine's text and names the unit in the title block", async () => {
    const { container } = await open((_, project) => {
      project.units = "inches";
    });
    // 80 mm is 3.1496 in. The number in millimetres must not appear on a sheet in inches.
    const text = container.querySelector(`[data-dimension="${IDS.widthDimension}"]`)!.textContent;
    expect(text).toBe("3.1496");
    expect(cellOf(container, "Units")?.textContent).toBe("Unitsin");
  });

  it("T-DRAWUI-01 shows where a section cuts a view, with the view's name below it", async () => {
    const end = (y: number, inwards: number): CuttingLine["ends"][number] => ({
      stroke: [[80, y], [80, y + 6 * inwards]],
      shaft: [[90, y], [85, y]],
      head: [[80, y], [85, y + 1], [85, y - 1]],
      label_at: [93, y],
    });
    const cut: CuttingLine = { section: "s", label: "A", line: [[80, 50], [80, 165]], ends: [end(50, 1), end(165, -1)] };
    const { fake, container } = await open();
    const { revision, sheet } = (await backend.query.drawing(IDS.drawing)) as DrawingSheet;
    const [{ outcome }] = sheet.views as [DrawingSheet["sheet"]["views"][number]];
    if (outcome.type === "drawn") outcome.cutting_lines.push(cut);
    fake.on("drawing_render", () => ({ revision: revision + 1, sheet }));
    fake.change("agent", [{ type: "rename_project", name: "New" }]);
    await settle();
    await settle();

    const top = container.querySelector(`[data-view="${IDS.topView}"]`)!;
    expect(top.querySelector(".dw-cutting-line")!.getAttribute("d")).toBe("M80 50L80 165");
    expect(top.querySelector(".dw-cutting-ends")!.getAttribute("d")).toBe("M80 50L80 56M90 50L85 50M80 165L80 159M90 165L85 165");
    expect(top.querySelector(".dw-cutting .dw-arrows")!.getAttribute("d")).toBe("M80 50L85 51L85 49ZM80 165L85 166L85 164Z");
    const letters = [...top.querySelectorAll(".dw-cutting text")];
    expect(letters.map((letter) => [letter.textContent, letter.getAttribute("transform")])).toEqual([
      ["A", "translate(93 47.5) scale(1 -1)"],
      ["A", "translate(93 162.5) scale(1 -1)"],
    ]);
    expect(top.querySelector(".dw-caption")!.getAttribute("transform")).toBe("translate(100 39) scale(1 -1)");
  });

  it("T-DRAWUI-01 shows a long title as small and as short as it will be exported", async () => {
    const { container } = await open((drawing) => {
      drawing.title_block.title = "A very long title ".repeat(12);
    });
    const title = cellOf(container, "Title")?.querySelector("text:last-child");
    expect(title?.textContent).toBe(`${"A very long title ".repeat(4)}…`);
    expect(Number(title?.getAttribute("textLength"))).toBeCloseTo(126.28, 1);
  });

  it("T-DRAWUI-01 lets the tails of the title end above the line below it, as in the exports", async () => {
    const { container } = await open();
    const cell = cellOf(container, "Title")!;
    const place = cell.querySelector("text:last-child")!.getAttribute("transform")!;
    const baseline = Number(/^translate\(\S+ ([\d.]+)\)/.exec(place)![1]);
    expect(baseline - Number(cell.querySelector("rect")!.getAttribute("y"))).toBeCloseTo(2.4);
  });

  it("T-DRAWUI-01 shows a view that cannot be drawn with its reason", async () => {
    const { container } = await open((_, project) => {
      project.parts = project.parts.filter(({ id }) => id !== IDS.bracket);
    });
    expect(container.querySelectorAll(".dw-failed")).toHaveLength(2);
    expect(screen.getByRole("button", { name: "Top: the part it shows was deleted" })).toBeDefined();
  });

  it("T-DRAWUI-01 moves a view and a dimension by dragging, each as one change", async () => {
    const { drag, find, sent } = await open();
    await drag([200, 130], [230, 160]);
    await drag([100, 94], [110, 90], find(`[data-dimension="${IDS.widthDimension}"]`));
    expect(sent()).toMatchObject([
      // A projected view only moves along the line to its parent.
      [{ type: "edit_view", view: { id: IDS.frontView, position: [230, 130] } }],
      [{ type: "edit_dimension", dimension: { id: IDS.widthDimension, text_at: [10, -40] } }],
    ]);
  });

  it("T-DRAWUI-01 changes the sheet, the title block and a view, and deletes what is selected", async () => {
    const { clickAt, sent } = await open();
    fill("Size", "A3 landscape");
    await settle();
    fill("Scale", "Other…");
    fill("Other scale", "1:4");
    await submit("Set scale");
    fill("Revision", "B");
    fill("Projection", "Third angle (ASME)");
    await settle();
    fill("Revision", "B");
    await submit("Apply");
    expect(sent().flat()).toMatchObject([
      { type: "set_sheet", sheet: { width: 420, height: 297, scale: 1 } },
      { type: "set_sheet", sheet: { width: 420, scale: 0.25 } },
      { type: "set_sheet", sheet: { projection: "third", scale: 0.25 } },
      { type: "set_title_block", title_block: { title: "Bracket plate", revision: "B" } },
    ]);
    await clickAt(0, 0);
    press("Dimension in Top: the edge it measures is gone");
    fireEvent.keyDown(window, { key: "Delete" });
    await settle();
    expect(sent().at(-1)).toEqual([{ type: "delete_dimension", drawing: IDS.drawing, dimension: IDS.lostDimension }]);
  });

  it("T-DRAWUI-01 exports the drawing and reports the file", async () => {
    const { fake } = await open();
    press("PDF");
    await settle();
    expect(fake.calls.at(-1)).toEqual({
      command: "exchange_export",
      args: { target: { type: "drawing", id: IDS.drawing }, format: "pdf", despiteProblems: false },
    });
    expect(exported).toHaveBeenLastCalledWith("C:\\Projects\\Bracket\\bracket.step");
  });

  it("T-DRAWUI-01 draws the sheet again after every change, and keeps the last one when that fails", async () => {
    const { fake, container } = await open();
    fake.refuse("drawing_render", { code: "KERNEL_TIMEOUT", message: "the geometry kernel took too long" });
    fake.change("agent", [{ type: "rename_project", name: "New" }]);
    await settle();
    await settle();
    expect(screen.getByRole("alert").textContent).toBe("The sheet could not be drawn. The geometry kernel took too long.");
    expect(container.querySelectorAll("[data-view]")).toHaveLength(2);
  });
});
