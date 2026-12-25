import { fireEvent } from "@testing-library/react";

import type { Vec2 } from "../../src/shared/geometry/vector";
import { type FakeFlatRenderer, pixelOf } from "./fakeFlatRenderer";
import { picture } from "./flat";
import { settle } from "./open";

/** A mouse over the picture, in places of the page. `item` is what the renderer finds there. */
export function mouseOver(renderer: FakeFlatRenderer) {
  const find = (item: string | undefined) => (renderer.under = item ? [item] : []);
  const mouse = {
    move(to: Vec2, item?: string) {
      find(item);
      fireEvent.pointerMove(picture(), pixelOf(to));
    },
    /** `count` is 2 for the second press of a double click. */
    press(at: Vec2, item?: string, count = 1, keys: object = {}) {
      find(item);
      const init = { button: 0, ...pixelOf(at), ...keys };
      fireEvent.pointerDown(picture(), init);
      fireEvent.mouseDown(picture(), { ...init, detail: count });
    },
    /** Moves with the left button held down. */
    pull(to: Vec2) {
      fireEvent.pointerMove(picture(), { buttons: 1, ...pixelOf(to) });
    },
    async release(at: Vec2, keys: object = {}) {
      fireEvent.pointerUp(picture(), { button: 0, ...pixelOf(at), ...keys });
      await settle();
    },
    async click(at: Vec2, item?: string, keys?: object) {
      mouse.move(at, item);
      mouse.press(at, item, 1, keys);
      await mouse.release(at, keys);
    },
    async doubleClick(at: Vec2, item?: string) {
      await mouse.click(at, item);
      mouse.press(at, item, 2);
      await mouse.release(at);
      fireEvent.doubleClick(picture(), pixelOf(at));
      await settle();
    },
    async drag(from: Vec2, to: Vec2, item?: string) {
      mouse.press(from, item);
      mouse.pull(to);
      await mouse.release(to);
    },
  };
  return mouse;
}

/** Presses a key while the page has the focus. */
export async function key(name: string, init: object = {}): Promise<void> {
  fireEvent.keyDown(picture(), { key: name, ...init });
  await settle();
}
