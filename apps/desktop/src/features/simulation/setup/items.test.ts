import { act, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { testSetup } from "../../../../test/support/simulation";
import { placeNow, useKeys, useOpened } from "./items";

describe("an item that the user has seen", () => {
  it.each([
    ["is still there", "b", ["a", "b", "c"], ["a", "b", "c"], 1],
    ["has moved up", "b", ["a", "b", "c"], ["b", "c"], 0],
    ["has another name", "b", ["a", "b", "c"], ["a", "battery", "c"], 1],
    ["is gone, and the next one has moved up", "b", ["a", "b", "c"], ["a", "c"], undefined],
    ["was the last and is gone", "c", ["a", "b", "c"], ["a", "b"], undefined],
  ])("%s", (_, name, seen, now, place) => {
    expect(placeNow(name, seen, now)).toBe(place);
  });
});

describe("the keys of items", () => {
  it("T-SIMUI-06: stay under a new name, and go with their item", () => {
    const initialProps = { names: ["a", "b", "c"] };
    const { result, rerender } = renderHook(({ names }) => useKeys(names), { initialProps });
    const [a, b, c] = result.current;
    rerender({ names: ["a", "battery", "c"] });
    expect(result.current).toEqual([a, b, c]);
    rerender({ names: ["battery", "c"] });
    expect(result.current).toEqual([b, c]);
    rerender({ names: ["battery", "c", "b"] });
    expect(result.current.slice(0, 2)).toEqual([b, c]);
    expect(new Set(result.current).size).toBe(3);
  });
});

describe("what is open in a test setup", () => {
  const loads = (...names: string[]) =>
    testSetup({ loads: names.map((name) => ({ name, plus: { net: "LED" }, minus: null, draws: { current: 1 } })) });

  it("T-SIMUI-06: follows its item, and is closed when that is gone", () => {
    const { result, rerender } = renderHook(({ setup }) => useOpened(setup), {
      initialProps: { setup: loads("a", "b") },
    });
    act(() => result.current[1]({ list: "loads", name: "b" }));
    rerender({ setup: loads("b") });
    expect(result.current[0]).toEqual({ list: "loads", name: "b" });
    rerender({ setup: loads("motor") });
    expect(result.current[0]).toEqual({ list: "loads", name: "motor" });
    rerender({ setup: loads() });
    expect(result.current[0]).toBeUndefined();
  });

  it("T-SIMUI-06: stays when it is the question for a new one", () => {
    const { result, rerender } = renderHook(({ setup }) => useOpened(setup), { initialProps: { setup: loads("a") } });
    act(() => result.current[1]({ list: "loads", name: null }));
    rerender({ setup: loads() });
    expect(result.current[0]).toEqual({ list: "loads", name: null });
  });
});
