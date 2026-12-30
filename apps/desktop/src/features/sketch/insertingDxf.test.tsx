import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { onScreen } from "../../../test/support/fakeRenderer";
import { fill, holdBack, press, submit } from "../../../test/support/form";
import { readable } from "../../../test/support/ids";
import { settle } from "../../../test/support/open";
import { clickAt, open } from "../../../test/support/sketch";
import { COVER_FILE } from "../../dev/dxfFiles";
import type { FakeBackend } from "../../dev/fakeBackend";
import type { DxfInsertion, FlatFileUnit } from "../../shared/contract";
import { distance2, middle2, type Vec2 } from "../../shared/geometry/vector";
import { session } from "../../shared/state/session";
import { round } from "./model/drafting";

const { path } = COVER_FILE;
const BUTTON = "Insert DXF file";
const box = () => screen.queryByRole("group", { name: "DXF file" });
const lines = () => [...box()!.querySelectorAll("p")].map(({ textContent }) => textContent);
const unit = () => screen.getByLabelText<HTMLSelectElement>("File unit").value;
const isChosen = () => screen.getByRole("button", { name: BUTTON }).getAttribute("aria-pressed") === "true";
const shapes = (canvas: HTMLElement) => canvas.querySelectorAll("path.sk-entity").length;
const steps = () => session.get().snapshot?.undo?.label;

const inserted = (fake: FakeBackend) =>
  readable(fake.calls.filter(({ command }) => command === "dxf_insert").map(({ args }) => args.insertion as DxfInsertion));

/** The sketch is a plate of 80 by 50 from its origin on. The file has a cover of 40 by 20 around (30, 20). */
async function withFile() {
  const opened = await open();
  opened.fake.dxf.file = COVER_FILE;
  await submit(BUTTON);
  return opened;
}

async function moveTo(canvas: HTMLElement, x: number, y: number) {
  fireEvent.pointerMove(canvas, onScreen(x, y));
  await settle();
}

/** The lowest and the highest corner on the screen of what goes with the pointer. */
function around(canvas: HTMLElement): { low: Vec2; high: Vec2 } | undefined {
  const drawn = canvas.querySelector("path.sk-proposed")?.getAttribute("d");
  if (!drawn) return undefined;
  const points = [...drawn.matchAll(/[ML](\S+) (-?[\d.]+)/g)].map(([, x, y]): Vec2 => [Number(x), Number(y)]);
  const [xs, ys] = [points.map(([x]) => x), points.map(([, y]) => y)];
  return { low: [Math.min(...xs), Math.max(...ys)], high: [Math.max(...xs), Math.min(...ys)] };
}

function expectAround(canvas: HTMLElement, low: Vec2, high: Vec2) {
  const shown = around(canvas)!;
  for (const [corner, wanted] of [[shown.low, low], [shown.high, high]] as const) {
    const { clientX, clientY } = onScreen(...wanted);
    expect(corner[0]).toBeCloseTo(clientX, 1);
    expect(corner[1]).toBeCloseTo(clientY, 1);
  }
}

