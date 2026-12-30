import { fireEvent, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import { fill, press, submit, tick } from "../../../test/support/form";
import { settle } from "../../../test/support/open";
import { openSheet, sizeWindow } from "../../../test/support/sheet";
import { id, IDS } from "../../dev/sample";
import type { Drawing, DrawingSheet, DrawingView, Project, RenderedView } from "../../shared/contract";
import { backend } from "../../shared/ipc/backend";
import { selectedItem } from "./editor";

beforeEach(sizeWindow);

const ASSEMBLY = { type: "assembly", id: IDS.assembly } as const;
const NUMBERED = "Part numbers in circles";
const LISTED = "Parts list above the title block";
/** The view "Top" has its centre there. */
const [CENTRE_X, CENTRE_Y] = [100, 130];

type Sheet = Awaited<ReturnType<typeof openSheet>>;

/** Lets "Top" show the assembly. "Top, right" comes from it. */
const showAssembly =
  (part_numbers?: DrawingView["part_numbers"]) =>
  (drawing: Drawing): void => {
    drawing.views[0] = { ...drawing.views[0]!, kind: { type: "base", model: ASSEMBLY, direction: "top" }, part_numbers };
    drawing.dimensions = [];
  };

const isTicked = (label: string) => screen.getByLabelText<HTMLInputElement>(label).checked;
const numbersIn = ({ container }: Sheet) =>
  [...container.querySelectorAll("[data-part-number]")].map((shown) => shown.getAttribute("aria-label"));
const circleOf = ({ find }: Sheet, instance: string) => find(`[data-part-number="${instance}"]`);
const middleOf = (sheet: Sheet, instance: string) => {
  const circle = circleOf(sheet, instance).querySelector(".dw-number-circle")!;
  return [Number(circle.getAttribute("cx")), Number(circle.getAttribute("cy"))];
};
const attention = () => screen.queryByRole("region", { name: /^Needs attention/ })?.querySelectorAll("li");
const named = () => [...(attention() ?? [])].map(({ textContent }) => textContent);

/** The view that the last change edits. */
function lastSent({ sent }: Sheet): DrawingView {
  const command = sent().at(-1)?.[0];
  if (command?.type !== "edit_view") throw new Error("No view was changed.");
  return command.view;
}

/** Draws the sheet again with something else in it than the played backend gives. */
async function redraw({ fake }: Sheet, change: (sheet: DrawingSheet["sheet"]) => void): Promise<void> {
  const { revision, sheet } = (await backend.query.drawing(IDS.drawing)) as DrawingSheet;
  change(sheet);
  fake.on("drawing_render", () => ({ revision: revision + 1, sheet }));
  fake.change("agent", [{ type: "rename_project", name: "New" }]);
  await settle();
  await settle();
}

const numbersOf = ({ outcome }: RenderedView) => {
  if (outcome.type !== "drawn" || !outcome.part_numbers) throw new Error("The view has no numbers.");
  return outcome.part_numbers;
};

describe("T-DRAWUI-12 part numbers", () => {
  it("T-DRAWUI-12 are switched on for a view of an assembly, with the numbers of the bill of materials", async () => {
    const sheet = await openSheet(showAssembly());
    press("Top");
    expect(isTicked(NUMBERED)).toBe(false);
    tick(NUMBERED);
    await submit("Apply");
    expect(lastSent(sheet)).toMatchObject({ id: IDS.topView, part_numbers: {} });
    expect(numbersIn(sheet)).toEqual(["Part number 1: Bracket plate", "Part number 2: Pin block"]);
    const pin = circleOf(sheet, IDS.pinInstance);
    expect([pin.querySelector("title")!.textContent, pin.querySelector("text")!.textContent]).toEqual(["Pin block", "2"]);
    expect([pin.querySelectorAll(".dw-dimension-lines").length, pin.querySelectorAll(".dw-arrows").length]).toEqual([1, 1]);
    tick(NUMBERED);
    await submit("Apply");
    expect(JSON.stringify(lastSent(sheet))).not.toContain("part_numbers");
    expect(numbersIn(sheet)).toEqual([]);
  });

  it("T-DRAWUI-12 can stand in a view that comes from the one of the assembly, and not in one of a part", async () => {
    const sheet = await openSheet((drawing) => {
      showAssembly()(drawing);
      drawing.views.push({
        id: id(970),
        name: "Pin",
        position: [250, 60],
        kind: { type: "base", model: { type: "part", id: IDS.pin }, direction: "top" },
      });
      const kind = { type: "projected", parent: id(970), side: "right" } as const;
      drawing.views.push({ id: id(971), name: "Pin, right", position: [280, 60], kind });
    });
    press("Pin");
    expect(screen.queryByLabelText(NUMBERED)).toBeNull();
    press("Pin, right");
    expect(screen.queryByLabelText(NUMBERED)).toBeNull();
    press("Top, right");
    tick(NUMBERED);
    await submit("Apply");
    expect(lastSent(sheet)).toMatchObject({ id: IDS.frontView, part_numbers: {} });
  });

  it("T-DRAWUI-12 are dragged, stay there, and can be given back", async () => {
    const sheet = await openSheet(showAssembly({}));
    const before = middleOf(sheet, IDS.bracketInstance);
    const [x, y] = middleOf(sheet, IDS.pinInstance) as [number, number];
    const spot = () => circleOf(sheet, IDS.pinInstance).querySelector(".dw-arrows")!;
    const pointsAt = () => [spot().getAttribute("cx"), spot().getAttribute("cy")];
    const target = pointsAt();
    sheet.down([x, y], circleOf(sheet, IDS.pinInstance));
    sheet.move([x + 40, y - 20], circleOf(sheet, IDS.pinInstance));
    expect([middleOf(sheet, IDS.pinInstance), pointsAt()]).toEqual([[x + 40, y - 20], target]);
    await sheet.up([x + 40, y - 20], circleOf(sheet, IDS.pinInstance));
    expect(sheet.sent()).toHaveLength(1);
    expect(lastSent(sheet).part_numbers).toEqual({ [IDS.pinInstance]: [x + 40 - CENTRE_X, y - 20 - CENTRE_Y] });
    expect([middleOf(sheet, IDS.pinInstance), middleOf(sheet, IDS.bracketInstance)]).toEqual([[x + 40, y - 20], before]);

    const panel = screen.getByRole("region", { name: "Part number" });
    expect(panel.textContent).toContain("2: Pin block");
    await submit("Find a place for it");
    expect(lastSent(sheet).part_numbers).toEqual({});
    expect(middleOf(sheet, IDS.pinInstance)).toEqual([x, y]);
    expect(screen.queryByRole("button", { name: "Find a place for it" })).toBeNull();
  });

  it("T-DRAWUI-12 are dragged and given back one by one", async () => {
    const [first, second] = [IDS.bracketInstance, IDS.pinInstance];
    const sheet = await openSheet(showAssembly({ [first]: [-60, 50] }));
    const [x, y] = middleOf(sheet, second) as [number, number];
    await sheet.drag([x, y], [x + 10, y + 5], circleOf(sheet, second));
    const moved = [x + 10 - CENTRE_X, y + 5 - CENTRE_Y];
    expect(lastSent(sheet).part_numbers).toEqual({ [first]: [-60, 50], [second]: moved });
    await sheet.clickAt(0, 0, circleOf(sheet, first));
    await submit("Find a place for it");
    expect(lastSent(sheet).part_numbers).toEqual({ [second]: moved });
  });

  it("T-DRAWUI-12 cannot be deleted one by one", async () => {
    const sheet = await openSheet(showAssembly({}));
    await sheet.clickAt(0, 0, circleOf(sheet, IDS.pinInstance));
    expect(selectedItem()).toEqual({ type: "part_number", id: IDS.pinInstance, view: IDS.topView });
    expect(circleOf(sheet, IDS.pinInstance).classList).toContain("dw-selected");
    fireEvent.keyDown(window, { key: "Delete" });
    await settle();
    expect([sheet.sent(), numbersIn(sheet).length]).toEqual([[], 2]);
    expect(screen.getByRole("region", { name: "Part number" })).toBeDefined();
  });

  it("T-DRAWUI-12 of one instance are selected and dragged in one view only", async () => {
    const sheet = await openSheet((drawing) => {
      showAssembly({})(drawing);
      drawing.views[1]!.part_numbers = {};
    });
    const [top, right] = [...sheet.container.querySelectorAll(`[data-part-number="${IDS.pinInstance}"]`)];
    const isSelected = () => [top, right].map((shown) => shown!.classList.contains("dw-selected"));
    await sheet.drag([200, 170], [210, 180], right);
    expect(isSelected()).toEqual([false, true]);
    expect(lastSent(sheet).id).toBe(IDS.frontView);
    await sheet.clickAt(0, 0, top);
    expect(isSelected()).toEqual([true, false]);
  });

  it("T-DRAWUI-12 are gone with the assembly, and lose their places with another one", async () => {
    const [FIRST, SECOND] = ["Bracket with pin (assembly)", "Another one (assembly)"];
    const sheet = await openSheet((drawing, project: Project) => {
      showAssembly({ [IDS.pinInstance]: [10, 60] })(drawing);
      project.assemblies.push({ ...project.assemblies[0]!, id: id(900), name: "Another one" });
    });
    press("Top");
    fill("Model", "Pin block");
    expect(screen.queryByLabelText(NUMBERED)).toBeNull();
    fill("Model", FIRST);
    expect(isTicked(NUMBERED)).toBe(false);
    tick(NUMBERED);
    fill("Name", "Main view");
    await submit("Apply");
    expect(lastSent(sheet)).toMatchObject({ name: "Main view", part_numbers: { [IDS.pinInstance]: [10, 60] } });
    fill("Model", SECOND);
    expect(isTicked(NUMBERED)).toBe(true);
    await submit("Apply");
    expect(lastSent(sheet).part_numbers).toEqual({});
  });

  it("T-DRAWUI-12 that an agent moves stay there when the form of their view is applied", async () => {
    const sheet = await openSheet(showAssembly({}));
    press("Top");
    const { views } = sheet.fake.project.drawings[0]!;
    const view = { ...views[0]!, part_numbers: { [IDS.pinInstance]: [10, 60] as [number, number] } };
    sheet.fake.change("agent", [{ type: "edit_view", drawing: IDS.drawing, view }]);
    await settle();
    fill("Name", "Main view");
    await submit("Apply");
    expect(lastSent(sheet)).toMatchObject({ name: "Main view", part_numbers: { [IDS.pinInstance]: [10, 60] } });
  });

  it("T-DRAWUI-12 are above the name of their view", async () => {
    const heightOf = ({ find }: Sheet) =>
      Number(/ ([\d.]+)\)/.exec(find(`[data-view="${IDS.topView}"] .dw-caption`).getAttribute("transform")!)![1]);
    const sheet = await openSheet(showAssembly({ [IDS.pinInstance]: [0, -60] }));
    // The circle ends at 130 - 60 - 4.5 = 65.5, the gap has 5 and the letters 3.5.
    expect(heightOf(sheet)).toBeCloseTo(57);
  });
});

