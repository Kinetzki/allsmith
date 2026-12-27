import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { settle } from "../../../../test/support/open";
import type { Curve, FailedRun, Measured, Recorded, Runs, ShownCurves, Unit } from "../../../shared/contract";
import { Curves } from "./Curves";
import { keyOf, type Picked, type Point } from "./lines";
import type { Range } from "./range";
import { useSeveral } from "./useSeveral";

/** So wide that there are 600 pixels for the lines, which begin at pixel 68. */
const [LEFT, WIDTH] = [68, 600];

interface Played {
  axis: "s" | null;
  runs: Runs;
  measurements?: Measured[];
  /** The runs that have curves. */
  kept: number[];
  /** What each net does over ten milliseconds, or at rest. */
  nets: Record<string, (place: number, run: number) => number>;
}

const failure = (run: number, name: string, value: number, unit: Unit): FailedRun => ({
  run,
  changed: [{ name, value, unit }],
  error: { code: "NO_SOLUTION", message: "the simulator found no solution at OUT", details: null },
});

const swept = (name: string, unit: Unit, values: number[], failed: number[] = []): Runs => ({
  done: values.length,
  of: values.length,
  failed: failed.length,
  failures: failed.map((run) => failure(run, name, values[run - 1] ?? 0, unit)),
  name,
  unit,
  values: values.map((value, index) => ({ run: index + 1, value, measured: [] })),
});

const ENDS = [5, 3, 1];
const RESISTORS: Played = {
  axis: "s",
  runs: swept("R1", "Ω", [1000, 10_000, 100_000]),
  kept: [1, 2, 3],
  nets: { OUT: (time, run) => (ENDS[run - 1] ?? 0) * 100 * time, IN: () => 5 },
};
const BATTERY: Played = {
  axis: null,
  runs: swept("battery", "V", [6, 3, 4, 5], [4]),
  kept: [1, 2, 3],
  nets: { OUT: (_, run) => [3, 1.5, 2][run - 1] ?? 0 },
};

function playing(simulations: Record<string, Played>) {
  return vi.fn(async (job: string, of: Recorded[], part: Range | null, points: number): Promise<ShownCurves> => {
    const { axis, kept, nets } = simulations[job] as Played;
    const names = Object.keys(nets).filter((net) => of.length === 0 || of.some((one) => keyOf(one) === `net ${net}`));
    const [from, to] = part ?? [0, 0.01];
    const curves = names.flatMap((net) =>
      kept.map((run): Curve => {
        const at = (place: number) => nets[net]?.(place, run) ?? NaN;
        const pointAt = (_: unknown, index: number): Point => {
          const place = from + ((to - from) * index) / (points - 1);
          return [place, at(place)];
        };
        const curve = { run, net, unit: "V" as const };
        if (axis === null) return { ...curve, value: at(0) };
        return { ...curve, points: Array.from({ length: points }, pointAt) };
      }),
    );
    const missing = of.filter((one) => !names.some((net) => keyOf(one) === `net ${net}`));
    return { axis, curves, missing: missing.map((one) => ({ ...one, reason: "it was not recorded" })) };
  });
}

const OUT: Picked[] = [{ net: "OUT", color: 0 }];
const NONE: Measured[] = [];

interface PictureProps {
  ask: ReturnType<typeof playing>;
  job: string;
  played: Played;
  picked: Picked[];
}

function Picture({ ask, job, played, picked }: PictureProps) {
  const several = useSeveral(played.runs, played.measurements ?? NONE);
  return <Curves {...{ ask, job, several, picked }} before={undefined} held={[]} onTakeAway={() => undefined} />;
}

async function show(simulations: Record<string, Played>, picked = OUT) {
  const ask = playing(simulations);
  const element = (job: string) => <Picture {...{ ask, job, picked }} played={simulations[job] as Played} />;
  const view = render(element("job"));
  await settle();
  return {
    ask,
    turnTo: async (job: string) => {
      view.rerender(element(job));
      await settle();
    },
  };
}