describe("T-SKETCHUI-24 a DXF file in a sketch", () => {
  it("T-SKETCHUI-24 shows what is in the file before the click inserts it", async () => {
    const { fake, canvas } = await withFile();
    const before = shapes(canvas);
    expect(within(box()!).getByText("cover.dxf")).toBeDefined();
    expect([unit(), ...lines()]).toEqual([
      "mm",
      "40 × 20\u00a0mm",
      "The file does not name one.",
      "2 small gaps closed.",
      "Left out: 3 texts, 1 dimension.",
    ]);
    expect(screen.getByText("Click where the middle of the drawing goes.")).toBeDefined();
    expect([isChosen(), around(canvas)], "nothing to see until the pointer is there").toEqual([true, undefined]);

    await moveTo(canvas, 40, 20);
    expectAround(canvas, [20, 10], [60, 30]);
    expect([inserted(fake), shapes(canvas)]).toEqual([[], before]);

    await clickAt(canvas, 40, 20);
    expect(inserted(fake)).toEqual([{ path, unit: "mm", center: [40, 20], construction: false }]);
    expect(shapes(canvas)).toBe(before + 5);
    expect(steps()).toBe("Insert DXF file");
    expect([box(), isChosen(), around(canvas)]).toEqual([null, false, undefined]);
  });

  it("T-SKETCHUI-24 has another size in another unit", async () => {
    const { fake, canvas } = await withFile();
    fill("File unit", "Centimetres");
    await settle();
    expect([unit(), lines()[0]]).toEqual(["cm", "400 × 200\u00a0mm"]);
    await moveTo(canvas, 40, 20);
    expectAround(canvas, [-160, -80], [240, 120]);
    await clickAt(canvas, 40, 20);
    expect(inserted(fake)).toMatchObject([{ unit: "cm", center: [40, 20] }]);
  });

  it("T-SKETCHUI-24 says nothing of what is as it should be", async () => {
    const opened = await open();
    opened.fake.dxf.file = { ...COVER_FILE, unit: "in", joined: 0, left_out: [] };
    await submit(BUTTON);
    expect([unit(), ...lines()]).toEqual(["in", "1016 × 508\u00a0mm"]);
  });

  it("T-SKETCHUI-24 takes the unit that was chosen last, however long the answers take", async () => {
    const { fake, canvas } = await withFile();
    const answerNext = holdBack(fake, "dxf_read", ({ path, unit }) =>
      fake.dxf.read(path as string, unit as FlatFileUnit),
    );
    fill("File unit", "Metres");
    fill("File unit", "Inches");
    await answerNext();
    expect([unit(), lines()[0]], "the first answer is not wanted any more").toEqual(["in", "40 × 20\u00a0mm"]);
    await answerNext();
    expect([unit(), lines()[0]]).toEqual(["in", "1016 × 508\u00a0mm"]);

    fill("File unit", "Feet");
    await clickAt(canvas, 40, 20);
    expect(inserted(fake), "also before it is shown").toMatchObject([{ unit: "ft" }]);
    await answerNext();
    expect(box()).toBeNull();
  });

  it("T-SKETCHUI-24 can stay where the file has it", async () => {
    const { fake, canvas } = await withFile();
    const before = shapes(canvas);
    await submit("Use the file's position");
    expect(inserted(fake)).toEqual([{ path, unit: "mm", center: null, construction: false }]);
    expect([shapes(canvas), box()]).toEqual([before + 5, null]);
  });

  it("T-SKETCHUI-24 sticks to points, and can be made of construction lines", async () => {
    const { fake, canvas } = await withFile();
    press("Construction");
    await moveTo(canvas, 80.3, 49.8);
    expect(canvas.querySelectorAll("path.sk-proposed.sk-helping, circle.sk-snap")).toHaveLength(2);
    await clickAt(canvas, 80.3, 49.8);
    expect(inserted(fake)).toMatchObject([{ center: [80, 50], construction: true }]);
    expect(canvas.querySelectorAll("path.sk-construction")).toHaveLength(5);
  });

  it("T-SKETCHUI-24 is inserted once by a double click", async () => {
    const { fake, canvas } = await withFile();
    const at = { button: 0, ...onScreen(40, 20) };
    for (const detail of [1, 2]) {
      fireEvent.pointerDown(canvas, { ...at, detail });
      fireEvent.pointerUp(canvas, { ...at, detail });
    }
    await settle();
    expect(inserted(fake)).toHaveLength(1);
  });

  it("T-SKETCHUI-24 changes nothing when the window for files or the tool is closed", async () => {
    const { fake, canvas } = await open();
    await submit(BUTTON);
    expect([fake.count("dxf_pick"), box(), isChosen()]).toEqual([1, null, false]);

    fake.dxf.file = COVER_FILE;
    await submit(BUTTON);
    fireEvent.keyDown(document.body, { key: "Escape" });
    expect([box(), isChosen()]).toEqual([null, false]);
    await clickAt(canvas, 40, 20);
    expect(inserted(fake)).toEqual([]);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("T-SKETCHUI-24 says why a file cannot be read", async () => {
    const { fake } = await open();
    const message = "this file cannot be read as DXF: it is a DWG file. Save it again as DXF";
    fake.refuse("dxf_pick", { code: "IMPORT_FAILED", message });
    await submit(BUTTON);
    expect(screen.getByRole("alert").textContent).toBe(
      "This file cannot be read as DXF: it is a DWG file. Save it again as DXF.",
    );
    expect([box(), isChosen()]).toEqual([null, false]);
  });

  it("T-SKETCHUI-24 is put away when it cannot be read a second time", async () => {
    const { fake } = await withFile();
    fake.refuse("dxf_read", { code: "NOT_FOUND", message: "the file is gone" });
    fill("File unit", "Inches");
    await settle();
    expect(screen.getByRole("alert").textContent).toBe("The file is gone.");
    expect([box(), isChosen()]).toEqual([null, false]);
  });

  it("T-SKETCHUI-24 is still there to be put elsewhere after a refusal", async () => {
    const { fake, canvas } = await withFile();
    fake.refuse("dxf_insert", { code: "IMPORT_FAILED", message: "the drawing would reach too far" });
    await clickAt(canvas, 40, 20);
    expect(screen.getByRole("alert").textContent).toBe("The drawing would reach too far.");
    expect([box() !== null, isChosen(), unit()]).toEqual([true, true, "mm"]);

    fake.off("dxf_insert");
    await clickAt(canvas, 20, 20);
    expect(inserted(fake).map(({ center }) => center)).toEqual([[40, 20], [20, 20]]);
    expect([box(), screen.queryByRole("alert")]).toEqual([null, null]);
  });

  it("T-SKETCHUI-24 draws thousands of holes in no more pieces than one can see", () => {
    const perPixel = 0.1;
    const pieces = [0.5, 5, 500].map((radius) => {
      const [first, second, ...others] = round([3, 4], radius, 0, 2 * Math.PI, perPixel);
      const aside = radius - distance2([3, 4], middle2(first!, second!));
      expect(aside / perPixel).toBeLessThan(0.1);
      return others.length + 1;
    });
    expect(pieces).toEqual([16, 50, 497]);
  });
});
