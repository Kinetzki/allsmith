import { screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import { drag, percentIn, sliderOf } from "../../../test/support/exploded";
import { fill, press, submit } from "../../../test/support/form";
import { settle } from "../../../test/support/open";
import { openSheet, sizeWindow } from "../../../test/support/sheet";
import { id, IDS } from "../../dev/sample";
import type { Drawing, Instance, Project } from "../../shared/contract";

beforeEach(sizeWindow);

const ASSEMBLY = { type: "assembly", id: IDS.assembly } as const;
const [FIRST, SECOND] = ["Bracket with pin (assembly)", "Another one (assembly)"];

function addSecond(_: Drawing, { assemblies }: Project): void {
  assemblies.push({ ...assemblies[0]!, id: id(900), name: "Another one" });
}

/** Lets "Top" show the assembly. "Top, right" comes from it. */
const showAssembly = (exploded?: number) => (drawing: Drawing) => {
  drawing.views[0]!.kind = { type: "base", model: ASSEMBLY, direction: "top", exploded };
  drawing.dimensions = [];
};

const canApply = () => !screen.getByRole<HTMLButtonElement>("button", { name: "Apply" }).disabled;

describe("T-DRAWUI-03 how far a view pulls an assembly apart", () => {
  it("T-DRAWUI-03 goes along with a new view", async () => {
    const { clickAt, sent } = await openSheet();
    press("Base view");
    fill("Model", FIRST);
    drag(40);
    await clickAt(240, 60);
    expect(sent()).toMatchObject([
      [{ type: "add_view", view: { kind: { type: "base", model: ASSEMBLY, direction: "front", exploded: 0.4 } } }],
    ]);
  });

  it("T-DRAWUI-03 is 0 and not even mentioned while nobody touches it", async () => {
    const { clickAt, sent } = await openSheet();
    press("Base view");
    await clickAt(240, 60);
    press("Base view");
    fill("Model", FIRST);
    expect(percentIn()).toBe("0");
    await clickAt(240, 120);
    expect(sent()).toMatchObject([IDS.bracket, IDS.assembly].map((id) => [{ view: { kind: { model: { id } } } }]));
    expect(JSON.stringify(sent())).not.toContain("exploded");
  });

  it("T-DRAWUI-03 changes with Apply in the details of a view", async () => {
    const { sent } = await openSheet(showAssembly(0.4));
    press("Top");
    expect([percentIn(), canApply()]).toEqual(["40", false]);
    drag(75);
    expect([sent(), canApply()]).toEqual([[], true]);
    await submit("Apply");
    expect(sent().at(-1)).toMatchObject([{ type: "edit_view", view: { id: IDS.topView, kind: { exploded: 0.75 } } }]);
    expect([percentIn(), canApply()]).toEqual(["75", false]);

    drag(0);
    await submit("Apply");
    expect(JSON.stringify(sent().at(-1))).not.toContain("exploded");
    drag(30);
    drag(0);
    expect(canApply()).toBe(false);
  });

  it("T-DRAWUI-03 stays in the form when the change is refused, which says why", async () => {
    const { fake } = await openSheet(showAssembly(0.4));
    fake.refuse("change_apply", { code: "INVALID_ARGS", message: "view.kind.exploded must be between 0 and 1" });
    press("Top");
    drag(75);
    await submit("Apply");
    expect(screen.getByRole("alert").textContent).toBe("view.kind.exploded must be between 0 and 1.");
    expect(percentIn()).toBe("75");
  });
});

describe("T-DRAWUI-04 the slider belongs to assemblies", () => {
  it("T-DRAWUI-04 begins at 0 for each model of a new view", async () => {
    await openSheet(addSecond);
    press("Base view");
    expect(sliderOf()).toBeNull();
    fill("Model", FIRST);
    drag(60);
    fill("Model", SECOND);
    expect(percentIn()).toBe("0");
    drag(30);
    fill("Model", "Pin block");
    expect(sliderOf()).toBeNull();
    fill("Model", FIRST);
    expect(percentIn()).toBe("0");
  });

  it("T-DRAWUI-04 begins at 0 for each model in the details of a view", async () => {
    const { sent } = await openSheet((drawing, project) => {
      showAssembly(0.4)(drawing);
      addSecond(drawing, project);
    });
    press("Top");
    fill("Model", SECOND);
    expect(percentIn()).toBe("0");
    drag(20);
    fill("Model", "Pin block");
    expect(sliderOf()).toBeNull();
    await submit("Apply");
    expect(sent()).toMatchObject([[{ type: "edit_view", view: { kind: { model: { type: "part", id: IDS.pin } } } }]]);
    expect(JSON.stringify(sent())).not.toContain("exploded");
  });
});

describe("T-DRAWUI-05 edges in an exploded view", () => {
  const PIN_EDGE = `${IDS.pinBody}/top/1`;
  const EMPTY: Instance = {
    id: id(902),
    name: "Empty",
    part: id(901),
    grounded: false,
    placement: { translation: [0, 0, 0], rotation: [0, 0, 0, 1] },
  };

  async function openWithTool(exploded?: number) {
    const opened = await openSheet((drawing, { parts, assemblies }) => {
      showAssembly(exploded)(drawing);
      parts.push({ id: id(901), name: "Empty", features: [] });
      assemblies[0]!.instances.push(EMPTY);
    });
    press("Dimension");
    await settle();
    const pathsIn = (place: Element | undefined, selector: string) =>
      [...(place?.querySelectorAll(selector) ?? [])].map((path) => path.getAttribute("d") ?? "");
    const groups = [...opened.container.querySelectorAll(".dw-edges")];
    const views = [IDS.topView, IDS.frontView].map((view, index) => ({
      drawn: pathsIn(opened.find(`[data-view="${view}"]`), ".dw-visible, .dw-hidden").join(""),
      edges: pathsIn(groups[index], "[data-edge]"),
      pin: groups[index]?.querySelector(`[data-edge="${PIN_EDGE}"]`),
    }));
    return { ...opened, views };
  }

  it.each([
    [undefined, "M221 "],
    [1, "M236 "],
  ])("T-DRAWUI-05 lie on the drawn lines, exploded to %s", async (exploded, start) => {
    const { views } = await openWithTool(exploded);
    for (const { drawn, edges } of views) {
      expect(edges.length).toBe(drawn.split("M").length - 1);
      for (const edge of edges) expect(drawn).toContain(edge);
    }
    expect(views[1]?.pin?.getAttribute("d")).toContain(start);
  });

  it("T-DRAWUI-05 are measured where they are drawn, but not from one part to another", async () => {
    const { views, clickAt, find, sent } = await openWithTool(1);
    const [, beside] = views;
    await clickAt(236, 140, beside!.pin!);
    await clickAt(250, 140);
    const pin = { instance: IDS.pinInstance, shape: { kind: "edge", name: PIN_EDGE } };
    expect(sent()).toMatchObject([
      [{ type: "add_dimension", dimension: { view: IDS.frontView, kind: { type: "linear", a: pin, b: null } } }],
    ]);

    const ofBracket = find(`.dw-edges [data-edge="${IDS.plate}/top/1"]`);
    await clickAt(140, 130, ofBracket);
    await clickAt(107, 130, find(`.dw-edges [data-edge="${PIN_EDGE}"]`));
    await clickAt(150, 170);
    press("Select");
    expect(screen.getByRole("region", { name: "Needs attention (1)" }).textContent).toContain(
      "Dimension in Top: this view shows the parts pulled apart",
    );
  });
});
