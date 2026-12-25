import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { FakeRenderer } from "../../../test/support/fakeRenderer";
import { openSample, settle } from "../../../test/support/open";
import { IDS } from "../../dev/sample";
import type { Command } from "../../shared/contract";
import { backend } from "../../shared/ipc/backend";
import type { CreateRenderer } from "../../shared/renderer/types";
import { selection } from "../../shared/state/selection";
import type { DocumentRef } from "../../shared/state/workspace";
import { ViewportPane } from "./ViewportPane";

type Shown = Extract<DocumentRef, { type: "part" | "assembly" }>;

const PART: Shown = { type: "part", id: IDS.bracket };
const ASSEMBLY: Shown = { type: "assembly", id: IDS.assembly };
const PLATE = `${IDS.plate}:0`;
const PLATE_IN_ASSEMBLY = `${IDS.bracketInstance}/${PLATE}`;
const PIN_IN_ASSEMBLY = `${IDS.pinInstance}/${IDS.pinBody}:0`;

const FILL_HOLES: Command = { type: "delete_feature", part: IDS.bracket, feature: IDS.hole };
const REMOVE_PLATE: Command = { type: "delete_feature", part: IDS.bracket, feature: IDS.plate };
const RENAME_PIN: Command = { type: "rename_part", part: IDS.pin, name: "Pin" };
const LENGTHEN_PIN: Command = {
  type: "edit_feature",
  part: IDS.pin,
  feature: IDS.pinBody,
  kind: { type: "extrude", sketch: IDS.pinOutline, distance: 45, direction: "normal", operation: { type: "new_body" } },
};
const remove = (instance: string): Command => ({ type: "delete_instance", assembly: IDS.assembly, instance });

/** Frames run at once, so that a test sees what was drawn. */
function drawAtOnce() {
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((draw) => {
    queueMicrotask(() => draw(0));
    return 1;
  });
}

async function show(
  document: Shown,
  renderer = new FakeRenderer(),
  create: CreateRenderer = () => Promise.resolve(renderer),
) {
  drawAtOnce();
  const view = render(<ViewportPane document={document} createRenderer={create} />);
  await settle();
  await settle();
  return { renderer, view, pane: screen.getByRole("application", { name: "3D view" }) };
}

/** Lets the next answer to a query arrive only when the returned function is called. */
function holdBack(query: "sceneChanges" | "topology"): () => void {
  let release = () => {};
  const released = new Promise<void>((resolve) => {
    release = resolve;
  });
  const ask = backend.query[query] as (...args: unknown[]) => Promise<unknown>;
  const answerLate = async (...args: unknown[]) => {
    const answer = await ask(...args);
    await released;
    return answer;
  };
  vi.spyOn(backend.query, query).mockImplementationOnce(answerLate as never);
  return () => release();
}

function clickAt(pane: HTMLElement, init = {}) {
  fireEvent.pointerDown(pane, { button: 0, clientX: 100, clientY: 100 });
  fireEvent.pointerUp(pane, { button: 0, clientX: 100, clientY: 100, ...init });
}

async function tryAgain() {
  fireEvent.click(screen.getByRole("button", { name: "Try again" }));
  await settle();
  await settle();
}

/** The number of bodies in the renderer's format, after its four magic letters. */
const bodyCount = (args: unknown[] | undefined) => {
  const bytes = args?.[0] as Uint8Array;
  return new DataView(bytes.buffer, bytes.byteOffset).getUint32(4, true);
};

describe("T-VIEW-01 clicking the model", () => {
  it.each([
    ["face", { body: PLATE, kind: "face", index: 1 }, IDS.plate],
    ["edge", { body: PLATE, kind: "edge", index: 12 }, IDS.hole],
  ] as const)("T-VIEW-01 highlights a clicked %s and selects the step that made it", async (_, pick, feature) => {
    await openSample();
    const { renderer, pane } = await show(PART);
    renderer.under = pick;
    clickAt(pane);
    await settle();
    expect(selection.get().feature).toBe(feature);
    expect(renderer.last("setHighlight")?.[1]).toEqual([pick]);
    expect(renderer.names().at(-1)).toBe("render");
  });

  it("T-VIEW-01 clears the selection on a click beside the model", async () => {
    await openSample();
    const { renderer, pane } = await show(PART);
    renderer.under = { body: PLATE, kind: "face", index: 1 };
    clickAt(pane);
    renderer.under = undefined;
    clickAt(pane);
    await settle();
    expect(selection.get()).toMatchObject({ feature: null, shapes: [] });
    expect(renderer.last("setHighlight")?.[1]).toEqual([]);
  });

  it("T-VIEW-01 does not select after a drag, which turns the camera instead", async () => {
    await openSample();
    const { renderer, pane } = await show(PART);
    renderer.under = { body: PLATE, kind: "face", index: 1 };
    fireEvent.pointerDown(pane, { button: 0, clientX: 100, clientY: 100 });
    fireEvent.pointerMove(pane, { clientX: 130, clientY: 110 });
    fireEvent.pointerUp(pane, { button: 0, clientX: 130, clientY: 110 });
    expect(renderer.last("orbit")).toEqual([30, 10]);
    expect(selection.get().shapes).toEqual([]);
  });
});

