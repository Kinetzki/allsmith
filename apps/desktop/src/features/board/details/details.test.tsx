import { act, fireEvent, screen, within } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import {
  CIRCLE,
  HOLE,
  openBoard,
  place,
  R1,
  R10,
  R2,
  sentBoardEdits,
  sentBoardLabels,
  TITLE,
  TRACK,
  VIA,
} from "../../../../test/support/boardPage";
import { ITEMS, loose, placement } from "../../../../test/support/electronics";
import { holdBack } from "../../../../test/support/form";
import { changeAs, settle } from "../../../../test/support/open";
import type { Area, BoardEdit, Project } from "../../../shared/contract";
import { itemSelection } from "../../../shared/state/itemSelection";

const AREA = `area:${ITEMS.area}`;
const KEEP_OUT = "area:keepout";
const CONNECTOR = "loose:connector";

const fill = { clearance: 0.5, min_width: 0.25, pads: "spokes", spoke_gap: 0.5, spoke_width: 0.5, islands: "remove" } as const;
const area: Area = {
  id: ITEMS.area,
  name: "",
  layers: ["F.Cu"],
  outline: [[0, 0], [20, 0], [20, 20]],
  cutouts: [],
  kind: { type: "copper", net: "GND", priority: 0, fill },
};
const nothingForbidden = { tracks: false, vias: false, pads: false, areas: false, components: false };
const keepout: Area = { ...area, id: "keepout", layers: ["*.Cu"], kind: { type: "keepout", forbids: { ...nothingForbidden, vias: true } } };
const connector = loose("connector", "J9", { footprint: ITEMS.resistorFootprint, pads: { "1": "GND" }, at: [30, 20] });

const withMore = ({ boards }: Project) => {
  boards[0]?.areas.push(area, keepout);
  boards[0]?.loose.push(connector);
};

async function select(...selected: string[]): Promise<void> {
  act(() => itemSelection.set({ selected, sought: null, origin: null }));
  await settle();
}

const openWith = async (...selected: string[]) => {
  const opened = await openBoard(withMore);
  await select(...selected);
  return opened;
};

const panel = () => within(screen.getByRole("region", { name: /^Selection/ }));
const field = (label: string) => panel().getByLabelText<HTMLInputElement>(label);
const alerts = () => screen.queryAllByRole("alert").map(({ textContent }) => textContent);

/** Types something and presses Enter, chooses it, or ticks the box. */
async function enter(label: string, value?: string): Promise<void> {
  const input: HTMLElement = field(label);
  if (value === undefined) fireEvent.click(input);
  else if (input instanceof HTMLSelectElement) {
    const option = [...input.options].find(({ text }) => text === value);
    if (!option) throw new Error(`${label} does not offer ${value}.`);
    fireEvent.change(input, { target: { value: option.value } });
  } else {
    fireEvent.change(input, { target: { value } });
    fireEvent.keyDown(input, { key: "Enter" });
  }
  await settle();
}

const drawn = (content: Partial<Extract<BoardEdit, { type: "draw" }>>): unknown => ({
  type: "draw",
  areas: [],
  texts: [],
  drawings: [],
  loose: [],
  ...content,
});
const r1 = placement(ITEMS.r1, 10, 20);
const hole = loose(ITEMS.hole, "H1", { value: "M3" });
const track = { id: ITEMS.track, net: "LED", layer: "F.Cu", width: 0.25, from: [10, 10], to: [13, 14] };
const via = { id: ITEMS.via, net: null, at: [20, 10], diameter: 0.8, hole: 0.4, from: "F.Cu", to: "B.Cu", rings: "all" };

const placed = (content: object) => ({ type: "place", placement: { ...r1, ...content } });
const laid = (tracks: object[], vias: object[] = []) => ({ type: "lay", tracks, vias });
const freed = (content: object) => drawn({ loose: [{ ...hole, ...content }] });
const poured = (content: object) => drawn({ areas: [{ ...area, kind: { ...area.kind, ...content } } as Area] });
const filled = (content: object) => poured({ fill: { ...fill, ...content } });
const kept = (content: object) =>
  drawn({ areas: [{ ...keepout, kind: { type: "keepout", forbids: { ...nothingForbidden, vias: true, ...content } } }] });
const styled = { size: [1.27, 1.27], pen: 0.15, italic: false, horizontal: "center", vertical: "center" };
const written = (content: object) => drawn({ texts: [expect.objectContaining({ id: ITEMS.title, text: expect.objectContaining(content) })] });
const writtenSo = (content: object) =>
  written({ place: expect.objectContaining({ style: expect.objectContaining({ ...styled, ...content }) }) });
