import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { COIL, heightOf, ON_BOARD, REMOVE_EDGE, withBoard } from "../../../test/support/boardInAssembly";
import { BOARD, ITEMS } from "../../../test/support/electronics";
import { FakeRenderer } from "../../../test/support/fakeRenderer";
import { litIn } from "../../../test/support/inSpace";
import { changeAs, openSample, settle } from "../../../test/support/open";
import type { FakeBackend } from "../../dev/fakeBackend";
import { IDS, sampleProject } from "../../dev/sample";
import type { Command, Project, ShownModel } from "../../shared/contract";
import type { CreateRenderer } from "../../shared/renderer/types";
import { itemSelection } from "../../shared/state/itemSelection";
import { selection } from "../../shared/state/selection";
import { ModelPreview } from "./ModelPreview";

const BRACKET: ShownModel = { type: "part", id: IDS.bracket };
const PIN: ShownModel = { type: "part", id: IDS.pin };
const FILL_HOLES: Command = { type: "delete_feature", part: IDS.bracket, feature: IDS.hole };
const RENAME_PIN: Command = { type: "rename_part", part: IDS.pin, name: "Pin" };

const bodyOf = (item: string) => `${item}:0`;
const withoutBody = (project: Project) => {
  project.parts[0]!.features = [];
};

async function show(model: ShownModel, { lit, prepare = withBoard }: { lit?: string[]; prepare?(project: Project): void } = {}) {
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((draw) => {
    queueMicrotask(() => draw(0));
    return 1;
  });
  const fake = await openSample(prepare);
  // When the copper areas of a board catch up, it is asked for once more (T-VIEW-30).
  fake.settlingTime = null;
  const renderer = new FakeRenderer();
  const create: CreateRenderer = () => Promise.resolve(renderer);
  const of = (shown: ShownModel, items: string[] | undefined) => (
    <ModelPreview model={shown} name="Sample" lit={items} createRenderer={create} />
  );
  const view = render(of(model, lit));
  const catchUp = async () => {
    await settle();
    await settle();
  };
  await catchUp();
  return {
    fake,
    renderer,
    view,
    pane: screen.getByRole("application", { name: "3D preview of Sample" }),
    showNext: async (next: ShownModel, items?: string[]) => {
      view.rerender(of(next, items));
      await catchUp();
    },
  };
}

const asked = (fake: FakeBackend) =>
  fake.calls.filter(({ command }) => command === "scene_changes").map(({ args }) => args.model);
const pictures = (renderer: FakeRenderer) =>
  renderer.names().filter((name) => ["setScene", "updateBodies", "removeBody"].includes(name));
const moves = (renderer: FakeRenderer) =>
  ["fit", "orbit", "pan", "zoom", "setStandardView", "setCamera", "lookAtPlane"].map((name) => renderer.count(name));
const FRAMED = [1, 0, 0, 0, 0, 0, 0];

