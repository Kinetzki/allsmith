import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { ITEMS } from "../../../test/support/electronics";
import { FakeFlatRenderer, sceneOf } from "../../../test/support/fakeFlatRenderer";
import { click, drawAtOnce, lendRenderer, openElectronics, picture } from "../../../test/support/flat";
import { ADD_R3, asked, BOARD, PAGE, Pane, show, showLater } from "../../../test/support/flatPane";
import { submit } from "../../../test/support/form";
import { changeAs, settle } from "../../../test/support/open";
import { createWasmFlatRenderer } from "../renderer/wasm";
import { itemSelection, type Place, showItems } from "../state/itemSelection";

const FROM_BEHIND = { ...BOARD, view: { ...BOARD.view, top: "B.Cu" } };
const OTHER_PAGE = { ...PAGE, page: ITEMS.powerPage };

describe("the camera", () => {
  it("stays where it is after changes and with other layers, and starts anew only for something else", async () => {
    const { fake, renderer, view } = await show(BOARD);
    await changeAs(fake, "agent", [ADD_R3]);
    view.rerender(<Pane request={FROM_BEHIND} />);
    await settle();
    expect(asked(fake).at(-1)).toEqual({ request: FROM_BEHIND, known: { picture: "1" } });
    // A renderer shows all of the first scene after it was cleared, and keeps the camera for the others.
    const moves = ["clear", "fit", "show", "pan", "zoom"];
    expect(moves.map((name) => renderer.count(name))).toEqual([1, 0, 0, 0, 0]);

    view.rerender(<Pane request={PAGE} />);
    await settle();
    expect(moves.map((name) => renderer.count(name))).toEqual([2, 0, 0, 0, 0]);
  });

  it.each([
    ["the wheel", () => fireEvent.wheel(picture(), { deltaY: -200, clientX: 300, clientY: 150 })],
    ["an arrow key", () => fireEvent.keyDown(picture(), { key: "ArrowLeft" })],
    ["a look at a component", () => act(() => showItems(["wire:a"], { at: [10, 10], radius: 5 }))],
  ])("T-SHELL-12 keeps all of a page in view in a pane of another size, until it is moved by %s", async (_, move) => {
    let report = () => {};
    class Observer {
      observe() {}
      disconnect() {}
      constructor(callback: () => void) {
        report = callback;
      }
    }
    vi.stubGlobal("ResizeObserver", Observer);
    vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
    const height = vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
    const { renderer } = await show();
    const afterResizing = (to: number) => {
      const before = renderer.names().length;
      height.mockReturnValue(to);
      report();
      return renderer.names().slice(before);
    };
    expect(afterResizing(300)).toEqual(["resize", "fit"]);
    move();
    expect(afterResizing(400)).toEqual(["resize"]);
    fireEvent.keyDown(picture(), { key: "f" });
    expect(afterResizing(500)).toEqual(["resize", "fit"]);
  });

  it.each([
    ["the right button", { button: 2 }],
    ["the middle button", { button: 1 }],
    ["Shift", { button: 0, shiftKey: true }],
  ])("moves with a drag with %s", async (_, start) => {
    const { renderer } = await show();
    fireEvent.pointerDown(picture(), { ...start, clientX: 100, clientY: 100 });
    fireEvent.pointerMove(picture(), { clientX: 130, clientY: 110 });
    fireEvent.pointerUp(picture(), { ...start, clientX: 130, clientY: 110 });
    expect(renderer.last("pan")).toEqual([30, 10]);
    expect(itemSelection.get().selected).toEqual([]);
  });

  it("does nothing with a plain drag, not even select", async () => {
    const { renderer } = await show();
    renderer.under = ["wire:a"];
    fireEvent.pointerDown(picture(), { button: 0, clientX: 100, clientY: 100 });
    fireEvent.pointerMove(picture(), { clientX: 130, clientY: 110 });
    fireEvent.pointerUp(picture(), { button: 0, clientX: 130, clientY: 110 });
    expect(renderer.count("pan")).toBe(0);
    expect(itemSelection.get().selected).toEqual([]);
  });

  it("zooms at the pointer with the wheel", async () => {
    const { renderer } = await show();
    fireEvent.wheel(picture(), { deltaY: -200, clientX: 300, clientY: 150 });
    const [factor, ...at] = renderer.last("zoom") ?? [];
    expect(factor).toBeCloseTo(1.34986, 5);
    expect(at).toEqual([300, 150]);
  });

  it.each([
    ["f", "fit", []],
    ["F", "fit", []],
    ["ArrowLeft", "pan", [-24, 0]],
    ["ArrowDown", "pan", [0, 24]],
  ])("follows the key %s", async (key, call, args) => {
    const { renderer } = await show();
    fireEvent.keyDown(picture(), { key });
    expect(renderer.last(call)).toEqual(args);
  });

  it("zooms in and out at the middle with plus and minus", async () => {
    vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(800);
    vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(600);
    const { renderer } = await show();
    fireEvent.keyDown(picture(), { key: "+" });
    expect(renderer.last("zoom")).toEqual([1.2, 400, 300]);
    fireEvent.keyDown(picture(), { key: "-" });
    expect(renderer.last("zoom")).toEqual([1 / 1.2, 400, 300]);
  });

  it("shows everything again at a press of the button", async () => {
    const { renderer } = await show(BOARD);
    await submit("Fit the board in the window");
    expect(renderer.count("fit")).toBe(1);
  });

  it("draws nothing before the first picture, which would only be a white flash", async () => {
    const { renderer, answer } = await showLater();
    fireEvent.pointerMove(picture(), { clientX: 100, clientY: 100 });
    expect(renderer.count("render")).toBe(0);
    await answer();
    expect(renderer.names().slice(-2)).toEqual(["update", "render"]);
  });

  it("is told of once for several moves, and draws nothing without one", async () => {
    const { renderer } = await show();
    const drawn = renderer.count("render");
    await settle();
    expect(renderer.count("render")).toBe(drawn);
    const request = vi.spyOn(window, "requestAnimationFrame").mockReturnValue(1).mockClear();
    for (const key of ["ArrowLeft", "f", "+"]) fireEvent.keyDown(picture(), { key });
    expect(request).toHaveBeenCalledTimes(1);
  });
});