describe("T-VIEW-02 following changes", () => {
  it("T-VIEW-02 fetches only the changed body and keeps the camera", async () => {
    const fake = await openSample();
    const { renderer } = await show(ASSEMBLY);
    expect(bodyCount(renderer.last("setScene"))).toBe(2);
    expect(renderer.count("fit")).toBe(1);

    fake.change("agent", [LENGTHEN_PIN]);
    await settle();
    await settle();

    expect(renderer.count("setScene")).toBe(1);
    expect(renderer.count("updateBodies")).toBe(1);
    expect(bodyCount(renderer.last("updateBodies"))).toBe(1);
    const camera = ["fit", "orbit", "pan", "zoom", "setStandardView", "lookAtPlane"];
    expect(camera.map((name) => renderer.count(name))).toEqual([1, 0, 0, 0, 0, 0]);
  });

  it("T-VIEW-02 asks for nothing when another model changed", async () => {
    const fake = await openSample();
    await show(PART);
    const before = fake.count("scene_changes");
    fake.change("user", [RENAME_PIN]);
    await settle();
    expect(fake.count("scene_changes")).toBe(before);
  });

  it("T-VIEW-02 removes a body that is gone", async () => {
    const fake = await openSample();
    const { renderer } = await show(PART);
    fake.change("user", [REMOVE_PLATE]);
    await settle();
    await settle();
    expect(renderer.last("removeBody")).toEqual([PLATE]);
    expect(renderer.count("updateBodies")).toBe(0);
  });

  it("T-VIEW-02 highlights the selection again after every new picture, because the renderer drops it", async () => {
    const fake = await openSample();
    const { renderer, pane } = await show(PART);
    const pick = { body: PLATE, kind: "face", index: 1 } as const;
    renderer.under = pick;
    clickAt(pane);
    await settle();
    fake.change("agent", [FILL_HOLES]);
    await settle();
    await settle();
    const names = renderer.names();
    expect(renderer.count("updateBodies")).toBe(1);
    expect(names.lastIndexOf("setHighlight")).toBeGreaterThan(names.lastIndexOf("updateBodies"));
    expect(renderer.last("setHighlight")?.[1]).toEqual([pick]);
  });

  it.each(["sceneChanges", "topology"] as const)(
    "T-VIEW-02 selects nothing after a change while the answer to %s is missing",
    async (query) => {
      const fake = await openSample();
      const { renderer, pane } = await show(PART);
      renderer.under = { body: PLATE, kind: "face", index: 1 };
      const answer = holdBack(query);
      fake.change("agent", [FILL_HOLES]);
      await settle();
      await settle();
      clickAt(pane);
      expect(selection.get().shapes).toEqual([]);

      answer();
      await settle();
      clickAt(pane);
      expect(selection.get().shapes).toHaveLength(1);
    },
  );

  it("T-VIEW-02 leaves the highlight alone until the new picture is there", async () => {
    const fake = await openSample();
    const { renderer, pane } = await show(PART);
    renderer.under = { body: PLATE, kind: "face", index: 1 };
    clickAt(pane);
    await settle();
    const before = renderer.count("setHighlight");
    const answer = holdBack("sceneChanges");
    fake.change("agent", [FILL_HOLES]);
    await settle();
    await settle();
    expect(renderer.count("setHighlight")).toBe(before);

    answer();
    await settle();
    const names = renderer.names().filter((name) => name !== "render");
    expect(names.slice(-2)).toEqual(["updateBodies", "setHighlight"]);
  });

  it.each([
    ["another part of the assembly", ASSEMBLY, LENGTHEN_PIN, PLATE_IN_ASSEMBLY],
    ["a part that is not shown", PART, RENAME_PIN, PLATE],
  ])("T-VIEW-02 can still select what stayed the same after a change to %s", async (_, shown, command, body) => {
    const fake = await openSample();
    const { renderer, pane } = await show(shown);
    fake.change("agent", [command]);
    await settle();
    await settle();
    renderer.under = { body, kind: "face", index: 1 };
    clickAt(pane);
    expect(selection.get().shapes).toHaveLength(1);
  });

  it("T-VIEW-02 shows changes in their order when the first answer is late", async () => {
    const fake = await openSample();
    const { renderer } = await show(PART);
    const answer = holdBack("sceneChanges");
    for (const command of [FILL_HOLES, REMOVE_PLATE]) {
      fake.change("agent", [command]);
      await settle();
      await settle();
    }
    expect(renderer.count("removeBody")).toBe(0);

    answer();
    await settle();
    await settle();
    const steps = renderer.names().filter((name) => name === "updateBodies" || name === "removeBody");
    expect(steps).toEqual(["updateBodies", "removeBody"]);
  });

  it.each([
    ["one instance", [IDS.pinInstance]],
    ["the last instance", [IDS.bracketInstance, IDS.pinInstance]],
  ])("T-VIEW-02 drops a selected face when %s is deleted, though the part still has it", async (_, instances) => {
    const fake = await openSample();
    const { renderer, pane } = await show(ASSEMBLY);
    renderer.under = { body: PIN_IN_ASSEMBLY, kind: "face", index: 1 };
    clickAt(pane);
    expect(selection.get().shapes).toHaveLength(1);
    fake.change("user", instances.map(remove));
    await settle();
    await settle();
    expect(selection.get().shapes).toEqual([]);
  });
});

