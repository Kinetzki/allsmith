import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { openBoard, withoutEdge } from "../../../../test/support/boardPage";
import { rows } from "../../../../test/support/details";
import { ITEMS } from "../../../../test/support/electronics";
import { submit } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import type { Project } from "../../../shared/contract";
import { itemSelection } from "../../../shared/state/itemSelection";

const withSmallHole = ({ boards: [board] }: Project): void => {
  if (board?.vias[0]) Object.assign(board.vias[0], { net: "LED", hole: 0.2 });
};

const withArea = ({ boards: [board] }: Project): void => {
  const fill = { clearance: 0.5, min_width: 0.25, pads: "spokes", spoke_gap: 0.5, spoke_width: 0.5, islands: "remove" } as const;
  board?.areas.push({
    id: ITEMS.area,
    name: "",
    layers: ["F.Cu"],
    outline: [[0, 0], [20, 0], [20, 20]],
    cutouts: [],
    kind: { type: "copper", net: "GND", priority: 0, fill },
  });
};

const bare = ({ boards: [board] }: Project): void => {
  if (board) Object.assign(board, { placements: [], loose: [], tracks: [], vias: [] });
};

const openTab = async (name: string) => {
  fireEvent.click(screen.getByRole("tab", { name }));
  await settle();
  await settle();
};

/** Opens the setup of the board at its figures. */
async function openFigures(...prepare: ((project: Project) => void)[]) {
  const opened = await openBoard(...prepare);
  await submit("Board setup");
  await openTab("Figures");
  return opened;
}

const facts = () =>
  Object.fromEntries(
    [...document.querySelectorAll("dialog .bd-figures dt")].map((name) => [name.textContent, name.nextSibling?.textContent]),
  );
const costs = () =>
  [...screen.getByRole("group", { name: "Extra costs at JLCPCB" }).querySelectorAll("p")].map(({ textContent }) => textContent);
const AS_OF = "As of November 10, 2026. Color, surface finish and board thickness can cost extra too.";

describe("T-BOARDUI-43 the figures of a board", () => {
  it("T-BOARDUI-43 tell how large it is and what is on it", async () => {
    await openFigures();
    expect(facts()).toEqual({
      Size: "50 \u00d7 30\u00a0mm",
      Area: "1500\u00a0mm\u00b2",
      "Copper layers": "2",
      Components: "1 on the front, 1 without a place",
      "Other footprints": "1",
      Tracks: "1 piece, together 5\u00a0mm, the finest 0.25\u00a0mm wide",
      Vias: "1",
    });
    expect(rows("Holes")).toEqual([
      ["0.4\u00a0mm", "Plated", "1"],
      ["3.2\u00a0mm", "Not plated", "1"],
    ]);
    expect(rows("Nets")).toEqual([["LED", "1", "0", "5\u00a0mm"]]);
  });

  it("T-BOARDUI-43 tell which nets have copper areas, as soon as there is one", async () => {
    await openFigures(withArea);
    expect(rows("Nets")).toEqual([
      ["GND", "0", "0", "0\u00a0mm", "Yes"],
      ["LED", "1", "0", "5\u00a0mm", ""],
    ]);
  });

  it("T-BOARDUI-43 say what costs extra, as of when, and what was not judged", async () => {
    await openFigures(withSmallHole);
    expect(costs()).toEqual(["1 hole is smaller than 0.3 mm.", AS_OF]);
  });

  it("T-BOARDUI-43 say so when nothing costs extra", async () => {
    await openFigures();
    expect(costs()).toEqual(["Nothing that allsmith looks for would cost extra.", AS_OF]);
  });

  it("T-BOARDUI-43 leave out what an empty board does not have", async () => {
    await openFigures(bare, withoutEdge);
    expect(facts()).toMatchObject({ Size: "None yet", Area: "None yet", Components: "2 without a place", Tracks: "None", Vias: "0" });
    expect([screen.queryByRole("table", { name: "Holes" }), screen.queryByRole("table", { name: "Nets" })]).toEqual([null, null]);
  });

  it("T-BOARDUI-43 lead to a net, which then lights up on the board", async () => {
    const { renderer } = await openFigures();
    fireEvent.click(within(screen.getByRole("table", { name: "Nets" })).getByRole("button", { name: "LED" }));
    await settle();
    expect(document.querySelector("dialog[open]")).toBeNull();
    expect(itemSelection.get().selected).toEqual(["net:LED"]);
    expect(renderer.last("setLit")?.[0]).toContain(`track:${ITEMS.track}`);
  });

  it("T-BOARDUI-43 are counted only while they are shown, and again after a change", async () => {
    const { fake } = await openFigures();
    const asked = () => fake.count("query_board_figures");
    expect(asked()).toBe(1);
    await changeAs(fake, "agent", [{ type: "rename_project", name: "Another" }]);
    expect(asked()).toBe(2);
    await openTab("Edge");
    await changeAs(fake, "agent", [{ type: "rename_project", name: "A third" }]);
    expect(asked()).toBe(2);
  });

  it("T-BOARDUI-43 say why they are missing", async () => {
    const { fake } = await openBoard();
    fake.refuse("query_board_figures", { code: "INTERNAL", message: "The app is confused." });
    await submit("Board setup");
    await openTab("Figures");
    expect(screen.getByRole("alert").textContent).toBe("The board could not be measured. The app is confused.");
  });
});
