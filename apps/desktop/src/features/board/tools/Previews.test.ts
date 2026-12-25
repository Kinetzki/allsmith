import { beforeEach, describe, expect, it } from "vitest";

import { Previews } from "./Previews";

/** Answers of the app that the test lets through one by one. */
let waiting: { question: string; answer(preview: string): void; refuse(cause: Error): void }[];
let shown: string[];
let failures: unknown[];
let previews: Previews<string, string>;

const settle = () => new Promise((resolve) => setTimeout(resolve, 0));
const asked = () => waiting.map(({ question }) => question);
async function answer(preview: string): Promise<void> {
  waiting.shift()?.answer(preview);
  await settle();
}

beforeEach(() => {
  waiting = [];
  shown = [];
  failures = [];
  previews = new Previews({
    ask: (question) => new Promise((resolve, reject) => waiting.push({ question, answer: resolve, refuse: reject })),
    isSame: (a, b) => a === b,
    show: (preview) => shown.push(preview),
    fail: (cause) => failures.push(cause),
  });
});

describe("previews of what a click would do", () => {
  it("are asked for one at a time, and then for the latest place", async () => {
    for (const place of ["a", "b", "c"]) previews.follow(place);
    expect(asked()).toEqual(["a"]);
    await answer("A");
    expect([shown, asked()]).toEqual([["A"], ["c"]]);
    await answer("C");
    expect([shown, asked()]).toEqual([["A", "C"], []]);
  });

  it("are not asked for twice", async () => {
    previews.follow("a");
    await answer("A");
    previews.follow("a");
    expect(asked()).toEqual([]);
    expect(await previews.exactly("a")).toBe("A");
    expect(asked()).toEqual([]);
  });

  it("are thrown away when they are older than a click", async () => {
    previews.follow("a");
    const exact = previews.pausedWhile(() => previews.exactly("b"));
    await settle();
    // The app is asked one thing at a time, so the click waits for the old answer, but nobody sees it.
    expect(asked()).toEqual(["a"]);
    await answer("A");
    expect([shown, asked()]).toEqual([[], ["b"]]);
    await answer("B");
    expect(await exact).toBe("B");
    expect(shown).toEqual(["B"]);
  });

  it("wait until a click is done, and then are asked for anew", async () => {
    previews.follow("a");
    await answer("A");
    let finish = () => undefined as void;
    void previews.pausedWhile(async () => {
      await new Promise<void>((resolve) => (finish = resolve));
      previews.outdate();
    });
    previews.follow("b");
    previews.follow("a");
    expect(asked()).toEqual([]);
    finish();
    await settle();
    expect(asked()).toEqual(["a"]);
  });

  it("tell about a failure once, and go on with the next place", async () => {
    previews.follow("a");
    waiting.shift()?.refuse(new Error("no board"));
    await settle();
    previews.follow("a");
    expect([failures, asked()]).toEqual([[new Error("no board")], []]);
    previews.follow("b");
    await answer("B");
    expect(shown).toEqual(["B"]);
  });
});
