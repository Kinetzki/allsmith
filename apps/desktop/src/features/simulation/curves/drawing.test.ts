import { describe, expect, it } from "vitest";

import type { Unit } from "../../../shared/contract";
import { labelsOf } from "./labels";
import { extremesOf, heightOf, type Line, pathOf, type Point, valueAt } from "./lines";
import { nearestTo, nextTo } from "./place";
import { around, type Axis, axisFor, covers, moved, type Range, scaleOf, widened, within, zoomed } from "./range";
import { lineAt, stripsOf } from "./strips";
import { ticksOf } from "./ticks";
import { partFor, pointsFor } from "./useRunCurves";

const line = (unit: Unit, points: Point[]): Line => ({ of: { net: "OUT", color: 0 }, unit, points });
/** One of several runs, the strongest of which is the last. */
const inRun = (run: number, points: Point[], net = "OUT"): Line => ({
  of: { net, color: 0 },
  unit: "V",
  points,
  run: { run, name: `Run ${run}`, hasFailed: false, strength: run / 10 },
});
const labels = (axis: Axis, range: Range, most: number) =>
  ticksOf(axis, range, most).map(({ label }) => label.replaceAll("\u00a0", " "));

describe("numbers along an axis", () => {
  it.each([
    ["s", [0, 0.01], 6, ["0 ms", "2 ms", "4 ms", "6 ms", "8 ms", "10 ms"]],
    ["s", [0.0039, 0.00411], 5, ["3.90 ms", "3.95 ms", "4.00 ms", "4.05 ms", "4.10 ms"]],
    ["V", [-0.3, 5.3], 4, ["0 V", "2 V", "4 V"]],
    ["dB", [-83, 14], 4, ["-80 dB", "-40 dB", "0 dB"]],
    ["dB", [-0.8, 0.8], 4, ["-0.5 dB", "0.0 dB", "0.5 dB"]],
    ["°", [-190, 10], 4, ["-180°", "-90°", "0°"]],
    ["V", [-0.2, 5.3], 1, ["0 V", "5 V"]],
    ["V", [0.1, 1.9], 3, ["0.5 V", "1.0 V", "1.5 V"]],
    ["V", [0.1, 1.9], 2, ["0.5 V", "1.5 V"]],
    ["s", [0.001, 0.08], 3, ["40 ms", "80 ms"]],
    ["V", [-49, 49], 2, ["-40 V", "0 V", "40 V"]],
    ["dB", [-27, -3], 2, ["-20 dB", "-10 dB"]],
    ["Hz", [10, 1e6], 8, ["10 Hz", "100 Hz", "1 kHz", "10 kHz", "100 kHz", "1 MHz"]],
    ["Hz", [10, 1e6], 3, ["10 Hz", "1 kHz", "100 kHz"]],
    ["Hz", [20, 300], 6, ["20 Hz", "50 Hz", "100 Hz", "200 Hz"]],
    ["Hz", [1000, 1400], 5, ["1.0 kHz", "1.1 kHz", "1.2 kHz", "1.3 kHz", "1.4 kHz"]],
    ["Hz", [150, 600], 5, ["200 Hz", "300 Hz", "400 Hz", "500 Hz", "600 Hz"]],
    ["°C", [-45, 90], 3, ["0 °C", "50 °C"]],
    [{ tenfold: "Ω" }, [2000, 52_000], 5, ["2 kΩ", "5 kΩ", "10 kΩ", "20 kΩ", "50 kΩ"]],
    [{ tenfold: "Ω" }, [2000, 52_000], 3, ["3 kΩ", "10 kΩ", "30 kΩ"]],
    [{ tenfold: "Ω" }, [90, 110_000], 5, ["100 Ω", "1 kΩ", "10 kΩ", "100 kΩ"]],
    [{ tenfold: "Ω" }, [6, 9000], 3, ["10 Ω", "100 Ω", "1 kΩ"]],
    [{ tenfold: "Ω" }, [6, 60_000], 3, ["10 Ω", "1 kΩ"]],
    [{ tenfold: "Ω" }, [1, 1e8], 5, ["1 Ω", "100 Ω", "10 kΩ", "1 MΩ", "100 MΩ"]],
    ["Hz", [10, 1e6], 1, ["10 Hz", "10 kHz"]],
  ] as [Axis, Range, number, string[]][])("are round over %s %o", (axis, range, most, texts) => {
    expect(labels(axis, range, most)).toEqual(texts);
  });

  it("are never fewer than two, and never more than there is room for", () => {
    const starts = [-97, -3.3, -0.12, 0, 0.1, 0.9, 41, 1234];
    const lengths = [0.0007, 0.4, 0.8, 1.9, 7, 24, 170, 5000];
    for (const unit of ["V", "A", "s", "dB", "°"] as const) {
      for (const from of starts) {
        for (const length of lengths) {
          for (const most of [0, 1, 2, 3, 5, 8]) {
            const ticks = ticksOf(unit, [from, from + length], most);
            const what = `${unit} ${from} + ${length}, ${most}: ${ticks.map(({ at }) => at)}`;
            expect(ticks.length, what).toBeGreaterThanOrEqual(2);
            expect(ticks.length, what).toBeLessThanOrEqual(Math.max(most, 2) + 1);
            expect(new Set(ticks.map(({ label }) => label)).size, what).toBe(ticks.length);
            const gaps = ticks.slice(1).map(({ at }, before) => at - (ticks[before]?.at ?? NaN));
            expect(Math.max(...gaps) - Math.min(...gaps), what).toBeLessThan(length * 1e-6);
          }
        }
      }
    }
  });

  it("have room between them on a tenfold axis as well", () => {
    for (const from of [0.9, 1, 6, 41, 1000]) {
      for (const factor of [1.2, 1.7, 3, 7, 10, 40, 250, 1e4, 1e6, 1e9]) {
        for (const most of [0, 1, 2, 3, 5, 8]) {
          const ticks = ticksOf({ tenfold: "Ω" }, [from, from * factor], most);
          const along = ticks.map(({ at }) => Math.log(at / from) / Math.log(factor));
          const gaps = along.slice(1).map((place, before) => place - (along[before] ?? NaN));
          const what = `${from} to ${from * factor}, ${most}: ${ticks.map(({ at }) => at)}`;
          expect(ticks.length, what).toBeGreaterThanOrEqual(2);
          expect(ticks.length, what).toBeLessThanOrEqual(Math.max(most, 2) + 1);
          expect(Math.min(...gaps) * Math.max(most, 2), what).toBeGreaterThan(0.5);
        }
      }
    }
  });
});

