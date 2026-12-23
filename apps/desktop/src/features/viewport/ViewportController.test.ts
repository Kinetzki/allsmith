import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { FakeRenderer } from "../../../test/support/fakeRenderer";
import { openSample } from "../../../test/support/open";
import { IDS } from "../../dev/sample";
import type { Vec3 } from "../../shared/geometry/vector";
import { ViewportController } from "./ViewportController";

const PLANE = { origin: [0, 0, 0], x: [1, 0, 0], y: [0, 1, 0], normal: [0, 0, 1] } satisfies Record<string, Vec3>;

let frames: FrameRequestCallback[] = [];
const drawFrames = () => {
  const waiting = frames;
  frames = [];
  for (const draw of waiting) draw(0);
};

beforeEach(() => {
  frames = [];
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((draw) => frames.push(draw));
});

afterEach(() => vi.restoreAllMocks());

function start(renderer = new FakeRenderer()) {
  const onLost = vi.fn();
  const controller = new ViewportController(renderer, onLost);
  controller.resize(800, 600, 1);
  drawFrames();
  return { renderer, controller, onLost };
}

describe("ViewportController", () => {
  it("draws once for several changes, and never without one", () => {
    const { renderer, controller } = start();
    const before = renderer.count("render");
    drawFrames();
    expect(renderer.count("render")).toBe(before);
    controller.orbit(5, 0);
    controller.pan(0, 5);
    controller.zoom(2);
    drawFrames();
    expect(renderer.count("render")).toBe(before + 1);
  });

  it("does not touch a renderer that was freed, not even when an answer arrives late", async () => {
    await openSample();
    const { renderer, controller, onLost } = start();
    const showing = controller.show({ type: "part", id: IDS.bracket });
    controller.orbit(1, 1);
    controller.dispose();
    await expect(showing).resolves.toBeDefined();
    controller.resize(400, 300, 1);
    controller.highlight(undefined, []);
    controller.fit();
    controller.lookAt({ plane: PLANE, around: [] });
    expect(controller.pick(1, 1)).toBeUndefined();
    drawFrames();
    expect(renderer.count("setScene")).toBe(0);
    expect(onLost).not.toHaveBeenCalled();
    expect(() => controller.dispose()).not.toThrow();
  });

  it("matches a topology only when no change can lie between it and the picture", async () => {
    const fake = await openSample();
    const { controller } = start();
    const model = { type: "part", id: IDS.bracket } as const;
    controller.noteChange(1, true);
    expect(controller.matches(1)).toBe(false);
    await controller.show(model);
    expect(controller.matches(1)).toBe(true);
    expect(controller.matches(undefined)).toBe(false);

    expect(controller.matches(2)).toBe(false);
    controller.noteChange(2, false);
    expect(controller.matches(2)).toBe(true);

    controller.noteChange(3, true);
    expect(controller.matches(3)).toBe(false);
    fake.revision = 4;
    await controller.show(model);
    expect(controller.matches(3)).toBe(false);
    controller.noteChange(4, true);
    expect(controller.matches(4)).toBe(true);
  });

  it("leaves a standard view to the renderer, which already fits the model", () => {
    const { renderer, controller } = start();
    controller.setStandardView("top");
    expect(renderer.last("setStandardView")).toEqual(["top"]);
    expect(renderer.count("fit")).toBe(0);
  });

  it("brings the geometry of a sketch into the middle of the window", () => {
    const { renderer, controller } = start();
    // One millimetre is 5 pixels, so these points span 400 by 200 pixels from the window's middle.
    controller.lookAt({ plane: PLANE, around: [[0, 0, 0], [80, 40, 0]] });
    const [right, down] = renderer.last("pan") as number[];
    expect(right).toBeCloseTo(-200, 3);
    expect(down).toBeCloseTo(100, 3);
    const [factor, x, y] = renderer.last("zoom") as number[];
    expect(factor).toBeCloseTo(1.2, 3);
    expect([x, y]).toEqual([400, 300]);
  });
});
