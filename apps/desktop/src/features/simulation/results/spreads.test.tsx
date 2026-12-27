import { fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { FailedRun, Measured, Runs, Tolerated } from "../../../shared/contract";
import { useSeveral } from "../curves/useSeveral";
import { RunNotes } from "./RunNotes";
import { Spreads } from "./Spreads";

const VALUES = [1000, 100_000, 0, 10_000];
const NO_SOLUTION = { code: "NO_SOLUTION", message: "the simulator found no solution at OUT", details: null } as const;
const failed = (run: number, value: number): FailedRun => ({
  run,
  changed: [{ name: "R1", value, unit: "Ω" }],
  error: NO_SOLUTION,
});

/** R1 with four values, the third of which fails. */
const RISE: Measured = {
  name: "Rise",
  unit: "s",
  at_most: 0.001,
  passed: false,
  spread: {
    lowest: { value: 0.0002, run: 1 },
    highest: { value: 0.0015, run: 2 },
    passed: 2,
    without_value: 1,
  },
};
const PEAK: Measured = {
  name: "Peak",
  unit: "V",
  spread: { lowest: { value: 3, run: 2 }, highest: { value: 5, run: 1 }, without_value: 1 },
};
const MEASURED = [[0.0002, 5], [0.0015, 3], [], [0.0009, 4]];
const SWEEP: Runs = {
  done: 4,
  of: 4,
  failed: 1,
  failures: [failed(3, 0)],
  name: "R1",
  unit: "Ω",
  values: VALUES.map((value, index) => ({ run: index + 1, value, measured: MEASURED[index] ?? [] })),
};

const tolerated = (content: Partial<Tolerated> = {}): Runs => ({
  done: 101,
  of: 101,
  failed: 0,
  failures: [],
  tolerances: { with: 12, without: 0, unreadable: [], influences: [], ...content },
});

function Shown({ measurements, runs }: { measurements: Measured[]; runs: Runs }) {
  const several = useSeveral(runs, measurements);
  return several && <Spreads {...{ measurements, runs, several }} />;
}

const show = (measurements: Measured[], runs: Runs) => render(<Shown {...{ measurements, runs }} />);

const plain = (text: string | null | undefined) => (text ?? "").replaceAll("\u00a0", " ");
const block = (name: string) => screen.getByRole("group", { name });
/** The name, the value and where it was, one after the other. */
const numbers = (name: string) => {
  const facts = [...block(name).querySelectorAll("dl > div")];
  return facts.map((fact) => [...fact.children].map((cell) => plain(cell.textContent)));
};
const picture = (name: string) => screen.getByRole("slider", { name });
const reading = (name: string) => plain(picture(name).getAttribute("aria-valuetext"));
const press = (name: string, key: string) => fireEvent.keyDown(picture(name), { key });

beforeEach(() => {
  // With 240 pixels between the first value and the last, and those of the axis beside them.
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(68 + 240 + 14);
});

describe("a measurement of a sweep", () => {
  it("T-SIMUI-10: tells how low and how high it goes, at which values, and how many are fine", () => {
    show([RISE, PEAK], SWEEP);
    expect(numbers("Rise")).toEqual([
      ["Lowest", "200 µs", "at 1 kΩ"],
      ["Highest", "1.5 ms", "at 100 kΩ"],
      ["Passed", "2 of 4"],
    ]);
    expect(numbers("Peak")).toEqual([["Lowest", "3 V", "at 100 kΩ"], ["Highest", "5 V", "at 1 kΩ"]]);
    const rise = within(block("Rise"));
    expect([rise.queryByText("Failed"), rise.queryByText(/At most/)].map((one) => plain(one?.textContent))).toEqual([
      "Failed",
      "At most 1 ms",
    ]);
    expect(rise.getByText("1 run has no value.")).toBeTruthy();
    expect(screen.getByText("1 of 1 failed")).toBeTruthy();
  });

  it("T-SIMUI-10: is a curve over the values, with a gap where a run has failed", () => {
    show([RISE, PEAK], SWEEP);
    const rise = block("Rise");
    // 0 Ω comes first, so the gap is before the line begins.
    expect(rise.querySelector("path.sm-line")?.getAttribute("d")?.match(/[ML]/g)).toEqual(["M", "L", "L"]);
    expect(rise.querySelectorAll(".sm-dot")).toHaveLength(3);
    expect(rise.querySelectorAll(".sm-beyond")).toHaveLength(1);
    expect(rise.querySelectorAll(".sm-limit")).toHaveLength(1);
    expect(block("Peak").querySelectorAll(".sm-beyond, .sm-limit")).toHaveLength(0);
    expect(rise.querySelector(".sm-axis-name")?.textContent).toBe("R1");
  });

  it("T-SIMUI-10: reads its value by key, also that a run has failed", () => {
    show([RISE, PEAK], SWEEP);
    expect(reading("Rise over R1")).toBe("No value chosen");
    press("Rise over R1", "ArrowRight");
    expect(reading("Rise over R1")).toBe("0 Ω: failed");
    press("Rise over R1", "ArrowRight");
    press("Rise over R1", "ArrowUp");
    expect([reading("Rise over R1"), reading("Peak over R1")]).toEqual(["10 kΩ: 900 µs", "10 kΩ: 4 V"]);
    press("Rise over R1", "ArrowLeft");
    expect(plain(block("Rise").querySelector(".sm-place")?.textContent)).toBe("1 kΩ: 200 µs");
    fireEvent.blur(picture("Rise over R1"));
    expect(reading("Peak over R1")).toBe("No value chosen");
  });

  it("reads the value under the pointer in all pictures, and keeps the one that was clicked", () => {
    show([RISE, PEAK], SWEEP);
    const rise = picture("Rise over R1");
    fireEvent.pointerMove(rise, { clientX: 68 + 239 });
    expect([reading("Rise over R1"), reading("Peak over R1")]).toEqual(["100 kΩ: 1.5 ms", "100 kΩ: 3 V"]);
    fireEvent.click(rise);
    fireEvent.pointerLeave(rise);
    expect(reading("Peak over R1")).toBe("100 kΩ: 3 V");
  });

  it("shows a limit only when it is near", () => {
    const limits = (at_least: number, at_most: number) => [RISE, { ...PEAK, at_least, at_most, passed: true }];
    const view = show(limits(2, 100), SWEEP);
    expect(block("Peak").querySelectorAll(".sm-limit")).toHaveLength(1);
    view.rerender(<Shown measurements={limits(4, 4)} runs={SWEEP} />);
    expect(block("Peak").querySelectorAll(".sm-limit")).toHaveLength(1);
  });

  it("says why it has no value in any run, without a picture", () => {
    show([{ name: "Rise", unit: "s", at_most: 1, passed: false, no_value: "never_reached" }], SWEEP);
    expect(block("Rise").textContent).toContain("The curve does not get there.");
    expect(screen.queryByRole("slider")).toBeNull();
  });
});

describe("a measurement of tolerances", () => {
  const spread = (passed?: number) => ({
    lowest: { value: 0.0007, run: 8 },
    highest: { value: 0.0012, run: 9 },
    as_drawn: 0.0009,
    ...(passed !== undefined && { passed }),
    without_value: 0,
  });

  it("T-SIMUI-11: tells how it is as drawn, how far it goes, and which parts do most", () => {
    const influences = [[{ part: "C1", change: 0.0000916291 }, { part: "supply", change: -0.0000458 }]];
    const measured: Measured = { name: "Rise", unit: "s", at_most: 0.001, passed: false, spread: spread(7) };
    show([measured], tolerated({ influences }));
    // "Extremes" looks for the worst, so nobody should count how many of its runs are fine.
    expect(numbers("Rise")).toEqual([["As drawn", "900 µs"], ["Lowest", "700 µs"], ["Highest", "1.2 ms"]]);
    const parts = within(screen.getByRole("table", { name: "What moves it most" })).getAllByRole("row").slice(1);
    expect(parts.map((row) => plain(row.textContent))).toEqual(["C1+91.6 µs", "supply-45.8 µs"]);
    const [up, down] = [...document.querySelectorAll<HTMLElement>(".sm-bars span")];
    expect([up?.style.left, up?.style.width]).toEqual(["50%", "50%"]);
    expect(Number.parseFloat(down?.style.left ?? "") + Number.parseFloat(down?.style.width ?? "")).toBeCloseTo(50);
    expect(screen.queryByRole("slider")).toBeNull();
  });

  it("T-SIMUI-11: tells how many of the random ones have passed", () => {
    show([{ name: "Rise", unit: "s", at_most: 0.001, passed: false, spread: spread(98) }], tolerated());
    expect(numbers("Rise").at(-1)).toEqual(["Passed", "98 of 101"]);
    expect(screen.queryByRole("table")).toBeNull();
  });

  it("is not decided when it was stopped before a run has failed", () => {
    const measured: Measured = { name: "Rise", unit: "s", at_most: 0.002, spread: spread(37) };
    show([measured, { ...measured, name: "Fall", at_most: 0.001, passed: false }], { ...tolerated(), done: 37 });
    expect(within(block("Rise")).getByText("Not decided")).toBeTruthy();
    expect(numbers("Rise").at(-1)).toEqual(["Passed", "37 of 37"]);
    expect(screen.getByText("1 of 2 failed")).toBeTruthy();
  });

  it("is not decided as a whole when nothing has failed by then", () => {
    show([{ name: "Rise", unit: "s", at_most: 0.002, spread: spread(37) }], { ...tolerated(), done: 37 });
    expect(screen.getAllByText("Not decided")).toHaveLength(2);
  });
});

describe("notes about the runs", () => {
  const notes = (runs: Runs, wasStopped = false) =>
    plain(render(<RunNotes runs={runs} wasStopped={wasStopped} />).container.textContent);

  it("T-SIMUI-11: say how many parts have no tolerance, and that nothing is proven", () => {
    expect(notes(tolerated({ without: 5 }))).toBe(
      "12 values were varied within tolerances. 5 parts have no tolerance and stayed as drawn." +
        "This is no proof. The worst values need not be among those that were tried.",
    );
    expect(notes(tolerated({ with: 1, without: 1, influences: [[]] }))).toBe(
      "1 value was varied within its tolerance. 1 part has no tolerance and stayed as drawn." +
        "This is no proof. With values in between, or together in another way, it can still come out worse.",
    );
    expect(notes(tolerated())).not.toContain("stayed as drawn");
  });

  it("T-SIMUI-10: name the runs that have failed, by their values and reasons", () => {
    const other = { ...failed(1, 1000), error: { ...NO_SOLUTION, message: "it took too long" } };
    expect(notes({ ...SWEEP, failed: 3, failures: [other, failed(3, 0), failed(4, 0.1)] })).toBe(
      "3 of 4 runs failed.It took too long.R1 1 kΩThe simulator found no solution at OUT.R1 0 ΩR1 100 mΩ",
    );
    const heat: FailedRun = { run: 2, changed: [{ name: "temperature", value: 125, unit: "°C" }], error: NO_SOLUTION };
    expect(notes({ ...SWEEP, failures: [heat] })).toContain("at 125 °C");
  });

  it("T-SIMUI-11: tell all values of a failed run, and that there are more of them", () => {
    const changed = [{ name: "R1", value: 10_500, unit: "Ω" }, { name: "C1", value: 9.5e-8, unit: "F" }] as const;
    const failureOf = (_: unknown, at: number) => ({ run: 17 + at, changed: [...changed], error: NO_SOLUTION });
    const failures = Array.from({ length: 10 }, failureOf);
    const text = notes({ ...tolerated(), failed: 12, failures });
    expect(text).toContain(
      "12 of 101 runs failed.The simulator found no solution at OUT.Run 17: R1 10.5 kΩ, C1 95 nFRun 18: ",
    );
    expect(text).toContain("Run 26: R1 10.5 kΩ, C1 95 nFThese are the first 10.");
  });

  it("say after how many runs it was stopped", () => {
    expect(notes({ ...SWEEP, done: 3, of: 50, failed: 0, failures: [] }, true)).toBe("Stopped after 3 of 50 runs.");
    expect(notes({ ...SWEEP, failed: 0, failures: [] })).toBe("");
  });
});