describe("an axis for values that were tried", () => {
  it.each([
    ["Ω", [1000, 10_000, 100_000], { tenfold: "Ω" }],
    ["Ω", [100_000, 1000, 4700, 22_000], { tenfold: "Ω" }],
    ["Ω", [8000, 9000, 10_000, 11_000, 12_000], "Ω"],
    ["Ω", [0, 100, 10_000], "Ω"],
    ["V", [-5, 5], "V"],
    ["°C", [1, 10, 100], "°C"],
    ["F", [1e-7], "F"],
    ["F", [1e-7, 1e-7], "F"],
  ] as [Unit, number[], Axis][])("spreads %s %o evenly", (unit, values, axis) => {
    expect(axisFor(unit, values)).toEqual(axis);
  });

  it("has room at both ends, also for a single value", () => {
    expect(around("V", [6, 2, 4])).toEqual([1.84, 6.16]);
    const [from, to] = around({ tenfold: "Ω" }, [1000, 100_000]);
    expect([Math.log10(from), Math.log10(to)].map((power) => Number(power.toFixed(9)))).toEqual([2.92, 5.08]);
    expect([around("V", [5]), around("V", [0])]).toEqual([[4.5, 5.5], [-1, 1]]);
  });

  it("leads from one value to the next, and past those that are there twice", () => {
    const places = [1, 2, 2, 5];
    expect([nextTo(places, undefined, 1), nextTo(places, undefined, -1)]).toEqual([1, 5]);
    expect([nextTo(places, 1, 1), nextTo(places, 2, 1), nextTo(places, 5, 1)]).toEqual([2, 5, 5]);
    expect([nextTo(places, 5, -1), nextTo(places, 2, -1), nextTo(places, 1, -1)]).toEqual([2, 1, 1]);
    const x = scaleOf({ tenfold: "Ω" }, [1, 100], [0, 100]);
    expect([24, 26, 80].map((pixel) => nearestTo([1, 10, 100], pixel, x))).toEqual([1, 10, 100]);
  });
});