describe("T-VIEW-03 graphics support", () => {
  it("T-VIEW-03 shows the model when the renderer fell back to WebGL2", async () => {
    await openSample();
    const { renderer } = await show(PART, new FakeRenderer("webgl2"));
    expect(renderer.count("setScene")).toBe(1);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("T-VIEW-03 says so when there is neither, and why, and can try again", async () => {
    await openSample();
    const log = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const renderer = new FakeRenderer();
    const create = vi.fn<CreateRenderer>().mockRejectedValueOnce(new Error("no adapter")).mockResolvedValueOnce(renderer);
    await show(PART, renderer, create);
    expect(screen.getByRole("alert").textContent).toContain("The 3D view is not available");
    expect(screen.getByRole("alert").textContent).toContain("No adapter.");
    expect(log).toHaveBeenCalled();

    await tryAgain();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(renderer.count("setScene")).toBe(1);
  });

  it("T-VIEW-03 keeps the last picture when drawing fails, and starts again only when asked to", async () => {
    await openSample();
    const log = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const [broken, next] = [new FakeRenderer(), new FakeRenderer()];
    const create = vi.fn<CreateRenderer>().mockResolvedValueOnce(broken).mockResolvedValueOnce(next);
    const { pane } = await show(PART, broken, create);
    expect(screen.queryByRole("alert")).toBeNull();
    broken.failure = new Error("out of memory");
    fireEvent.keyDown(pane, { key: "ArrowLeft" });
    await settle();
    expect(screen.getByRole("alert").textContent).toContain("Out of memory.");
    expect(log).toHaveBeenCalledTimes(1);

    const calls = broken.calls.length;
    fireEvent.keyDown(pane, { key: "ArrowLeft" });
    await settle();
    expect(broken.calls).toHaveLength(calls);
    expect(broken.isFree).toBe(false);
    const [first] = create.mock.calls[0] ?? [];
    expect(first?.isConnected).toBe(true);

    await tryAgain();
    const [second] = create.mock.calls[1] ?? [];
    expect(second).not.toBe(first);
    expect(broken.isFree).toBe(true);
    expect(next.count("setScene")).toBe(1);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("T-VIEW-03 draws when the renderer asks for it, which is how a lost device makes itself known", async () => {
    await openSample();
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    const renderer = new FakeRenderer();
    const create = vi.fn<CreateRenderer>().mockResolvedValue(renderer);
    await show(PART, renderer, create);
    const redraw = create.mock.calls[0]?.[1];
    const drawn = renderer.count("render");
    redraw?.();
    await settle();
    expect(renderer.count("render")).toBe(drawn + 1);

    renderer.failure = new Error("the graphics device is lost");
    redraw?.();
    await settle();
    expect(screen.getByRole("alert").textContent).toContain("The graphics device is lost.");
  });

  it("T-VIEW-03 follows the scaling of the display, which leaves the size in CSS pixels alone", async () => {
    await openSample();
    const observe = vi.fn();
    let report = () => {};
    class Observer {
      observe = observe;
      disconnect() {}
      constructor(callback: () => void) {
        report = callback;
      }
    }
    vi.stubGlobal("ResizeObserver", Observer);
    vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
    vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
    const { renderer } = await show(PART);
    expect(observe).toHaveBeenCalledWith(expect.any(HTMLCanvasElement), { box: "device-pixel-content-box" });
    vi.stubGlobal("devicePixelRatio", 1.5);
    report();
    expect(renderer.last("resize")).toEqual([800, 600, 1.5]);
  });

  it("T-VIEW-03 moves to a new renderer without touching the old one", async () => {
    await openSample();
    const { renderer, view } = await show(PART);
    const next = new FakeRenderer();
    const create = () => Promise.resolve(next);
    await act(async () => view.rerender(<ViewportPane document={PART} createRenderer={create} />));
    await settle();
    await settle();
    expect(renderer.isFree).toBe(true);
    expect(next.count("setScene")).toBe(1);
  });
});