describe("a place that is looked for", () => {
  const PLACE: Place = { at: [10, 20], radius: 5 };
  const CLOSE: Place = { ...PLACE, isClose: true };
  const look = (place: Place) => act(() => showItems(["wire:a"], place));

  it.each([
    ["farther", 1 / 4],
    ["nearer", 200],
  ])("is come close to, from %s away as well", async (_, factor) => {
    const { renderer } = await show();
    renderer.zoom(factor, 400, 300);
    look(CLOSE);
    expect(renderer.sight).toEqual({ at: [10, 20], reach: 5 });
  });

  it("only comes into view when that is enough", async () => {
    const { renderer } = await show();
    look(PLACE);
    expect(renderer.sight).toEqual({ at: [10, 20], reach: 100 });
  });

  it("waits for the picture", async () => {
    const { renderer, answer } = await showLater();
    look(CLOSE);
    await answer();
    expect(renderer.sight).toEqual({ at: [10, 20], reach: 5 });
    expect(renderer.names().at(-1)).toBe("render");
  });

  it("is forgotten when the user wants to see everything before the picture is there", async () => {
    const { renderer, answer } = await showLater();
    look(CLOSE);
    fireEvent.keyDown(picture(), { key: "f" });
    await answer();
    expect(renderer.sight.reach).toBe(100);
  });

  it("is forgotten when another page is opened before the picture is there", async () => {
    const { fake, renderer, view, answer } = await showLater();
    fake.flatScenes.set(ITEMS.powerPage, sceneOf({ power: "1" }));
    look(CLOSE);
    view.rerender(<Pane request={OTHER_PAGE} />);
    await answer();
    await answer();
    expect(renderer.marks()).toEqual({ power: "1" });
    expect(renderer.sight.reach).toBe(100);
  });
});