describe("the visible part", () => {
  const whole: Range = [0, 0.01];

  it("zooms in and out at a place that stays where it is", () => {
    const closer = zoomed("s", whole, whole, 2, 0.004);
    expect(closer.map((at) => Number(at.toFixed(9)))).toEqual([0.002, 0.007]);
    const { pixelOf } = scaleOf("s", closer, [0, 100]);
    expect(pixelOf(0.004)).toBeCloseTo(40, 9);
    expect(zoomed("s", closer, whole, 0.4, 0.004)).toBe(whole);
  });

  it("does the same in decades over frequency", () => {
    const closer = zoomed("Hz", [10, 1e5], [10, 1e5], 2, 1000);
    expect(closer.map(Math.round)).toEqual([100, 10_000]);
  });

  it("ends where the curves end, exactly", () => {
    const [, decades] = [whole, [10, 1e6] as Range];
    expect(moved("s", [0.002, 0.007], whole, 5)[1]).toBe(0.01);
    expect(moved("s", [0.002, 0.007], whole, -5)[0]).toBe(0);
    expect(moved("Hz", [100, 1e4], decades, 9)[1]).toBe(1e6);
    expect(within("s", [5, 6], whole)).toBe(whole);
  });

  it("stays large enough for numbers that can be told apart", () => {
    const closest = zoomed("s", whole, whole, 1e9, 0.005);
    expect(closest[1] - closest[0]).toBeCloseTo(1e-8, 12);
  });
});

describe("the part that is asked for", () => {
  const run = { job: "job", axis: "s", whole: [0, 10] } as const;
  const whole: Range = [...run.whole];

  it("goes beyond what is seen, and stays as long as it will do", () => {
    const part = partFor({ ...run, whole }, [4, 5], null);
    expect(part).toEqual([3.5, 5.5]);
    expect(partFor({ ...run, whole }, [4.4, 5.4], part)).toBe(part);
    expect(partFor({ ...run, whole }, [4.8, 5.8], part)).toEqual(widened("s", [4.8, 5.8], whole));
    expect(partFor({ ...run, whole }, [4, 4.5], part)).toEqual([3.75, 4.75]);
  });

  it("lies within a run that ends earlier than the view", () => {
    const short: Range = [0, 1];
    const part = partFor({ ...run, whole: short }, [5, 5.2], null);
    expect(part[1]).toBe(1);
    expect(part[0]).toBeLessThan(1);
    expect(covers(part, [5, 5.2], short)).toBe(true);
  });
});

describe("how many points are asked for", () => {
  it("gives every pixel two, and all curves together no more than can be drawn", () => {
    expect([pointsFor(600, 1), pointsFor(900, 8), pointsFor(9000, 1)]).toEqual([1500, 2000, 5000]);
    expect(pointsFor(900, 50)).toBe(1200);
    expect(pointsFor(900, 400)).toBe(200);
  });
});

