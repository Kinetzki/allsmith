import { act, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { BOARD, board, ITEMS } from "../../../../test/support/electronics";
import { open } from "../../../../test/support/flat";
import { submit, tick } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import type { FakeBackend } from "../../../dev/fakeBackend";
import { id } from "../../../dev/sample";
import type { BoardView } from "../../../shared/contract";
import { enterProject, leaveProject } from "../../../shared/state/session";
import { type DocumentRef, openDocument } from "../../../shared/state/workspace";

const OTHER: DocumentRef = { type: "board", id: id(560) };
const AT_FIRST = ["F.Cu", "B.Cu", "F.SilkS", "B.SilkS", "Edge.Cuts"];

const layerList = () => screen.getByRole("region", { name: "Layers" });
const labels = () => within(layerList()).getAllByRole("button").map(({ textContent }) => textContent);
const onTop = () => within(layerList()).getAllByRole("button", { pressed: true }).map(({ textContent }) => textContent);
const viewsAskedFor = (fake: FakeBackend) =>
  fake.calls.flatMap(({ args }) => (args.request ? (args.request as { view: BoardView }).view : []));

describe("the layers of a board", () => {
  it("are listed with colour, name and a check mark, the most important ones shown", async () => {
    const { fake } = await open(BOARD);
    expect(labels()).toEqual([
      "Front copper · F.Cu",
      "Back copper · B.Cu",
      "Front print · F.SilkS",
      "Back print · B.SilkS",
      "Front solder mask · F.Mask",
      "Back solder mask · B.Mask",
      "Front solder paste · F.Paste",
      "Back solder paste · B.Paste",
      "Front courtyard · F.CrtYd",
      "Back courtyard · B.CrtYd",
      "Front body · F.Fab",
      "Back body · B.Fab",
      "Board edge · Edge.Cuts",
      "Drawings · Dwgs.User",
    ]);
    const [front] = layerList().querySelectorAll<HTMLElement>(".bd-color");
    expect(front?.style.background).toBe("rgb(200, 52, 52)");
    const checked = within(layerList()).getAllByRole("checkbox", { checked: true });
    expect(checked.map((box) => box.getAttribute("aria-label") ?? box.parentElement?.textContent)).toEqual([
      "Show Front copper",
      "Show Back copper",
      "Show Front print",
      "Show Back print",
      "Show Board edge",
      "Open connections",
    ]);
    expect(onTop()).toEqual(["Front copper · F.Cu"]);
    expect(viewsAskedFor(fake)).toEqual([{ layers: AT_FIRST, top: "F.Cu", open_connections: true }]);
  });

  it("are shown and hidden with their check marks, without a new look at the board", async () => {
    const { fake, renderer } = await open(BOARD);
    tick("Show Front body");
    await settle();
    tick("Show Back copper");
    await settle();
    expect(viewsAskedFor(fake).slice(1)).toEqual([
      { layers: ["F.Cu", "B.Cu", "F.SilkS", "B.SilkS", "F.Fab", "Edge.Cuts"], top: "F.Cu", open_connections: true },
      { layers: ["F.Cu", "F.SilkS", "B.SilkS", "F.Fab", "Edge.Cuts"], top: "F.Cu", open_connections: true },
    ]);
    expect(["clear", "fit", "show"].map((name) => renderer.count(name))).toEqual([1, 0, 0]);
  });

  it("come to the top at a click on their name, and are shown if they were hidden", async () => {
    const { fake } = await open(BOARD);
    await submit("Back solder mask · B.Mask");
    expect(onTop()).toEqual(["Back solder mask · B.Mask"]);
    expect(viewsAskedFor(fake).at(-1)).toEqual({
      layers: ["F.Cu", "B.Cu", "F.SilkS", "B.SilkS", "B.Mask", "Edge.Cuts"],
      top: "B.Mask",
      open_connections: true,
    });
  });

  it("leave the open connections to a switch of their own", async () => {
    const { fake } = await open(BOARD);
    tick("Open connections");
    await settle();
    expect(viewsAskedFor(fake).at(-1)).toEqual({ layers: AT_FIRST, top: "F.Cu", open_connections: false });
  });

  it("stay as they were chosen for each board while the project is open, and start anew with the next", async () => {
    const { fake } = await open(BOARD, ({ boards }) => boards.push(board(id(560), "Other", { copper_layers: 4 })));
    await submit("Back copper · B.Cu");
    tick("Show Front print");
    act(() => openDocument(OTHER));
    await settle();
    expect(onTop()).toEqual(["Front copper · F.Cu"]);
    expect(labels().slice(0, 4)).toEqual([
      "Front copper · F.Cu",
      "Inner copper 1 · In1.Cu",
      "Inner copper 2 · In2.Cu",
      "Back copper · B.Cu",
    ]);
    act(() => openDocument(BOARD));
    await settle();
    expect(onTop()).toEqual(["Back copper · B.Cu"]);
    expect(screen.getByLabelText<HTMLInputElement>("Show Front print").checked).toBe(false);

    act(leaveProject);
    await act(() => enterProject(fake.info!));
    act(() => openDocument(BOARD));
    await settle();
    expect(onTop()).toEqual(["Front copper · F.Cu"]);
    expect(screen.getByLabelText<HTMLInputElement>("Show Front print").checked).toBe(true);
  });

  it("put the front copper on top again when the one on top is no longer on the board", async () => {
    const { fake } = await open(BOARD, ({ boards }) => Object.assign(boards[0] ?? {}, { copper_layers: 4 }));
    await submit("Inner copper 2 · In2.Cu");
    fake.project = { ...fake.project, boards: fake.project.boards.map((each) => ({ ...each, copper_layers: 2 })) };
    await changeAs(fake, "agent", [{ type: "rename_board", board: ITEMS.board, name: "Thinner" }]);
    expect(onTop()).toEqual(["Front copper · F.Cu"]);
    expect(viewsAskedFor(fake).at(-1)).toEqual({ layers: AT_FIRST, top: "F.Cu", open_connections: true });
  });
});