describe("T-DRAWUI-12 the parts list", () => {
  it("T-DRAWUI-12 is offered as soon as a view shows an assembly", async () => {
    await openSheet();
    expect(screen.queryByLabelText(LISTED)).toBeNull();
  });

  it("T-DRAWUI-12 stands above the title block with the numbers in the circles", async () => {
    const sheet = await openSheet(showAssembly());
    const cells = () => [...sheet.container.querySelectorAll(".dw-parts-list text")].map(({ textContent }) => textContent);
    expect([isTicked(LISTED), cells()]).toEqual([false, []]);
    tick(LISTED);
    await settle();
    expect(sheet.sent()).toEqual([[{ type: "set_parts_list", drawing: IDS.drawing, shown: true }]]);
    expect([isTicked(LISTED), cells()]).toEqual([
      true,
      ["No.", "Qty", "Name", "Material", "1", "1", "Bracket plate", "", "2", "1", "Pin block", ""],
    ]);
    tick(LISTED);
    await settle();
    expect([sheet.sent().at(-1), cells()]).toEqual([
      [{ type: "set_parts_list", drawing: IDS.drawing, shown: false }],
      [],
    ]);
  });

  it("T-DRAWUI-12 shrinks and cuts a long name like the exports", async () => {
    const sheet = await openSheet((drawing, project) => {
      showAssembly()(drawing);
      drawing.parts_list = true;
      project.parts[1]!.name = "Very long name ".repeat(8).trim();
    });
    const name = [...sheet.container.querySelectorAll(".dw-parts-list text")].find(({ textContent }) =>
      textContent?.startsWith("Very"),
    )!;
    expect(name.textContent).toMatch(/^(Very long name )+.*…$/);
    // The cell is 90 wide and 5.5 high, with a margin of 0.3 of that on both sides.
    expect(Number(name.getAttribute("textLength"))).toBeLessThanOrEqual(90 - 2 * 0.3 * 5.5);
  });

  it("T-DRAWUI-12 can be switched off when no assembly is left", async () => {
    const sheet = await openSheet((drawing) => {
      drawing.parts_list = true;
      drawing.dimensions = [];
    });
    expect(named()).toEqual(["Parts list: no view shows an assembly"]);
    tick(LISTED);
    await settle();
    expect(sheet.sent()).toEqual([[{ type: "set_parts_list", drawing: IDS.drawing, shown: false }]]);
    expect([named(), screen.queryByLabelText(LISTED)]).toEqual([[], null]);
  });
});