describe("a line", () => {
  const ramp = line("V", [[0, 0], [2, 4], [4, 4]]);

  it("has its value where it is drawn, and none beyond its ends", () => {
    expect([0, 1, 2, 3, 4].map((at) => valueAt(ramp, at, "s"))).toEqual([0, 2, 4, 4, 4]);
    expect([-1, 5].map((at) => valueAt(ramp, at, "s"))).toEqual([undefined, undefined]);
    expect(valueAt(line("dB", [[10, 0], [1000, -40]]), 100, "Hz")).toBeCloseTo(-20, 9);
  });

  it("is as high as what can be seen of it", () => {
    const spike = line("V", [[0, 1], [1, 1], [2, 9], [3, 1], [4, 1]]);
    expect(extremesOf([spike], [0, 4], "s")).toEqual([1, 9]);
    expect(extremesOf([spike], [0, 1.5], "s")).toEqual([1, 5]);
    expect(extremesOf([spike], [6, 7], "s")).toBeUndefined();
  });

  it("gets room when it stands still, and none for noise that no number shows", () => {
    expect(heightOf([line("V", [[0, 5], [1, 5]])], [0, 1], "s")).toEqual([2.5, 7.5]);
    expect(heightOf([line("V", [[0, 0], [1, 0]])], [0, 1], "s")).toEqual([-1, 1]);
    for (const unit of ["dB", "°"] as const) {
      const noisy = heightOf([line(unit, [[0, 2e-13], [1, -4e-13]])], [0, 1], "Hz");
      expect(noisy.map((end) => Math.round(end * 1000) / 1000)).toEqual([-1, 1]);
      const [low, high] = heightOf([line(unit, [[0, 0], [1, 0.01]])], [0, 1], "Hz");
      expect([low! > -0.01, high! < 0.02]).toEqual([true, true]);
    }
    const [lowest, highest] = heightOf([line("V", [[0, 5], [1, 5.000001]])], [0, 1], "s");
    expect(highest - lowest).toBeGreaterThan(4);
  });

  it("T-SIMUI-10: has a gap where a run has failed", () => {
    const broken = line("V", [[0, 1], [1, 2], [2, NaN], [3, 8], [4, 9]]);
    expect([1, 1.5, 2, 2.5, 3].map((at) => valueAt(broken, at, "V"))).toEqual([2, undefined, undefined, undefined, 8]);
    expect(extremesOf([broken], [0, 4], "V")).toEqual([1, 9]);
    const [x, y] = [scaleOf("V", [0, 4], [0, 40]), scaleOf("V", [0, 10], [100, 0])];
    expect(pathOf(broken, [0, 4], x, y)).toBe("M0 90L10 80M30 20L40 10");
  });

  it("does not make room for a gain that stands for no signal", () => {
    const [lowest] = heightOf([line("dB", [[10, 0], [100, -400], [1000, -400]])], [10, 1000], "Hz");
    expect(lowest).toBeGreaterThan(-400);
  });

  it("goes on at the other side of an angle without a line in between", () => {
    const angle = line("°", [[1, -170], [2, -179], [3, 179], [4, 170]]);
    expect(valueAt(angle, 2.4, "s")).toBe(-179);
    expect(valueAt(angle, 2.6, "s")).toBe(179);
    const [x, y] = [scaleOf("s", [1, 4], [0, 30]), scaleOf("°", [-180, 180], [36, 0])];
    expect(pathOf(angle, [1, 4], x, y)).toBe("M0 35L10 35.9M20 0.1L30 1");
  });
});