/** Whoever waits for it goes on when it is opened. */
function gate() {
  let open = () => {};
  const passed = new Promise<void>((resolve) => (open = resolve));
  return { passed, open: () => open() };
}

const chart = (over = "time") => screen.getByRole("application", { name: `Curves over ${over}` });
const at = (pixel: number, y: number) => ({ clientX: LEFT + pixel, clientY: y });
const click = (pixel: number, y: number) => {
  fireEvent.pointerDown(chart(), { button: 0, ...at(pixel, y) });
  fireEvent.pointerUp(chart(), { button: 0, ...at(pixel, y) });
};
const plain = (text: string | null | undefined) => (text ?? "").replaceAll("\u00a0", " ");
const rows = () =>
  within(screen.getByRole("table"))
    .getAllByRole("row")
    .map((row) => [...row.children].map((cell) => plain(cell.textContent)).filter(Boolean));
const lines = () => [...document.querySelectorAll<SVGPathElement>("path.sm-line")];
const drawn = () => lines().map((line) => plain(line.querySelector("title")?.textContent));
const lineOf = (name: string) => lines().find((line) => plain(line.querySelector("title")?.textContent) === name);
const written = () => [...document.querySelectorAll(".sm-name")].map(({ textContent }) => plain(textContent));
const rowButton = (name: string) => screen.getByRole("button", { name: name.replace(" ", "\u00a0") });

beforeEach(() => {
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(LEFT + WIDTH + 26);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(244);
});

