import { describe, expect, it } from "vitest";

import {
  BOARD,
  board,
  CIRCUIT,
  circuit,
  component,
  electronics,
  ITEMS,
  page,
  placement,
} from "../../test/support/electronics";
import type { CircuitEdit, Command, Label, SceneRequest } from "../shared/contract";
import { backend } from "../shared/ipc/backend";
import { itemsOf, type ProjectItem } from "../shared/model/projectItems";
import { withProblems } from "./demoProblems";
import { type DrawnSample, readSample } from "./drawnSample";
import { FakeBackend } from "./fakeBackend";
import { id, sampleProject } from "./sample";

const PAGE: SceneRequest = { type: "page", circuit: ITEMS.circuit, page: ITEMS.mainPage };
const NEW = id(570);

const open = () => new FakeBackend({ ...sampleProject(), ...electronics() }).install();
const refused = (code: string) => expect.objectContaining({ code });
const editBoard = (...edits: Extract<Command, { type: "edit_board" }>["edits"]): Command => ({
  type: "edit_board",
  board: ITEMS.board,
  edits,
});

describe("the stand-in for the app with circuits and boards", () => {
  const { symbols, footprints } = electronics();

  it.each<{ command: Command; changed: ProjectItem }>([
    { command: { type: "add_circuit", circuit: circuit(NEW, "New") }, changed: { type: "circuit", id: NEW } },
    { command: { type: "add_board", board: board(NEW, "New") }, changed: { type: "board", id: NEW } },
    {
      command: { type: "add_symbol", symbol: { ...symbols[0]!, id: NEW, name: "New" } },
      changed: { type: "symbol", id: NEW },
    },
    {
      command: { type: "add_footprint", footprint: { ...footprints[0]!, id: NEW, name: "New" } },
      changed: { type: "footprint", id: NEW },
    },
    { command: { type: "rename_circuit", circuit: ITEMS.circuit, name: "New" }, changed: CIRCUIT },
    { command: { type: "rename_board", board: ITEMS.board, name: "New" }, changed: BOARD },
  ])("follows $command.type", async ({ command, changed }) => {
    const fake = open();
    const outcome = await backend.change.apply([command]);
    expect(outcome.changed).toEqual([changed]);
    expect(itemsOf(fake.project, changed.type)).toContainEqual(expect.objectContaining({ id: changed.id, name: "New" }));
  });

  it("deletes the board along with its circuit, and brings both back", async () => {
    const fake = open();
    const outcome = await backend.change.apply([{ type: "delete_circuit", circuit: ITEMS.circuit }]);
    expect(outcome.changed).toEqual([CIRCUIT, BOARD]);
    expect([fake.project.circuits, fake.project.boards]).toEqual([[], []]);
    const undone = await backend.change.undo();
    expect(undone.changed).toEqual(
      expect.arrayContaining([
        CIRCUIT,
        BOARD,
        { type: "symbol", id: ITEMS.groundSymbol },
        { type: "footprint", id: ITEMS.holeFootprint },
      ]),
    );
    expect(fake.project).toEqual({ ...sampleProject(), ...electronics() });
  });

  it("changes the board with its circuit, but not the other way round", async () => {
    const fake = open();
    const both = await backend.change.apply([
      { type: "edit_circuit", circuit: ITEMS.circuit, edits: [
        { type: "add_page", page: page(NEW, "New") },
        { type: "add_component", component: component(id(571), "R3") },
        { type: "set_pins", component: ITEMS.r1, pins: { "1": null, "2": { type: "net", net: "GND", length: 1 } } },
      ] },
    ]);
    expect(both.changed).toEqual([CIRCUIT, BOARD]);
    const [changed] = fake.project.circuits;
    expect(changed?.pages.at(-1)?.name).toBe("New");
    expect(changed?.components.at(-1)?.reference).toBe("R3");
    expect(changed?.components[2]?.pins).toEqual({ "2": { type: "net", net: "GND", length: 1 } });

    const placed = placement(ITEMS.r10, 1, 2);
    const one = await backend.change.apply([
      editBoard(
        { type: "place", placement: placed },
        { type: "lay", tracks: [{ id: NEW, net: "LED", layer: "B.Cu", width: 1, from: [0, 0], to: [1, 0] }], vias: [] },
        { type: "rename_nets", names: { LED: "LAMP" } },
      ),
    ]);
    expect(one.changed).toEqual([BOARD]);
    expect(fake.project.boards[0]?.placements.at(-1)).toEqual(placed);
    expect(fake.project.boards[0]?.tracks.map(({ net }) => net)).toEqual(["LAMP", "LAMP"]);
  });

  describe("with exact edits of a circuit", () => {
    const editCircuit = (...edits: CircuitEdit[]) =>
      backend.change.apply([{ type: "edit_circuit", circuit: ITEMS.circuit, edits }]);
    const draw = (...labels: Label[]): CircuitEdit => ({
      type: "draw",
      page: ITEMS.mainPage,
      wires: [],
      labels,
      supplies: [],
      texts: [],
    });
    const label = (net: string, more: Partial<Label> = {}): Label => ({ id: ITEMS.label, net, at: [50, 80], turn: 0, ...more });

    it("sets the details of a component as they are given", async () => {
      const fake = open();
      const presence = { on_board: true, in_bill: false, in_placement: true };
      const details = { reference: "R7", value: "1k", footprint: null, fitted: false, presence, fields: { MPN: "X" } };
      await editCircuit({ type: "set_details", component: ITEMS.r1, details });
      expect(fake.project.circuits[0]?.components[2]).toMatchObject({ id: ITEMS.r1, ...details });
    });

    it("draws what is new, and puts what has a known id in the place of the old one", async () => {
      const fake = open();
      await editCircuit(draw(label("LAMP"), label("OUT", { id: NEW, at: [10, 10] })));
      expect(fake.project.circuits[0]?.pages[0]?.labels.map(({ id, net }) => [id, net])).toEqual([
        [ITEMS.label, "LAMP"],
        [NEW, "OUT"],
      ]);
      expect(fake.project.circuits[0]?.pages[0]?.wires).toHaveLength(1);
    });

    it("refuses a name that is empty or would join two nets, and then changes nothing", async () => {
      const fake = open();
      await expect(editCircuit(draw(label(" ")))).rejects.toEqual(refused("INVALID_ARGS"));
      const second = label("OUT", { id: NEW, at: [62.7, 80] });
      await expect(editCircuit(draw(second))).rejects.toEqual(
        expect.objectContaining({ code: "NETS_WOULD_JOIN", details: { names: ["LED", "OUT"] } }),
      );
      expect(fake.project).toEqual({ ...sampleProject(), ...electronics() });
      await editCircuit({ type: "rename_net", from: "LED", to: "OUT", joins: false }, draw(second));
      expect(fake.project.circuits[0]?.pages[0]?.labels.map(({ net }) => net)).toEqual(["OUT", "OUT"]);
    });
  });

  it("puts copper with a known id in the place of the old one", async () => {
    const fake = open();
    const [track] = electronics().boards[0]!.tracks;
    const wider = { ...track!, width: 1 };
    const added = { ...track!, id: NEW };
    await backend.change.apply([editBoard({ type: "lay", tracks: [added, wider], vias: [] })]);
    expect(fake.project.boards[0]?.tracks).toEqual([wider, added]);
  });

  it("deletes everything that is drawn on a board, by its kind", async () => {
    const fake = open();
    const { missing, track, via, title, arrow, hole } = ITEMS;
    const nothing = { tracks: [], vias: [], areas: [], texts: [], drawings: [], loose: [] };
    const left = () => {
      const { tracks, vias, texts, drawings, loose } = fake.project.boards[0]!;
      return [tracks, vias, texts, drawings, loose].map(({ length }) => length);
    };
    await backend.change.apply([editBoard({ type: "delete", ...nothing, tracks: [missing], vias: [track] })]);
    expect(left()).toEqual([1, 1, 1, 1, 1]);
    await backend.change.apply([editBoard({ type: "delete", ...nothing, vias: [via], drawings: [arrow] })]);
    expect(left()).toEqual([1, 0, 1, 0, 1]);
    await backend.change.apply([editBoard({ type: "delete", ...nothing, tracks: [track], texts: [title], loose: [hole] })]);
    expect(left()).toEqual([0, 0, 0, 0, 0]);
  });

  it("answers with the picture that was prepared for a page, and otherwise without content", async () => {
    const fake = open();
    fake.flatScenes.set(ITEMS.mainPage, new Uint8Array([1, 2, 3]).buffer);
    expect([...(await backend.query.flatSceneChanges(PAGE, {}))]).toEqual([1, 2, 3]);
    expect((await backend.query.flatSceneChanges({ ...PAGE, page: ITEMS.powerPage }, {})).length).toBe(0);
  });

  it.each<[string, SceneRequest]>([
    ["circuit", { ...PAGE, circuit: ITEMS.missing }],
    ["page", { ...PAGE, page: ITEMS.missing }],
    ["board", { type: "board", board: ITEMS.missing, view: { layers: [], top: null, open_connections: true } }],
  ])("finds no %s that is not there", async (_, request) => {
    open();
    await expect(backend.query.flatSceneChanges(request, {})).rejects.toEqual(refused("NOT_FOUND"));
  });
});