describe("strips", () => {
  it("give voltages and currents an axis each over the same time", () => {
    const strips = stripsOf({
      lines: [line("A", [[0, 0], [1, 0.02]]), line("V", [[0, 0], [1, 5]])],
      before: [line("V", [[0, 0], [1, 9]])],
      axis: "s",
      view: [0, 1],
      height: 212,
    });
    expect(strips.map(({ unit, top, height }) => [unit, top, height])).toEqual([["V", 0, 100], ["A", 112, 100]]);
    expect(strips[0]?.y.pixelOf(9)).toBeGreaterThan(0);
  });

  it("give a click to the line that it is nearest to", () => {
    const lines = [inRun(1, [[0, 0], [1, 1]]), inRun(2, [[0, 0], [1, 4]]), line("A", [[0, 1], [1, 1]])];
    const strips = stripsOf({ lines, before: [], axis: "s", view: [0, 1], height: 212 });
    const x = scaleOf("s", [0, 1], [0, 400]);
    const under = (left: number, value: number, strip = 0) => {
      const { top = 0, y } = strips[strip] ?? {};
      return lineAt(strips, "s", x, left, top + (y?.pixelOf(value) ?? 0));
    };
    expect([under(200, 0.55)?.run?.run, under(200, 1.9)?.run?.run, under(200, 1, 1)?.unit]).toEqual([1, 2, "A"]);
    expect(under(300, 2)).toBeUndefined();
  });

  it("give a click to a line that goes straight up there", () => {
    const step = inRun(1, [[0, 0], [0.5, 0], [0.5001, 5], [1, 5]]);
    const strips = stripsOf({ lines: [step], before: [], axis: "s", view: [0, 1], height: 200 });
    expect(lineAt(strips, "s", scaleOf("s", [0, 1], [0, 400]), 202, 100)).toBe(step);
  });

  it("T-SIMUI-04: are ready within a tenth of a second with as many points as the app gives", () => {
    const wave = Array.from({ length: 5000 }, (_, index): Point => [index / 5000, Math.sin(index)]);
    const lineOf = (_: unknown, color: number): Line => ({ ...line("V", wave), of: { net: `N${color}`, color } });
    const lines = Array.from({ length: 8 }, lineOf);
    const view: Range = [0.25, 0.75];
    const draw = () => {
      const start = performance.now();
      const [strip] = stripsOf({ lines, before: lines, axis: "s", view, height: 200 });
      if (!strip) throw new Error("There is no strip.");
      const x = scaleOf("s", view, [0, 1200]);
      const paths = [...strip.lines, ...strip.before].map((drawn) => pathOf(drawn, view, x, strip.y));
      const took = performance.now() - start;
      expect(paths.every((path) => path.length > 1000)).toBe(true);
      return took;
    };
    // A single try tells how busy the computer is, not how fast this can be.
    expect(Math.min(...Array.from({ length: 5 }, draw))).toBeLessThan(100);
  });
});

describe("names at lines", () => {
  const [x, y] = [scaleOf("s", [0, 1], [0, 400]), scaleOf("V", [0, 10], [200, 0])];
  const namesOf = (lines: Line[], chosen?: number, width = 400) =>
    labelsOf({ lines, axis: "s", x, y, width, height: 200, chosen });

  it("T-SIMUI-10: stand where the lines are farthest apart, each on its own", () => {
    const names = namesOf([1, 3, 5, 9].map((end, index) => inRun(index + 1, [[0, 0], [1, end]])));
    expect(names.map(({ text }) => text).toSorted()).toEqual(["Run 1", "Run 2", "Run 3", "Run 4"]);
    expect(new Set(names.map(({ x }) => x)).size).toBe(1);
    expect(names[0]?.x).toBeGreaterThan(300);
    for (const { x: left, y: top, key } of names) {
      const end = [1, 3, 5, 9][Number(key.slice(-1)) - 1] ?? 0;
      expect(top).toBeCloseTo(y.pixelOf((end * left) / 400), 6);
    }
  });

  it("leave out what has no room, but neither the ends nor the one that is chosen", () => {
    const close = [5, 5.2, 5.4, 5.6, 5.8].map((level, index) => inRun(index + 1, [[0, level], [1, level]]));
    expect(namesOf(close).map(({ text }) => text).toSorted()).toEqual(["Run 1", "Run 5"]);
    expect(namesOf(close, 3).map(({ text }) => text)).toEqual(["Run 3"]);
    expect(namesOf(close, 3, 100)).toEqual([]);
  });

  it("are not written for a single run, and only where a line can be seen", () => {
    expect(namesOf([line("V", [[0, 5], [1, 5]])])).toEqual([]);
    expect(namesOf([inRun(1, [[0, 50], [1, 50]]), inRun(2, [[0, 5], [1, 5]])]).map(({ text }) => text)).toEqual([
      "Run 2",
    ]);
  });
});
