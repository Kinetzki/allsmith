import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { onScreen } from "../../../test/support/fakeRenderer";
import { fill, press } from "../../../test/support/form";
import { settle } from "../../../test/support/open";
import { clickAt, open as openSketch, sent } from "../../../test/support/sketch";
import { id } from "../../dev/sample";
import type { Project, SketchConstraint, SketchGeometry } from "../../shared/contract";

const [CIRCLE, ARC, SIZE] = [id(301), id(305), id(310)];
const HALF = Math.SQRT1_2;

/** Sketch 1 with a circle of 8 mm radius around (30, 20) and a quarter of one of 10 mm around (60, 25). */
const open = (...constraints: SketchConstraint[]) =>
  openSketch(({ parts: [bracket] }: Project) => {
    const kind = bracket?.features[0]?.kind;
    if (kind?.type !== "sketch") throw new Error("The first step is no sketch.");
    const point = (x: number, y: number): SketchGeometry => ({ type: "point", at: [x, y] });
    const shapes: [string, SketchGeometry][] = [
      [id(300), point(30, 20)],
      [CIRCLE, { type: "circle", center: id(300), radius: 8 }],
      [id(302), point(60, 25)],
      [id(303), point(70, 25)],
      [id(304), point(60, 35)],
      [ARC, { type: "arc", center: id(302), start: id(303), end: id(304) }],
    ];
    kind.sketch.entities.push(...shapes.map(([id, geometry]) => ({ id, construction: false, geometry })));
    kind.sketch.constraints.push(...constraints);
  });

const field = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Length" });
const clickCircle = (canvas: HTMLElement) => clickAt(canvas, 30, 28);
const clickArc = (canvas: HTMLElement) => clickAt(canvas, 60 + 10 * HALF, 25 + 10 * HALF);

async function enter(text: string): Promise<void> {
  fireEvent.change(field(), { target: { value: text } });
  fireEvent.submit(field());
  await settle();
}

const added = (name: string, type: "diameter" | "radius", curve: string, value: number) => ({
  type: "add_constraint",
  constraint: { id: name, rule: { type, curve, value } },
});

describe("T-SKETCHUI-25 diameters and radii", () => {
  it("T-SKETCHUI-25 measures a circle across and an arc from its centre", async () => {
    const { fake, canvas } = await open();
    await clickCircle(canvas);
    press("Dimension");
    expect(field().value).toBe("16");
    await enter("20");
    await clickArc(canvas);
    press("Dimension");
    expect(field().value).toBe("10");
    await enter("12");
    expect(sent(fake)).toEqual([[added("#1", "diameter", CIRCLE, 20)], [added("#2", "radius", ARC, 12)]]);

    const beginsAt = (dimension: string, x: number, y: number) => {
      const line = screen.getByRole("button", { name: dimension }).querySelector("line");
      const { clientX, clientY } = onScreen(x, y);
      expect(Number(line?.getAttribute("x1"))).toBeCloseTo(clientX);
      expect(Number(line?.getAttribute("y1"))).toBeCloseTo(clientY);
    };
    beginsAt("Diameter ⌀20", 30 - 8 * HALF, 20 - 8 * HALF);
    beginsAt("Radius R12", 60, 25);
  });

  it("T-SKETCHUI-25 changes a new dimension into the other, and keeps what was typed", async () => {
    const { fake, canvas } = await open();
    await clickCircle(canvas);
    press("Dimension");
    fill("Measured", "Radius");
    expect(field().value).toBe("8");
    await enter("9");
    await clickArc(canvas);
    press("Dimension");
    fill("Length", "3/4 in");
    fill("Measured", "Diameter");
    expect(field().value).toBe("3/4 in");
    fireEvent.submit(field());
    await settle();
    expect(sent(fake)).toEqual([[added("#1", "radius", CIRCLE, 9)], [added("#2", "diameter", ARC, 19.05)]]);
  });

  it("T-SKETCHUI-25 changes a dimension that is there in one step", async () => {
    const { fake } = await open({ id: SIZE, rule: { type: "diameter", curve: CIRCLE, value: 16 } });
    const reopen = (name: string) => fireEvent.doubleClick(screen.getByRole("button", { name }));
    reopen("Diameter ⌀16");
    fill("Measured", "Radius");
    fill("Measured", "Diameter");
    fireEvent.submit(field());
    await settle();
    expect(sent(fake)).toEqual([]);
    reopen("Diameter ⌀16");
    fill("Measured", "Radius");
    expect(field().value).toBe("8");
    fireEvent.submit(field());
    await settle();
    expect(sent(fake)).toEqual([[{ type: "remove_constraint", constraint: SIZE }, added("#1", "radius", CIRCLE, 8)]]);
    expect(screen.queryByRole("button", { name: /^Diameter/ })).toBeNull();
    expect(screen.getByRole("button", { name: "Radius R8" })).toBeDefined();
  });

  it("T-SKETCHUI-25 leaves a dimension that follows a formula what it is", async () => {
    const constraint = { id: SIZE, rule: { type: "diameter", curve: CIRCLE, value: 16 }, formula: "8 + 8" } as const;
    await open(constraint);
    fireEvent.doubleClick(screen.getByRole("button", { name: "Diameter ⌀16" }));
    expect(field().value).toBe("= 8 + 8");
    expect(screen.queryByLabelText("Measured")).toBeNull();
  });
});