const sketched = (content: object, net: string | null = null) =>
  drawn({ drawings: [expect.objectContaining({ id: ITEMS.arrow, net, drawing: expect.objectContaining(content) })] });

describe("T-BOARDUI-04: the details of one thing", () => {
  it.each<[item: string, label: string, typed: string | undefined, edit: unknown, change: string]>([
    [R1, "X", "12", placed({ at: [12, 20] }), "Move"],
    [R1, "Y", "1in", placed({ at: [10, 25.4] }), "Move"],
    [R1, "Angle", "45", placed({ angle: 45 }), "Turn"],
    [R1, "Side", "Back", placed({ side: "back", angle: 180 }), "Flip"],
    [R1, "Locked", undefined, placed({ locked: true }), "Lock"],
    [HOLE, "Reference", "H2", freed({ reference: "H2" }), "Change reference"],
    [HOLE, "Value", "M4", freed({ value: "M4" }), "Change value"],
    [HOLE, "X", "200mil", freed({ at: [5.08, 4] }), "Move"],
    [HOLE, "Side", "Back", freed({ side: "back", angle: 180 }), "Flip"],
    [CONNECTOR, "2", "LED", drawn({ loose: [{ ...connector, pads: { "1": "GND", "2": "LED" } }] }), "Change net"],
    [CONNECTOR, "1", "", drawn({ loose: [{ ...connector, pads: {} }] }), "Change net"],
    [TRACK, "Width", "10mil", laid([{ ...track, width: 0.254 }]), "Change track width"],
    [TRACK, "Net", "GND", laid([{ ...track, net: "GND" }]), "Change net"],
    [TRACK, "Net", "", laid([{ ...track, net: null }]), "Change net"],
    [VIA, "Diameter", '0.04"', laid([], [{ ...via, diameter: 1.016 }]), "Change via size"],
    [VIA, "Hole", "0.5mm", laid([], [{ ...via, hole: 0.5 }]), "Change via size"],
    [VIA, "Net", "LED", laid([], [{ ...via, net: "LED" }]), "Change net"],
    [VIA, "Rings", "Only where joined", laid([], [{ ...via, rings: "joined" }]), "Change via rings"],
    [AREA, "Name", "Ground", drawn({ areas: [{ ...area, name: "Ground" }] }), "Rename area"],
    [AREA, "Net", "LED", poured({ net: "LED" }), "Change area"],
    [AREA, "Priority", "3", poured({ priority: 3 }), "Change area"],
    [AREA, "Distance", "10mil", filled({ clearance: 0.254 }), "Change area"],
    [AREA, "Smallest width", "0.3", filled({ min_width: 0.3 }), "Change area"],
    [AREA, "Joins pads", "Fully", filled({ pads: "solid" }), "Change area"],
    [AREA, "Gap around pads", "0.4", filled({ spoke_gap: 0.4 }), "Change area"],
    [AREA, "Width of spokes", "0.02in", filled({ spoke_width: 0.508 }), "Change area"],
    [AREA, "Loose pieces", "Kept", filled({ islands: "keep" }), "Change area"],
    [AREA, "Back copper", undefined, drawn({ areas: [{ ...area, layers: ["F.Cu", "B.Cu"] }] }), "Change layers"],
    [KEEP_OUT, "Name", "Antenna", drawn({ areas: [{ ...keepout, name: "Antenna" }] }), "Rename area"],
    [KEEP_OUT, "Front copper", undefined, drawn({ areas: [{ ...keepout, layers: ["B.Cu"] }] }), "Change layers"],
    [KEEP_OUT, "Tracks", undefined, kept({ tracks: true }), "Change area"],
    [KEEP_OUT, "Vias", undefined, kept({ vias: false }), "Change area"],
    [KEEP_OUT, "Pads", undefined, kept({ pads: true }), "Change area"],
    [KEEP_OUT, "Copper areas", undefined, kept({ areas: true }), "Change area"],
    [KEEP_OUT, "Components", undefined, kept({ components: true }), "Change area"],
    [TITLE, "Text", "Blinker 2", written({ text: "Blinker 2", layer: "F.SilkS" }), "Change text"],
    [TITLE, "Layer", "Back print · B.SilkS", written({ layer: "B.SilkS" }), "Change text"],
    [TITLE, "Size", "80mil", writtenSo({ size: [2.032, 2.032] }), "Change text"],
    [TITLE, "Pen", "0.3", writtenSo({ pen: 0.3 }), "Change text"],
    [TITLE, "Angle", "90", written({ place: expect.objectContaining({ angle: 90 }) }), "Turn"],
    [TITLE, "Across", "Left", writtenSo({ horizontal: "left" }), "Change text"],
    [TITLE, "Upright", "Bottom", writtenSo({ vertical: "bottom" }), "Change text"],
    [CIRCLE, "Layer", "Front copper · F.Cu", sketched({ layer: "F.Cu" }), "Change layer"],
    [CIRCLE, "Width", "0.2", sketched({ width: 0.2 }), "Change drawing"],
    [CIRCLE, "Filled", undefined, sketched({ filled: true }), "Change drawing"],
  ])("sends what changes of %s: %s to %s", async (item, label, typed, edit, change) => {
    const { fake } = await openWith(item);
    await enter(label, typed);
    expect(alerts()).toEqual([]);
    expect(sentBoardEdits(fake)).toEqual([[edit]]);
    expect(sentBoardLabels(fake)).toEqual([change]);
  });

  it.each<[item: string, label: string, typed: string | undefined]>([
    [R1, "Angle", "45"],
    [HOLE, "Side", "Back"],
    [TRACK, "Width", "2"],
    [VIA, "Diameter", "3"],
    [AREA, "Distance", "0.1"],
    [KEEP_OUT, "Tracks", undefined],
    [TITLE, "Size", "3"],
    [CIRCLE, "Width", "3"],
  ])("shows a refusal at its field: %s, %s", async (item, label, typed) => {
    const { fake } = await openWith(item);
    fake.refuse("change_apply", { code: "RULE_BROKEN", message: "the clearance to GND is too small" });
    await enter(label, typed);
    expect(alerts()).toEqual(["The clearance to GND is too small."]);
    const alert = screen.getByRole("alert");
    // The field and its reason stand together, apart from all other fields.
    expect(alert.parentElement?.contains(field(label))).toBe(true);
    expect(screen.getByRole("region", { name: "Selection" }).contains(alert)).toBe(true);
  });

  it("says what the stand-in of the app has against a last layer that is taken away", async () => {
    await openWith(AREA);
    await enter("Front copper");
    expect(alerts()).toEqual(["Must name a copper layer."]);
  });

  it.each([
    [TRACK, "Net"],
    [AREA, "Net"],
    [CONNECTOR, "1"],
  ])("does not make a net up: %s", async (item, label) => {
    const { fake } = await openWith(item);
    await enter(label, "GDN");
    expect([alerts(), sentBoardEdits(fake)]).toEqual([["This board has no net called GDN."], []]);
  });

  it("shows and reads lengths in the project's unit", async () => {
    const { fake } = await openBoard((project) => void (project.units = "inches"));
    await select(TRACK);
    expect(field("Width").value).toBe("0.0098");
    await enter("Width", "0.01");
    expect(sentBoardEdits(fake)).toEqual([[laid([{ ...track, width: 0.254 }])]]);
  });

  it("does not leave an empty text on the board", async () => {
    const { fake } = await openWith(TITLE);
    await enter("Text", "");
    expect([alerts(), sentBoardEdits(fake)]).toEqual([["Enter a text, or delete it."], []]);
  });

  it("takes a drawing off its net when it leaves the copper", async () => {
    const { fake } = await openWith(CIRCLE);
    await enter("Layer", "Front copper · F.Cu");
    await enter("Net", "LED");
    await enter("Layer", "Front print · F.SilkS");
    expect(sentBoardEdits(fake).slice(1)).toEqual([
      [sketched({ layer: "F.Cu" }, "LED")],
      [sketched({ layer: "F.SilkS" }, null)],
    ]);
    expect(panel().queryByLabelText("Net")).toBeNull();
  });

  it("offers no edge among the layers, because the edge is changed in the setup", async () => {
    await openWith(CIRCLE);
    const layers = [...panel().getByLabelText<HTMLSelectElement>("Layer").options].map(({ value }) => value);
    expect(layers).toContain("Dwgs.User");
    expect(layers).not.toContain("Edge.Cuts");
  });

  it("lists the pads of a component with their nets, and takes it off the board", async () => {
    const { fake } = await openWith(R1);
    const rows = panel().getAllByRole("row").slice(1).map((row) => row.textContent);
    expect(rows).toEqual(["1LED", "2None"]);
    fireEvent.click(panel().getByRole("button", { name: "Take off the board" }));
    await settle();
    expect(sentBoardEdits(fake)).toEqual([[{ type: "take_off", components: [ITEMS.r1] }]]);
    expect(panel().getByRole("button", { name: "Place on the board" })).toBeTruthy();
  });

  it("puts a component without a place into the hand, unless it has no footprint", async () => {
    const { fake } = await openWith(R10);
    expect(panel().queryByLabelText("X")).toBeNull();
    fireEvent.click(panel().getByRole("button", { name: "Place on the board" }));
    await settle();
    expect(fake.calls.filter(({ command }) => command === "query_lifted").map(({ args }) => args.items)).toEqual([[R10]]);
    await select(R2);
    expect(panel().getByRole<HTMLButtonElement>("button", { name: "Place on the board" }).disabled).toBe(true);
  });

  it("names the net of a single pad", async () => {
    await openWith(`pad:${R1}:0`);
    expect(panel().getByText("LED")).toBeTruthy();
  });

  it("tells over the board what was refused after something else was selected", async () => {
    const { fake } = await openWith(TRACK);
    const answer = holdBack(fake, "change_apply", () => {
      throw { code: "RULE_BROKEN", message: "the track is too wide", details: null };
    });
    await enter("Width", "9");
    await select(VIA);
    await answer();
    expect(alerts()).toEqual(["The track is too wide."]);
    expect(screen.getByRole("region", { name: "Selection" }).contains(screen.getByRole("alert"))).toBe(false);
  });

  it("goes back to the list when an agent deletes what is being changed", async () => {
    const { fake } = await openWith(TRACK);
    fireEvent.change(field("Width"), { target: { value: "2" } });
    const others = { vias: [], areas: [], texts: [], drawings: [], loose: [] };
    await changeAs(fake, "agent", [
      { type: "edit_board", board: ITEMS.board, edits: [{ type: "delete", tracks: [ITEMS.track], ...others }] },
    ]);
    expect(screen.queryByRole("region", { name: /^Selection/ })).toBeNull();
    expect(sentBoardEdits(fake)).toHaveLength(0);
  });
});