describe("the curves of a sweep", () => {
  it("T-SIMUI-10: are a line for each value, with the value at it and in a row of its own", async () => {
    await show({ job: RESISTORS });
    expect(drawn()).toEqual(["OUT, 1 kΩ", "OUT, 10 kΩ", "OUT, 100 kΩ"]);
    expect(written().toSorted()).toEqual(["1 kΩ", "10 kΩ", "100 kΩ"]);
    expect(rows()).toEqual([["R1", "OUT"], ["1 kΩ"], ["10 kΩ"], ["100 kΩ"]]);
    fireEvent.pointerMove(chart(), at(240, 40));
    expect(rows()).toEqual([
      ["R1 at 4.00 ms", "OUT"],
      ["1 kΩ", "2.0000 V"],
      ["10 kΩ", "1.2000 V"],
      ["100 kΩ", "0.4000 V"],
    ]);
  });

  it("T-SIMUI-10: tell which value has failed, and draw the others", async () => {
    const runs = swept("R1", "Ω", [1000, 0, 100_000], [2]);
    await show({ job: { ...RESISTORS, runs, kept: [1, 3] } });
    expect(rows().slice(1)).toEqual([["1 kΩ"], ["0 Ω", "Failed"], ["100 kΩ"]]);
    expect(drawn()).toEqual(["OUT, 1 kΩ", "OUT, 100 kΩ"]);
  });

  it("are stronger the higher the value, in the color of their net", async () => {
    await show({ job: { ...RESISTORS, runs: swept("R1", "Ω", [10_000, 100_000, 1000]) } });
    const looks = lines().map((line) => [line.getAttribute("stroke"), line.getAttribute("stroke-opacity")]);
    expect(looks).toEqual([["var(--curve-1)", "0.7"], ["var(--curve-1)", "1"], ["var(--curve-1)", "0.4"]]);
  });

  it("let one value stand out, by pointing at its row or by a click on its line", async () => {
    await show({ job: RESISTORS });
    const isBehind = () => ["OUT, 1 kΩ", "OUT, 10 kΩ"].map((name) => lineOf(name)?.getAttribute("stroke-opacity"));
    fireEvent.pointerEnter(rowButton("10 kΩ").closest("tr")!);
    expect(isBehind()).toEqual(["0.25", "0.7"]);
    expect(lines().at(-1)).toBe(lineOf("OUT, 10 kΩ"));
    fireEvent.pointerLeave(rowButton("10 kΩ").closest("tr")!);
    expect(isBehind()).toEqual(["0.4", "0.7"]);

    const marks = () => document.querySelectorAll(".sm-crosshair circle").length;
    fireEvent.pointerMove(chart(), at(240, 40));
    expect(marks()).toBe(3);
    fireEvent.click(rowButton("10 kΩ"));
    expect([isBehind(), rowButton("10 kΩ").getAttribute("aria-pressed")]).toEqual([["0.25", "0.7"], "true"]);
    expect(marks()).toBe(1);
    // At the right end of the picture, OUT is at 5 V with 1 kΩ, a little below the upper edge.
    click(599, 8 + 212 * 0.054);
    expect(rowButton("1 kΩ").getAttribute("aria-pressed")).toBe("true");
    click(599, 8 + 212 * 0.054);
    expect(screen.queryByRole("button", { pressed: true })).toBeNull();
  });

  it("have a column for each net, and say why another one has none", async () => {
    await show({ job: RESISTORS }, [...OUT, { net: "IN", color: 1 }, { net: "GONE", color: 2 }]);
    fireEvent.pointerMove(chart(), at(240, 40));
    expect(rows().slice(0, 2)).toEqual([["R1 at 4.00 ms", "OUT", "IN"], ["1 kΩ", "2.0000 V", "5.0000 V"]]);
    expect(screen.getByText("It was not recorded.").parentElement?.textContent).toBe("GONEIt was not recorded.");
    expect(screen.getAllByRole("button", { name: /^Take/ })).toHaveLength(3);
  });

  it("keep the names of their own runs until those of the next simulation are there", async () => {
    const next = { ...RESISTORS, runs: swept("R1", "Ω", [2000, 20_000]), nets: { OUT: () => 4 }, kept: [1, 2] };
    const { ask, turnTo } = await show({ job: RESISTORS, next });
    fireEvent.pointerMove(chart(), at(240, 40));
    const [whole, picked] = [gate(), gate()];
    const reply = ask.getMockImplementation()!;
    ask.mockImplementation(async (...question) => {
      await (question[1].length === 0 ? whole : picked).passed;
      return reply(...question);
    });
    const before = [rows(), drawn()];
    await turnTo("next");
    expect([rows(), drawn()]).toEqual(before);
    whole.open();
    await settle();
    expect([rows(), drawn()]).toEqual(before);
    picked.open();
    await settle();
    expect(rows().slice(1)).toEqual([["2 kΩ", "4.0000 V"], ["20 kΩ", "4.0000 V"]]);
    expect(drawn()).toEqual(["OUT, 2 kΩ", "OUT, 20 kΩ"]);
  });
});