describe("T-VIEW-31 the preview of a part or board", () => {
  it.each([
    ["part", BRACKET],
    ["board", BOARD],
  ])("T-VIEW-31 draws and frames a %s, and reads no faces for it", async (_, model) => {
    const { fake, renderer } = await show(model);
    expect(asked(fake)).toEqual([model]);
    expect(pictures(renderer)).toEqual(["setScene"]);
    expect(moves(renderer)).toEqual(FRAMED);
    expect(renderer.names().at(-1)).toBe("render");
    expect(fake.count("query_topology")).toBe(0);
  });

  it.each<[string, ShownModel, (fake: FakeBackend) => Promise<void>]>([
    ["the part changes", BRACKET, (fake) => changeAs(fake, "user", [FILL_HOLES])],
    ["the board changes", BOARD, (fake) => changeAs(fake, "agent", [heightOf(COIL, 4)])],
    [
      "its 3D shapes are loaded",
      BOARD,
      async (fake) => {
        fake.loading.add(ITEMS.resistorFootprint);
        await act(() => fake.emit({ type: "shapes_loaded", boards: [ITEMS.board] }));
        await settle();
      },
    ],
  ])("T-VIEW-31 draws it again when %s, from where it is seen", async (_, model, change) => {
    const { fake, renderer } = await show(model);
    await change(fake);
    expect(asked(fake)).toEqual([model, model]);
    expect(pictures(renderer)).toEqual(["setScene", "updateBodies"]);
    expect(moves(renderer)).toEqual(FRAMED);
    expect(fake.count("query_topology")).toBe(0);
  });

  it("T-VIEW-31 asks for nothing when something else changes", async () => {
    const { fake } = await show(BRACKET);
    await changeAs(fake, "agent", [RENAME_PIN]);
    expect(asked(fake)).toEqual([BRACKET]);
  });

  it("T-VIEW-31 shows the next model from the same side, framed anew", async () => {
    const { fake, renderer, pane, showNext } = await show(BRACKET);
    fireEvent.keyDown(pane, { key: "ArrowLeft" });
    await showNext(PIN);
    await showNext(BOARD);
    expect(asked(fake)).toEqual([BRACKET, PIN, BOARD]);
    expect(pictures(renderer)).toEqual(["setScene", "setScene", "setScene"]);
    expect(moves(renderer)).toEqual([3, 1, 0, 0, 0, 0, 0]);
    expect(renderer.isFree).toBe(false);
  });

  it("T-VIEW-31 turns, moves and zooms with mouse and keyboard", async () => {
    const { renderer, pane } = await show(BRACKET);
    const drag = (button: number) => {
      fireEvent.pointerDown(pane, { button, clientX: 100, clientY: 100 });
      fireEvent.pointerMove(pane, { clientX: 130, clientY: 110 });
      fireEvent.pointerUp(pane, { button, clientX: 130, clientY: 110 });
    };
    drag(0);
    expect(renderer.last("orbit")).toEqual([30, 10]);
    drag(2);
    expect(renderer.last("pan")).toEqual([30, 10]);
    fireEvent.wheel(pane, { deltaY: -100, clientX: 20, clientY: 30 });
    expect(renderer.last("zoom")?.slice(1)).toEqual([20, 30]);
    fireEvent.keyDown(pane, { key: "5" });
    expect(renderer.last("setStandardView")).toEqual(["top"]);
    fireEvent.keyDown(pane, { key: "f" });
    expect(renderer.count("fit")).toBe(2);
  });

  it.each([
    ["part", BRACKET, `${IDS.plate}:0`],
    ["board", BOARD, bodyOf(ON_BOARD.r1)],
  ])("T-VIEW-31 selects nothing in a %s", async (_, model, body) => {
    const { renderer, pane } = await show(model);
    renderer.under = { body, kind: "face", index: 1 };
    fireEvent.pointerMove(pane, { clientX: 100, clientY: 100 });
    fireEvent.pointerDown(pane, { button: 0, clientX: 100, clientY: 100 });
    fireEvent.pointerUp(pane, { button: 0, clientX: 100, clientY: 100 });
    await settle();
    expect(selection.get()).toMatchObject({ component: null, shapes: [] });
    expect(itemSelection.get().selected).toEqual([]);
    expect(renderer.last("setHighlight")).toEqual([undefined, []]);
  });

  it("T-VIEW-31 lights up the named components, also after the next picture", async () => {
    const { fake, renderer, showNext } = await show(BOARD);
    expect(litIn(renderer)).toEqual([]);
    const coils = [ON_BOARD.l1, ON_BOARD.l2];
    await showNext(BOARD, coils);
    expect(litIn(renderer)).toEqual(coils.map(bodyOf));
    await changeAs(fake, "agent", [heightOf(COIL, 4)]);
    const names = renderer.names();
    expect(names.lastIndexOf("setHighlight")).toBeGreaterThan(names.lastIndexOf("updateBodies"));
    expect(litIn(renderer)).toEqual(coils.map(bodyOf));
  });

  it("T-VIEW-31 says why there is nothing to see, until there is", async () => {
    const { fake, renderer, showNext } = await show(BOARD);
    await changeAs(fake, "agent", [REMOVE_EDGE]);
    expect(screen.getByText("The board has no edge yet.")).toBeDefined();
    await showNext(BRACKET);
    expect(screen.queryByText("The board has no edge yet.")).toBeNull();
    expect(pictures(renderer).at(-1)).toBe("setScene");
  });

  it("T-VIEW-31 says so when a part has no body", async () => {
    await show(BRACKET, { prepare: withoutBody });
    expect(screen.getByText("The part has no body yet.")).toBeDefined();
  });

  it("T-VIEW-31 frames a part that gets its first body while it is shown, and not again after that", async () => {
    const [outline, plate, holes] = sampleProject().parts[0]!.features;
    const { fake, renderer } = await show(BRACKET, { prepare: withoutBody });
    const add = (feature: typeof outline): Command => ({ type: "add_feature", part: IDS.bracket, feature: feature!, after: null });
    const before = renderer.count("fit");
    await changeAs(fake, "agent", [add(outline)]);
    expect(renderer.count("fit")).toBe(before);
    await changeAs(fake, "agent", [add(plate)]);
    expect(screen.queryByText("The part has no body yet.")).toBeNull();
    expect(renderer.count("fit")).toBe(before + 1);
    await changeAs(fake, "agent", [add(holes)]);
    expect(renderer.count("fit")).toBe(before + 1);
  });

  it("T-VIEW-31 keeps the last picture and says why when a question fails", async () => {
    const { fake, renderer } = await show(BRACKET);
    fake.refuse("scene_changes", { code: "KERNEL_CRASH", message: "the geometry kernel stopped" });
    await changeAs(fake, "user", [FILL_HOLES]);
    expect(screen.getByRole("alert").textContent).toContain("The geometry kernel stopped.");
    expect(pictures(renderer)).toEqual(["setScene"]);
  });

  it("T-VIEW-31 says so when the graphics cannot draw", async () => {
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    await openSample();
    render(<ModelPreview model={BRACKET} name="Sample" />);
    await settle();
    expect(screen.getByRole("alert").textContent).toContain("The preview is not available");
  });

  it.each([
    ["with a body", withBoard],
    ["without one", withoutBody],
  ])("T-VIEW-31 gives the renderer back when it closes on a part %s", async (_, prepare) => {
    const { renderer, view } = await show(BRACKET, { prepare });
    view.unmount();
    expect(renderer.isFree).toBe(true);
  });

  it("T-VIEW-31 gives the renderer back when it closes before the graphics have started", async () => {
    await openSample();
    const renderer = new FakeRenderer();
    let start = () => {};
    const create: CreateRenderer = () => new Promise((resolve) => (start = () => resolve(renderer)));
    const view = render(<ModelPreview model={BRACKET} name="Sample" createRenderer={create} />);
    view.unmount();
    start();
    await settle();
    expect(renderer.isFree).toBe(true);
  });
});