describe("the pointer", () => {
  it.each([
    ["millimeters", "127, 25.4\u00a0mm"],
    ["inches", "5, 1\u00a0in"],
  ] as const)("shows where it is, in %s", async (units, place) => {
    await show(PAGE, (project) => (project.units = units));
    fireEvent.pointerMove(picture(), { clientX: 635, clientY: 473 });
    expect(picture().textContent).toBe(place);
    fireEvent.pointerLeave(picture());
    expect(picture().textContent).toBe("");
  });

  it("shows no place as long as there is no picture", async () => {
    const { answer } = await showLater();
    fireEvent.pointerMove(picture(), { clientX: 635, clientY: 473 });
    expect(picture().textContent).toBe("");
    await answer();
    expect(picture().textContent).toBe("127, 25.4\u00a0mm");
  });

  it("highlights the uppermost item, and nothing that the project no longer has", async () => {
    const { renderer } = await show();
    renderer.under = ["wire:b", "wire:a"];
    fireEvent.pointerMove(picture(), { clientX: 100, clientY: 100 });
    expect(renderer.last("setHighlight")).toEqual(["wire:b", []]);
    renderer.under = ["wire:gone"];
    fireEvent.pointerMove(picture(), { clientX: 101, clientY: 100 });
    expect(renderer.last("setHighlight")).toEqual([undefined, []]);
  });

  it("T-BOARDUI-43 finds what lies below a line that is no thing of the project", async () => {
    const { renderer } = await show();
    renderer.under = ["open:GND", "wire:a"];
    fireEvent.pointerMove(picture(), { clientX: 100, clientY: 100 });
    expect(renderer.last("setHighlight")).toEqual(["wire:a", []]);
  });

  it("T-BOARDUI-43 keeps lit what is meant, also on another page, until nothing is meant any more", async () => {
    const { renderer, view } = await show();
    const lit = ["wire:a", "open:GND"];
    view.rerender(<Pane request={PAGE} lit={lit} />);
    expect(renderer.last("setLit")).toEqual([lit]);
    view.rerender(<Pane request={OTHER_PAGE} lit={lit} />);
    expect(renderer.names().lastIndexOf("setLit")).toBeGreaterThan(renderer.names().lastIndexOf("clear"));
    expect(renderer.last("setLit")).toEqual([lit]);
    view.rerender(<Pane request={OTHER_PAGE} />);
    expect(renderer.last("setLit")).toEqual([[]]);
  });

  it("selects what is clicked, and nothing with a click beside everything", async () => {
    const { renderer } = await show();
    await click(renderer, "wire:a");
    expect(renderer.last("setHighlight")?.[1]).toEqual(["wire:a"]);
    await click(renderer, "wire:b");
    expect(renderer.last("setHighlight")?.[1]).toEqual(["wire:b"]);
    await click(renderer, undefined);
    expect(renderer.last("setHighlight")?.[1]).toEqual([]);
  });

  it.each(["ctrlKey", "shiftKey"])("adds with %s, and takes away what was selected already", async (key) => {
    const { renderer } = await show();
    await click(renderer, "wire:a");
    await click(renderer, "wire:b", { [key]: true });
    expect(itemSelection.get().selected).toEqual(["wire:a", "wire:b"]);
    await click(renderer, undefined, { [key]: true });
    expect(itemSelection.get().selected).toEqual(["wire:a", "wire:b"]);
    await click(renderer, "wire:a", { [key]: true });
    expect(itemSelection.get().selected).toEqual(["wire:b"]);
  });

  it("keeps the selection as long as the project has the item", async () => {
    const { fake, renderer, view } = await show();
    await click(renderer, "wire:a");
    await click(renderer, "wire:b", { ctrlKey: true });
    await changeAs(fake, "agent", [ADD_R3]);
    expect(itemSelection.get().selected).toEqual(["wire:a", "wire:b"]);
    view.rerender(<Pane request={PAGE} items={["wire:b"]} />);
    expect(renderer.last("setHighlight")?.[1]).toEqual(["wire:b"]);
  });
});

describe("without a renderer", () => {
  it("says so and why, and can try again", async () => {
    drawAtOnce();
    const log = vi.spyOn(console, "error").mockImplementation(() => undefined);
    await openElectronics();
    render(<Pane request={PAGE} />);
    await settle();
    const message = screen.getByRole("alert").textContent;
    expect(message).toContain("The view is not available");
    expect(message).toContain("There is no graphics device in a test.");
    expect(log).toHaveBeenCalledTimes(1);

    const renderer = lendRenderer();
    await submit("Try again");
    await settle();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(renderer.count("update")).toBe(1);
  });

  it("keeps the last picture when drawing fails, and loads everything into a new one when asked to", async () => {
    const { fake, renderer: broken } = await show();
    vi.spyOn(console, "error").mockImplementation(() => undefined);
    broken.failure = new Error("out of memory");
    fireEvent.keyDown(picture(), { key: "ArrowLeft" });
    await settle();
    expect(screen.getByRole("alert").textContent).toBe(
      "The view stopped, so this picture may be out of date. Out of memory.",
    );
    expect(broken.isFree).toBe(false);

    const next = lendRenderer();
    await submit("Try again");
    await settle();
    expect(broken.isFree).toBe(true);
    expect(next.marks()).toEqual({ picture: "1" });
    expect(asked(fake).map(({ known }) => known)).toEqual([{}, {}]);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("draws when the renderer asks for it, which is how a lost device makes itself known", async () => {
    const { renderer } = await show();
    const drawn = renderer.count("render");
    act(() => vi.mocked(createWasmFlatRenderer).mock.lastCall?.[1]());
    await settle();
    expect(renderer.count("render")).toBe(drawn + 1);
  });

  it("works with WebGL2 just the same", async () => {
    drawAtOnce();
    const renderer = lendRenderer(new FakeFlatRenderer("webgl2"));
    await openElectronics();
    render(<Pane request={PAGE} />);
    await settle();
    await settle();
    expect(renderer.count("update")).toBe(1);
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