describe("T-BOARDUI-04: the details of several things", () => {
  it("turns, flips and locks all footprints, each where it lies", async () => {
    const { fake } = await openWith(R1, HOLE, TITLE);
    expect(panel().getByText("All 2 footprints")).toBeTruthy();
    expect(panel().queryByLabelText("X")).toBeNull();
    await enter("Angle", "30");
    await enter("Side", "Back");
    await enter("Locked");
    const flipped = { side: "back", angle: 150 };
    expect(sentBoardEdits(fake)).toEqual([
      [placed({ angle: 30 }), freed({ angle: 30 })],
      [placed(flipped), freed(flipped)],
      [placed({ ...flipped, locked: true }), freed({ ...flipped, locked: true })],
    ]);
    expect(sentBoardLabels(fake)).toEqual(["Turn", "Flip", "Lock"]);
  });

  it("says where they differ, and leaves those alone that are as wanted already", async () => {
    const { fake } = await openBoard(withMore, place(ITEMS.r1, 10, 20, { side: "back", angle: 90, locked: true }));
    await select(R1, HOLE);
    expect([field("Angle").placeholder, field("Side").value, field("Locked").indeterminate]).toEqual(["Different ones", "", true]);
    await enter("Side", "Back");
    await enter("Locked");
    expect(sentBoardEdits(fake)).toEqual([
      [freed({ side: "back", angle: 180 })],
      [freed({ side: "back", angle: 180, locked: true })],
    ]);
  });

  it("gives all tracks one width and all copper one net", async () => {
    const other = { ...track, id: "other", width: 0.5, from: [13, 14], to: [20, 10] };
    const { fake } = await openBoard(withMore, ({ boards }) => void boards[0]?.tracks.push(other as never));
    await select(TRACK, "track:other", VIA);
    expect(panel().getByText("All 3 tracks and vias")).toBeTruthy();
    expect([field("Width").placeholder, field("Net").placeholder, field("Diameter").value]).toEqual([
      "Different ones",
      "Different ones",
      "0.8",
    ]);
    await enter("Width", "0.5");
    await enter("Net", "LED");
    // What is as wide already, or on that net, is not laid anew.
    expect(sentBoardEdits(fake)).toEqual([[laid([{ ...track, width: 0.5 }])], [laid([], [{ ...via, net: "LED" }])]]);
  });
});