describe("a sweep at rest", () => {
  it("T-SIMUI-10: is a curve over the values, with a gap where a run has failed", async () => {
    await show({ job: BATTERY });
    expect(chart("battery")).toBeTruthy();
    expect(lineOf("OUT")?.getAttribute("d")?.match(/M/g)).toHaveLength(2);
    expect(document.querySelectorAll(".sm-dot")).toHaveLength(3);
    expect(document.querySelector(".sm-axis-name")?.textContent).toBe("battery");
    // From 2.88 V to 6.12 V on 600 pixels.
    fireEvent.pointerMove(chart("battery"), at(230, 40));
    expect(rows()).toEqual([["Curve", "4 V"], ["OUT", "2.0000 V"]]);
    fireEvent.pointerMove(chart("battery"), at(400, 40));
    expect(rows()).toEqual([["Curve", "5 V"], ["OUT"]]);
    fireEvent.pointerLeave(chart("battery"));
    expect(rows()).toEqual([["Curve", "Value"], ["OUT"]]);
  });

  it("T-SIMUI-10: has the values of its own simulation when others are tried in the next", async () => {
    const halfOf = (values: number[]): Played => ({
      axis: null,
      runs: swept("battery", "V", values),
      kept: values.map((_, index) => index + 1),
      nets: { OUT: (_, run) => (values[run - 1] ?? 0) / 2 },
    });
    const { turnTo } = await show({ job: halfOf([1, 2, 3, 4, 5]), next: halfOf([2, 4, 6, 8, 10]) });
    const middle = () => {
      fireEvent.pointerMove(chart("battery"), at(300, 40));
      return rows();
    };
    expect(middle()).toEqual([["Curve", "3 V"], ["OUT", "1.5000 V"]]);
    await turnTo("next");
    await settle();
    expect(middle()).toEqual([["Curve", "6 V"], ["OUT", "3.0000 V"]]);
  });

  it("T-SIMUI-10: is shown as a whole when something else is tried than before", async () => {
    const next = { ...BATTERY, runs: swept("R1", "Ω", [1000, 2000, 3000]) };
    const { turnTo } = await show({ job: BATTERY, same: BATTERY, next });
    fireEvent.pointerDown(chart("battery"), { button: 0, ...at(100, 40) });
    fireEvent.pointerMove(chart("battery"), { buttons: 1, ...at(300, 40) });
    fireEvent.pointerUp(chart("battery"), { button: 0, ...at(300, 40) });
    await settle();
    const isZoomed = () => screen.queryByRole("button", { name: "Show all values" }) !== null;
    expect(isZoomed()).toBe(true);
    await turnTo("same");
    expect(isZoomed()).toBe(true);
    await turnTo("next");
    await settle();
    expect([chart("R1") !== null, isZoomed()]).toEqual([true, false]);
  });

  it("is read by key, from one value to the next", async () => {
    await show({ job: BATTERY });
    const press = (key: string) => fireEvent.keyDown(chart("battery"), { key });
    press("ArrowRight");
    expect(rows()[0]).toEqual(["Curve", "3 V"]);
    press("ArrowRight");
    press("ArrowRight");
    press("ArrowRight");
    press("ArrowRight");
    expect(rows()).toEqual([["Curve", "6 V"], ["OUT", "3.0000 V"]]);
    press("ArrowLeft");
    expect(rows()[0]).toEqual(["Curve", "5 V"]);
  });
});

describe("the curves of tolerances", () => {
  const rise: Measured = {
    name: "Rise",
    unit: "s",
    spread: { lowest: { value: 1, run: 8 }, highest: { value: 3, run: 9 }, as_drawn: 2, without_value: 0 },
  };
  const top: Measured = {
    name: "Top",
    unit: "V",
    spread: { lowest: { value: 4, run: 9 }, highest: { value: 5, run: 1 }, as_drawn: 5, without_value: 0 },
  };
  const same: Measured = {
    name: "Gain",
    unit: "dB",
    spread: { lowest: { value: 0, run: 1 }, highest: { value: 0, run: 1 }, as_drawn: 0, without_value: 0 },
  };
  const tolerances = { with: 3, without: 0, unreadable: [], influences: [] };
  const runs: Runs = { done: 101, of: 101, failed: 0, failures: [], tolerances };

  it("T-SIMUI-11: are those as drawn and the farthest ones, with what they are the farthest of", async () => {
    await show({ job: { ...RESISTORS, runs, measurements: [rise, same, top], kept: [1, 8, 9] } });
    expect(rows()).toEqual([
      ["Run", "OUT"],
      ['As drawnHighest "Top"'],
      ['Run 8Lowest "Rise"'],
      ['Run 9Highest "Rise", lowest "Top"'],
    ]);
    expect(drawn()).toEqual(["OUT, As drawn", "OUT, Run 8", "OUT, Run 9"]);
  });

  it("T-SIMUI-11: are the values as drawn at rest", async () => {
    await show({ job: { ...BATTERY, runs, measurements: [rise], kept: [1, 8, 9] } });
    expect(rows()).toEqual([["Net or pin", "As drawn"], ["OUT", "3 V"]]);
  });
});