describe("T-DRAWUI-12 parts that are left out", () => {
  const numbered = (drawing: Drawing) => {
    showAssembly({})(drawing);
    drawing.views[1]!.part_numbers = {};
    drawing.parts_list = true;
  };

  it("T-DRAWUI-12 are named unless another view has their number", async () => {
    const sheet = await openSheet(numbered);
    expect(named()).toEqual([]);
    await redraw(sheet, ({ views: [top, right], parts_list }) => {
      const [first, second] = [numbersOf(top!), numbersOf(right!)];
      first.numbers.pop();
      first.left_out = ["Pin block", "Screw", "Nut", "Washer", "Battery"];
      second.left_out = ["Screw"];
      parts_list!.left_out = ["Battery", "Cable"];
    });
    expect(named()).toEqual([
      "No part number in Top for Screw, Nut and 2 more",
      "No part number in Top, right for Screw",
      "No room in the parts list for Battery and Cable",
    ]);
    press("No part number in Top for Screw, Nut and 2 more");
    expect(selectedItem()).toEqual({ type: "view", id: IDS.topView });
  });

  it("T-DRAWUI-12 say why a view has no numbers at all", async () => {
    const sheet = await openSheet(numbered);
    await redraw(sheet, ({ views: [top] }) => {
      const numbers = numbersOf(top!);
      [numbers.numbers, numbers.problem] = [[], "the parts of this view are not known yet"];
    });
    expect(named()).toEqual(["Part numbers in Top: the parts of this view are not known yet"]);
  });
});
