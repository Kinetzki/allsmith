import { beforeEach, describe, expect, it, vi } from "vitest";

import { FakeFlatRenderer } from "../../../test/support/fakeFlatRenderer";
import { UPRIGHT } from "./hold";
import { Overlay } from "./Overlay";
import type { Color, Look, Stroke } from "./tool";

const RED: Color = [200, 0, 0, 255];
const BLUE: Color = [0, 0, 200, 255];

const carrying = (what: string[] | Uint8Array, by: [number, number] = [0, 0]): Look => ({
  carried: { what, by, hold: UPRIGHT, around: [5, 6] },
});
const stroke = (to: number, color: Color): Stroke => ({ from: [0, 0], to: [to, 0], width: 0.5, color });

let renderer: FakeFlatRenderer;
let overlay: Overlay;
const onChange = vi.fn();
/** What the renderer was told about the preview. */
const told = () => renderer.calls.map(({ name, args }) => [name, ...args]);

beforeEach(() => {
  renderer = new FakeFlatRenderer();
  overlay = new Overlay(() => renderer, onChange);
});

/** Drops something, and gives what lets the app answer. */
function drop(look: Look): (revision: number | undefined) => Promise<void> {
  let resolve: (revision: number | undefined) => void = () => undefined;
  const promise = new Promise<number | undefined>((answer) => (resolve = answer));
  overlay.keep(look, promise);
  overlay.show({});
  return async (revision) => {
    resolve(revision);
    await promise;
  };
}

describe("what a tool shows", () => {
  it("is lifted once, and then only follows the pointer", () => {
    const items = ["unit:a:1"];
    overlay.show(carrying(items, [1, 0]));
    overlay.show({ carried: { what: items, by: [2, 0], hold: { degrees: 90, mirrored: true }, around: [5, 6] } });
    expect(told()).toEqual([
      ["lift", items],
      ["placePreview", 1, 0, 0, false, 5, 6],
      ["placePreview", 2, 0, 90, true, 5, 6],
    ]);
  });

  it("gives way to something else, and goes back when nothing is carried any more", () => {
    const picture = new TextEncoder().encode("{}");
    overlay.show(carrying(["unit:a:1"]));
    overlay.show(carrying(picture));
    overlay.show({});
    overlay.show({});
    expect(renderer.names()).toEqual(["lift", "placePreview", "clearPreview", "setPreview", "placePreview", "clearPreview"]);
  });

  it("is only copied when it stays where it is as well", () => {
    const items = ["unit:a:1"];
    const copies = (x: number): Look => ({ carried: { what: items, isCopy: true, by: [x, 0], hold: UPRIGHT, around: [5, 6] } });
    overlay.show(copies(1));
    overlay.show(copies(2));
    expect(told()).toEqual([
      ["copy", items],
      ["placePreview", 1, 0, 0, false, 5, 6],
      ["placePreview", 2, 0, 0, false, 5, 6],
    ]);
  });

  it("can be dropped even when its picture is damaged", () => {
    const error = vi.spyOn(console, "error").mockImplementation(() => undefined);
    overlay.show(carrying(new TextEncoder().encode("damaged"), [1, 2]));
    expect(error).toHaveBeenCalledOnce();
    expect(renderer.last("placePreview")).toEqual([1, 2, 0, false, 5, 6]);
  });

  it("has its lines in groups of one colour", () => {
    overlay.show({ strokes: [stroke(1, RED), stroke(2, BLUE), stroke(3, RED)] });
    expect(renderer.last("setGuides")).toEqual([
      new Uint8Array([...RED, ...BLUE]),
      new Uint32Array([2, 1]),
      new Float32Array([0, 0, 1, 0, 0.5, 0, 0, 3, 0, 0.5, 0, 0, 2, 0, 0.5]),
    ]);
    overlay.show({});
    expect(renderer.last("setGuides")).toEqual([new Uint8Array(), new Uint32Array(), new Float32Array()]);
    overlay.show({});
    expect(renderer.count("setGuides")).toBe(2);
  });
});

describe("what was dropped", () => {
  it("stays until the picture has the change", async () => {
    const answer = drop(carrying(["unit:a:1"], [1, 0]));
    overlay.follow(6);
    await answer(7);
    expect(renderer.preview).toEqual(["unit:a:1"]);
    overlay.follow(6);
    expect(renderer.preview).toEqual(["unit:a:1"]);
    overlay.follow(7);
    expect(renderer.preview).toBeUndefined();
  });

  it("goes with a picture that has later changes as well", async () => {
    await drop(carrying(["unit:a:1"]))(7);
    overlay.follow(9);
    expect(renderer.preview).toBeUndefined();
  });

  it("goes at once when the picture was faster than the answer", async () => {
    const answer = drop(carrying(["unit:a:1"]));
    overlay.follow(7);
    await answer(7);
    expect(renderer.preview).toBeUndefined();
  });

  it("goes at once when the change was refused", async () => {
    await drop(carrying(["unit:a:1"]))(undefined);
    expect(renderer.preview).toBeUndefined();
  });

  it("goes when no new picture can come", async () => {
    await drop(carrying(["unit:a:1"]))(7);
    overlay.giveUp();
    expect(renderer.preview).toBeUndefined();
  });

  it("goes before whatever follows the pointer next, while all lines are seen together", async () => {
    const answer = drop({ ...carrying(["unit:a:1"]), strokes: [stroke(1, RED)] });
    overlay.show({ ...carrying(["unit:b:1"]), strokes: [stroke(2, RED)] });
    expect(renderer.preview).toEqual(["unit:a:1"]);
    expect(renderer.last("setGuides")?.[1]).toEqual(new Uint32Array([2]));
    await answer(7);
    overlay.follow(7);
    expect(renderer.preview).toEqual(["unit:b:1"]);
    expect(renderer.last("setGuides")?.[1]).toEqual(new Uint32Array([1]));
  });

  it("is forgotten with the page", async () => {
    const answer = drop({ ...carrying(["unit:a:1"]), words: [{ text: "A", at: [0, 0], turn: 0, isAbove: true, size: 1, color: RED }] });
    overlay.forget();
    expect(overlay.words).toEqual([]);
    const before = renderer.calls.length;
    await answer(7);
    overlay.follow(7);
    expect(renderer.calls).toHaveLength(before);
  });
});