describe("the circuits and boards of the demo", () => {
  const sample: DrawnSample = { ...electronics(), scenes: { page: btoa("page\u0000\u00ff"), board: btoa("board") } };

  it("come with a picture of the first page and the first board", () => {
    const { documents, scenes } = readSample(sample);
    expect(documents).toEqual(electronics());
    const texts = [...scenes].map(([item, bytes]) => [item, String.fromCharCode(...new Uint8Array(bytes))]);
    expect(texts).toEqual([
      [ITEMS.mainPage, "page\u0000\u00ff"],
      [ITEMS.board, "board"],
    ]);
  });

  it("have problems of every kind, and remember those with a note as accepted", () => {
    const { documents, problems } = withProblems(electronics());
    const kinds = [...problems.values()].flat().map(({ severity, note }) => (note === null ? severity : "accepted"));
    expect(new Set(kinds)).toEqual(new Set(["error", "warning", "accepted"]));
    for (const { id, accepted } of [...documents.circuits, ...documents.boards]) {
      const noted = problems.get(id)?.filter(({ note }) => note !== null);
      expect(accepted.map(({ rule, note }) => [rule, note])).toEqual(noted?.map(({ rule, note }) => [rule, note]));
      expect(accepted).not.toEqual([]);
    }
  });

  it("can have no page or board", () => {
    expect(readSample({ ...sample, circuits: [circuit(NEW, "Empty")], boards: [] }).scenes.size).toBe(0);
  });
});
