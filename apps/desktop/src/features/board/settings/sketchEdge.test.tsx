import { fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { openBoard, sentBoardEdits, sentBoardLabels, shownBoard } from "../../../../test/support/boardPage";
import { noteAt } from "../../../../test/support/details";
import { fill, submit } from "../../../../test/support/form";
import { changeAs } from "../../../../test/support/open";
import { IDS } from "../../../dev/sample";
import type { BoardOutline, Project, Shape } from "../../../shared/contract";
import { workspace } from "../../../shared/state/workspace";

const PLATE: BoardOutline = { type: "sketch", part: IDS.bracket, sketch: IDS.outline };

const following =
  (outline: BoardOutline) =>
  ({ boards }: Project): void => {
    if (boards[0]) boards[0].outline = outline;
  };

/** The plate of the sample measures 80 by 50, and gets a hole in the middle of its sketch. */
const withHole = ({ parts }: Project): void => {
  const kind = parts[0]?.features[0]?.kind;
  if (kind?.type !== "sketch") throw new Error("The sample does not begin with a sketch.");
  kind.sketch.entities.push(
    { id: "center", construction: false, geometry: { type: "point", at: [10, 10] } },
    { id: "hole", construction: false, geometry: { type: "circle", center: "center", radius: 2 } },
  );
};
const HOLE: Shape = { type: "circle", center: [10, 10], radius: 2 };

async function openEdge(...prepare: ((project: Project) => void)[]) {
  const opened = await openBoard(...prepare);
  await submit("Board setup");
  fireEvent.click(screen.getByRole("tab", { name: "Edge" }));
  return opened;
}

const offered = (label: string) => [...screen.getByLabelText<HTMLSelectElement>(label).options].map(({ text }) => text);
const facts = () => [...document.querySelectorAll("dialog dd")].map(({ textContent }) => textContent);
const button = (name: string) => screen.queryByRole<HTMLButtonElement>("button", { name });

describe("T-BOARDUI-04 an edge that follows a sketch", () => {
  it("T-BOARDUI-04 offers the sketches of a part, and none of its other steps", async () => {
    await openEdge();
    expect(offered("Part")).toEqual(["Bracket plate", "Pin block"]);
    expect(offered("Sketch")).toEqual(["Sketch 1", "Sketch 2"]);
    fill("Part", "Pin block");
    expect(offered("Sketch")).toEqual(["Sketch 1"]);
  });

  it("T-BOARDUI-04 leaves out parts without a sketch, and says when there is none at all", async () => {
    const { fake } = await openEdge(({ parts }) => void (parts[1]!.features = []));
    expect(offered("Part")).toEqual(["Bracket plate"]);
    await changeAs(fake, "agent", [{ type: "delete_part", part: IDS.bracket }]);
    expect(screen.getByText("No part has a sketch yet.")).toBeDefined();
    expect(button("Follow the sketch")).toBeNull();
  });

  it("T-BOARDUI-04 names the sketch instead of copying it, and then says what the board follows", async () => {
    const { fake } = await openEdge();
    await submit("Follow the sketch");
    expect(sentBoardEdits(fake)).toEqual([[{ type: "set_outline", outline: PLATE }]]);
    expect(sentBoardLabels(fake)).toEqual(["Follow a sketch"]);
    expect(facts()).toEqual(["Follows Bracket plate, Sketch 1", "80 \u00d7 50\u00a0mm"]);
    // Asking for the same once more would be an undo step that changes nothing.
    expect(button("Follow the sketch")?.disabled).toBe(true);
  });

  it("T-BOARDUI-04 shows at the field why a sketch cannot be an edge, until another one is chosen", async () => {
    await openEdge();
    const before = structuredClone(shownBoard().outline);
    fill("Sketch", "Sketch 2");
    await submit("Follow the sketch");
    expect(noteAt("Sketch")).toBe("The sketch has no closed outline.");
    expect(shownBoard().outline).toEqual(before);
    fill("Sketch", "Sketch 1");
    expect(noteAt("Sketch")).toBeNull();
  });

  it("T-BOARDUI-04 leads to the sketch", async () => {
    await openEdge(following(PLATE));
    await submit("Open the sketch");
    expect(workspace.get()).toMatchObject({ document: { type: "part", id: IDS.bracket }, task: { type: "sketch", feature: IDS.outline } });
  });

  it("T-BOARDUI-04 can be kept as lines of the board's own", async () => {
    const { fake } = await openEdge(withHole, following(PLATE));
    await submit("Stop following and keep the edge");
    expect(sentBoardLabels(fake)).toEqual(["Keep the edge without the sketch"]);
    const { outline } = shownBoard();
    expect(outline.type === "own" && outline.shapes).toHaveLength(5);
    expect(outline.type === "own" && outline.shapes).toContainEqual(HOLE);
    expect(facts()).toEqual(["80 \u00d7 50\u00a0mm, 1 cut-out"]);
    expect(button("Open the sketch")).toBeNull();
  });

  it("T-BOARDUI-04 starts a rectangle with the size of the sketch, and keeps its cut-outs", async () => {
    const { fake } = await openEdge(withHole, following(PLATE));
    expect(screen.getByLabelText<HTMLInputElement>("Width").value).toBe("80");
    expect(screen.getByText("1 cut-out stays.")).toBeDefined();
    fill("Width", "60");
    await submit("Set the edge");
    const [edit] = sentBoardEdits(fake)[0] ?? [];
    expect(edit?.type === "set_outline" && edit.outline).toMatchObject({ type: "own", shapes: [{}, HOLE] });
  });

  it.each<[string, BoardOutline, string]>([
    ["part", { ...PLATE, part: "gone" }, "Follows a deleted part"],
    ["sketch", { ...PLATE, sketch: "gone" }, "Follows Bracket plate, a deleted step"],
  ])("T-BOARDUI-04 says when the %s is gone, and offers what still helps", async (_, outline, text) => {
    await openEdge(following(outline));
    expect(facts()).toEqual([text]);
    expect(button("Open the sketch")).toBeNull();
    expect(button("Stop following and keep the edge")).toBeNull();
    expect(within(screen.getByRole("dialog")).getByRole("button", { name: "Remove the edge" })).toBeDefined();
  });
});
