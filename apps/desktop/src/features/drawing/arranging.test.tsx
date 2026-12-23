import { fireEvent, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import { fill, press, submit } from "../../../test/support/form";
import { settle } from "../../../test/support/open";
import { openSheet, sizeWindow } from "../../../test/support/sheet";
import { id, IDS } from "../../dev/sample";
import type { Drawing } from "../../shared/contract";

beforeEach(sizeWindow);

const [TOP_VIEW, SIDE_VIEW] = [`[data-view="${IDS.topView}"]`, `[data-view="${IDS.frontView}"]`];
const isPressed = (name: string) => screen.getByRole("button", { name }).getAttribute("aria-pressed") === "true";

/** The top view was moved up after the view beside it was placed. That one is drawn at its height, 130. */
const afterMovingTheParent = (drawing: Drawing) => {
  drawing.views[1]!.position = [200, 60];
};

describe("T-DRAWUI-01 views in line with their parent", () => {
  it("T-DRAWUI-01 drags a view from where it is drawn", async () => {
    const { down, move, up, find, sent } = await openSheet(afterMovingTheParent);
    down([200, 130]);
    move([210, 135]);
    expect(find(SIDE_VIEW).getAttribute("transform")).toBe("translate(10 0)");
    await up([210, 135]);
    expect(sent()).toMatchObject([[{ type: "edit_view", view: { id: IDS.frontView, position: [210, 130] } }]]);
  });

  it("T-DRAWUI-01 takes along the views that are projected from a dragged one", async () => {
    const { fake, down, move, up, find, sent } = await openSheet((drawing) => {
      const [top, side] = drawing.views;
      drawing.views.push(
        { ...side!, id: id(141), position: [260, 130], kind: { type: "projected", parent: side!.id, side: "right" } },
        {
          ...side!,
          id: id(142),
          position: [200, 40],
          kind: { type: "section", parent: top!.id, origin: [0, 5, 0], normal: [0, -1, 0] },
        },
      );
    });
    const shifts = () =>
      [TOP_VIEW, SIDE_VIEW, `[data-view="${id(141)}"]`, `[data-view="${id(142)}"]`].map((view) => find(view).getAttribute("transform"));
    down([100, 130]);
    move([90, 135]);
    expect(shifts()).toEqual([...Array<string>(3).fill("translate(-10 5)"), "translate(0 0)"]);
    await up([90, 135]);
    expect(sent()).toMatchObject([[{ type: "edit_view", view: { id: IDS.topView, position: [90, 135] } }]]);
    await settle();
    expect(shifts()).toEqual(Array<string>(4).fill("translate(0 0)"));
    expect(fake.project.drawings[0]!.views.map(({ position }) => position)).toEqual([[90, 135], [190, 135], [250, 135], [200, 40]]);
  });

  it("T-DRAWUI-01 places a view beside where its parent is drawn", async () => {
    const { clickAt, sent } = await openSheet(afterMovingTheParent);
    press("Projected");
    fill("From view", "Top, right");
    await clickAt(250, 120);
    press("Projected");
    fill("From view", "Top, right");
    press("Below");
    await settle();
    press("Section");
    fill("From view", "Top, right");
    fill("Position", "5");
    press("Place beside the view");
    await settle();
    expect(sent().flat()).toMatchObject([
      { view: { position: [250, 130], kind: { side: "right" } } },
      { view: { position: [200, 40], kind: { side: "below" } } },
      { view: { position: [110, 130], kind: { type: "section" } } },
    ]);
  });

  it("T-DRAWUI-01 stops a dragged view at its parent", async () => {
    const { drag, sent } = await openSheet();
    await drag([200, 130], [40, 130]);
    expect(sent()).toMatchObject([[{ type: "edit_view", view: { position: [100, 130] } }]]);
  });

  it("T-DRAWUI-01 moves a view to the side that is chosen for it", async () => {
    const { clickAt, sent } = await openSheet();
    await clickAt(200, 130);
    fill("Side", "Above");
    fill("Name", "Rear");
    await submit("Apply");
    fill("Name", "Rear view");
    await submit("Apply");
    expect(sent().flat()).toMatchObject([
      { type: "edit_view", view: { name: "Rear", position: [100, 220], kind: { side: "above" } } },
      { type: "edit_view", view: { name: "Rear view", position: [100, 220], kind: { side: "above" } } },
    ]);
  });
});

describe("T-DRAWUI-01 one change for one action", () => {
  it.each([
    ["the sheet", 0],
    ["the panel", 1],
  ])("T-DRAWUI-01 adds a view once when %s is clicked twice", async (_, viaPanel) => {
    const { down, up, sent } = await openSheet();
    press("Base view");
    for (let click = 0; click < 2; click += 1) {
      if (viaPanel) press("Place in the middle");
      else down([240, 60]);
    }
    await up([240, 60]);
    expect(sent()).toHaveLength(1);
    expect(isPressed("Select")).toBe(true);
  });

  it.each([
    ["the sheet", 0],
    ["the panel", 1],
  ])("T-DRAWUI-01 adds a dimension once when %s is clicked twice", async (_, viaPanel) => {
    const { clickAt, down, up, find, sent } = await openSheet();
    press("Dimension");
    await settle();
    await clickAt(0, 0, find(`[data-edge="${IDS.plate}/top/2"]`));
    for (let click = 0; click < 2; click += 1) {
      if (viaPanel) press("Place above the view");
      else down([105, 190]);
    }
    await up([105, 190]);
    expect(sent()).toHaveLength(1);
    expect(isPressed("Dimension")).toBe(true);
  });

  it("T-DRAWUI-01 keeps a tool that was chosen while the last view was added", async () => {
    const { down, up, sent } = await openSheet();
    press("Base view");
    down([240, 60]);
    press("Dimension");
    await up([240, 60]);
    expect(sent()).toHaveLength(1);
    expect(isPressed("Dimension")).toBe(true);
  });

  it("T-DRAWUI-01 deletes once while the key is held down", async () => {
    const { clickAt, sent } = await openSheet();
    await clickAt(200, 130);
    for (let repeat = 0; repeat < 3; repeat += 1) fireEvent.keyDown(window, { key: "Delete" });
    await settle();
    await settle();
    expect(sent()).toHaveLength(1);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("T-DRAWUI-01 applies a form once when its button is clicked twice", async () => {
    const { clickAt, sent } = await openSheet();
    await clickAt(200, 130);
    fill("Name", "Rear");
    press("Apply");
    press("Apply");
    await settle();
    expect(sent()).toHaveLength(1);
  });

  it("T-DRAWUI-01 leaves the undo steps alone when a drag changes nothing", async () => {
    const { down, move, up, drag, find, sent } = await openSheet();
    await drag([200, 130], [200, 170]);
    down([100, 130]);
    move([120, 130]);
    move([100, 130]);
    await up([100, 130]);
    expect(sent()).toEqual([]);
    expect(find(SIDE_VIEW).getAttribute("transform")).toBe("translate(0 0)");
  });
});

describe("T-DRAWUI-01 the settings of a view", () => {
  const field = () => screen.getByLabelText<HTMLInputElement>("Name");
  const changeByAgent = async (fake: Awaited<ReturnType<typeof openSheet>>["fake"], change: object) => {
    const view = fake.project.drawings[0]!.views[1]!;
    fake.change("agent", [{ type: "edit_view", drawing: IDS.drawing, view: { ...view, ...change } }]);
    await settle();
    await settle();
  };

  it("T-DRAWUI-01 follow a change by someone else", async () => {
    const { fake, clickAt } = await openSheet();
    await clickAt(200, 130);
    expect(field().value).toBe("Top, right");
    await changeByAgent(fake, { name: "Side" });
    expect(field().value).toBe("Side");
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Apply" }).disabled).toBe(true);
  });

  it("T-DRAWUI-01 keep what is being typed when the view only moves", async () => {
    const { fake, clickAt } = await openSheet();
    await clickAt(200, 130);
    fireEvent.change(field(), { target: { value: "Side vi" } });
    await changeByAgent(fake, { position: [220, 130] });
    expect(field().value).toBe("Side vi");
  });
});
