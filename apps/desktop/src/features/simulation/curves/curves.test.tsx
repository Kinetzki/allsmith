import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { settle } from "../../../../test/support/open";
import type { Curve, Recorded, ShownCurves, Unit } from "../../../shared/contract";
import { Curves } from "./Curves";
import { keyOf, type Picked, type Point } from "./lines";
import type { Range } from "./range";

/** Of a line at its place on the axis. */
type Recorder = (place: number) => number;

interface PlayedRun {
  axis: Unit | null;
  whole: Range;
  curves: { of: Recorded; unit: Unit; at: Recorder }[];
}

/** So wide that there are 600 pixels for the lines, which begin at pixel 68. */
const [LEFT, WIDTH] = [68, 600];

const net = (name: string, at: Recorder, unit: Unit = "V") => ({ of: { net: name }, unit, at });
const into = (pin: string, at: Recorder) => ({ of: { current: pin }, unit: "A" as const, at });

/** Ten milliseconds in which everything rises evenly. */
const FIRST: PlayedRun = {
  axis: "s",
  whole: [0, 0.01],
  curves: [net("OUT", (t) => 300 * t), net("+5V", () => 5), into("R1.1", (t) => t)],
};
const SECOND: PlayedRun = {
  axis: "s",
  whole: [0, 0.01],
  curves: [net("OUT", (t) => 500 * t), net("+5V", () => 5), net("NEW", () => 1), into("R1.1", (t) => 2 * t)],
};
const SWEPT: PlayedRun = {
  axis: "Hz",
  whole: [10, 100_000],
  curves: [net("OUT", (f) => -20 * Math.log10(f / 10), "dB"), net("OUT", (f) => -20 * Math.log10(f / 10) - 5, "°")],
};
const STILL: PlayedRun = {
  axis: null,
  whole: [0, 0],
  curves: [net("OUT", () => 3.3), net("LED", () => 0.0021), into("R1.1", () => 0.0125)],
};

/** Gives curves as the app does, which never lets go of all of its points at once. */
function playing(runs: Record<string, PlayedRun>) {
  return vi.fn(async (job: string, of: Recorded[], part: Range | null, points: number): Promise<ShownCurves> => {
    const run = runs[job];
    if (!run) throw { code: "NOT_FOUND", message: "the curves had to make room for later ones", details: null };
    const wanted = of.length > 0 ? of.map(keyOf) : run.curves.map(({ of }) => keyOf(of));
    const found = run.curves.filter(({ of }) => wanted.includes(keyOf(of)));
    const [from, to] = part ?? run.whole;
    const place = (index: number) => {
      const share = index / (points - 1);
      return run.axis === "Hz" ? from * (to / from) ** share : from + share * (to - from);
    };
    const curves = found.map(({ of, unit, at }): Curve => {
      if (run.axis === null) return { ...of, unit, value: at(0) };
      const pointAt = (_: unknown, index: number): Point => [place(index), at(place(index))];
      return { ...of, unit, points: Array.from({ length: points }, pointAt) };
    });
    const known = new Set(found.map(({ of }) => keyOf(of)));
    const reason = "it was not recorded";
    const missing = of.filter((one) => !known.has(keyOf(one))).map((one) => ({ ...one, reason }));
    return { axis: run.axis, curves, missing };
  });
}

const PICKED: Picked[] = [
  { net: "OUT", color: 0 },
  { net: "+5V", color: 1 },
  { current: "R1.1", color: 2 },
];

async function show(runs: Record<string, PlayedRun>, picked = PICKED, before?: string) {
  const ask = playing(runs);
  const onTakeAway = vi.fn();
  const element = (picked: Picked[], job = "job") => (
    <Curves ask={ask} job={job} before={before} picked={picked} held={["LED"]} onTakeAway={onTakeAway} />
  );
  const view = render(element(picked));
  await settle();
  return {
    ask,
    onTakeAway,
    pick: async (next: Picked[], job?: string) => {
      view.rerender(element(next, job));
      await settle();
    },
    /** The last question about curves that are drawn. */
    lastPart: () => ask.mock.calls.at(-1)?.[2],
  };
}

const chart = () => screen.getByRole("application");
const at = (pixel: number, y = 40) => ({ clientX: LEFT + pixel, clientY: y });
const point = (pixel: number) => fireEvent.pointerMove(chart(), at(pixel));
/** What a table says, row by row. */
const rows = (name: string) =>
  within(screen.getByRole("table", { name }))
    .getAllByRole("row")
    .map((row) => [...row.children].map((cell) => (cell.textContent ?? "").replaceAll("\u00a0", " ")).filter(Boolean));
const lineOf = (name: string) => {
  const title = [...document.querySelectorAll("path > title")].find(({ textContent }) => textContent === name);
  return title?.parentElement ?? undefined;
};
const pointsOf = (name: string) => lineOf(name)?.getAttribute("d")?.split(/[ML]/).length ?? 0;
const numbers = () =>
  [...document.querySelectorAll("svg text")].map(({ textContent }) => textContent?.replace("\u00a0", " "));

async function drag(from: number, to: number, init: object = {}) {
  fireEvent.pointerDown(chart(), { button: 0, ...at(from), ...init });
  fireEvent.pointerMove(chart(), { buttons: 1, ...at((from + to) / 2), ...init });
  fireEvent.pointerMove(chart(), { buttons: 1, ...at(to), ...init });
  fireEvent.pointerUp(chart(), { button: 0, ...at(to), ...init });
  await settle();
}

async function wheel(pixel: number, deltaY: number) {
  const turn = new WheelEvent("wheel", { deltaY, cancelable: true, bubbles: true, ...at(pixel) });
  act(() => void chart().dispatchEvent(turn));
  await settle();
}

beforeEach(() => {
  vi.spyOn(Element.prototype, "clientWidth", "get").mockReturnValue(LEFT + WIDTH + 26);
  vi.spyOn(Element.prototype, "clientHeight", "get").mockReturnValue(244);
});

describe("Curves", () => {
  it("T-SIMUI-03: tells the time and all values where the pointer is", async () => {
    await show({ job: FIRST });
    expect(rows("Curves")).toEqual([["Curve", "Value"], ["OUT"], ["+5V"], ["Current into R1.1"]]);
    point(240);
    expect(rows("Curves")).toEqual([
      ["Curve", "4.00 ms"],
      ["OUT", "1.2000 V"],
      ["+5V", "5.0000 V"],
      ["Current into R1.1", "4.000 mA"],
    ]);
    fireEvent.pointerLeave(chart());
    expect(rows("Curves")[1]).toEqual(["OUT"]);
  });

  it("T-SIMUI-03: gives voltages and currents an axis each", async () => {
    await show({ job: FIRST });
    expect(numbers()).toEqual(expect.arrayContaining(["0 V", "2 V", "4 V", "0 mA", "5 mA", "10 mA", "0 ms", "10 ms"]));
    expect(document.querySelectorAll(".sm-ground")).toHaveLength(2);
  });

  it("T-SIMUI-03: begins at 0, also when the first values were recorded a little later", async () => {
    await show({ job: { ...FIRST, whole: [8e-7, 0.08] } });
    expect(numbers()).toEqual(expect.arrayContaining(["0 ms", "20 ms", "40 ms", "60 ms", "80 ms"]));
    expect(numbers().filter((label) => label === "0 ms")).toHaveLength(1);
  });

  it("T-SIMUI-03: reads the values by key as well", async () => {
    await show({ job: FIRST });
    fireEvent.keyDown(chart(), { key: "ArrowRight" });
    expect(rows("Curves")[0]).toEqual(["Curve", "5.00 ms"]);
    fireEvent.keyDown(chart(), { key: "ArrowLeft" });
    expect(rows("Curves")[0]).toEqual(["Curve", "4.87 ms"]);
  });

  it("T-SIMUI-03: shows gain and angle over frequency", async () => {
    await show({ job: SWEPT }, [{ net: "OUT", color: 0 }]);
    expect(screen.getByRole("application", { name: "Curves over frequency" })).toBeTruthy();
    point(300);
    expect(rows("Curves")).toEqual([["Curve", "1.00 kHz"], ["OUT", "-40.000 dB-45.000°"]]);
    expect(numbers()).toEqual(expect.arrayContaining(["10 Hz", "100 Hz", "1 kHz", "0 dB", "-80 dB", "-30°"]));
  });

  it("T-SIMUI-03: writes zero without decimals that mean nothing", async () => {
    const flat = [net("IN", () => 0, "dB"), net("IN", () => 0, "°")];
    await show({ job: { ...SWEPT, curves: flat } }, [{ net: "IN", color: 0 }]);
    point(300);
    expect(rows("Curves")).toEqual([["Curve", "1.00 kHz"], ["IN", "0.000 dB0.000°"]]);
  });

  it("T-SIMUI-03: shows a table at rest, with what is picked first", async () => {
    await show({ job: STILL }, [{ current: "R1.1", color: 0 }]);
    expect(screen.queryByRole("application")).toBeNull();
    expect(rows("Voltages and currents at rest")).toEqual([
      ["Net or pin", "Value"],
      ["Current into R1.1", "12.5 mA"],
      ["LEDNothing holds this net at a voltage.", "2.1 mV"],
      ["OUT", "3.3 V"],
    ]);
  });

  it("T-SIMUI-04: asks for finer points of the part that the wheel shows", async () => {
    const { ask, lastPart } = await show({ job: FIRST });
    const coarse = ask.mock.calls.length;
    // The wheel zooms by a factor of 9.49, and as much again as is seen is asked for beside it.
    await wheel(300, -1500);
    expect(ask.mock.calls).toHaveLength(coarse + 1);
    expect(lastPart()?.map((time) => time.toFixed(5))).toEqual(["0.00395", "0.00605"]);
    await wheel(300, 1500);
    expect(numbers()).toEqual(expect.arrayContaining(["0 ms", "10 ms"]));
    expect(ask.mock.calls.every(([, , , points]) => points <= 5000)).toBe(true);
  });

  it("T-SIMUI-04: shows the part that was dragged over, and the whole again", async () => {
    const { ask, lastPart } = await show({ job: FIRST });
    await drag(120, 240);
    expect(numbers()).toEqual(expect.arrayContaining(["2.0 ms", "3.0 ms", "4.0 ms"]));
    expect(lastPart()?.map((time) => time.toFixed(6))).toEqual(["0.001000", "0.005000"]);
    // Two points for each pixel, half of which lie beside the view.
    expect(pointsOf("OUT")).toBeGreaterThan(WIDTH);
    const asked = ask.mock.calls.length;
    fireEvent.click(screen.getByRole("button", { name: "Show the whole time" }));
    await settle();
    expect(numbers()).toEqual(expect.arrayContaining(["0 ms", "10 ms"]));
    expect(ask.mock.calls).toHaveLength(asked);
    expect(screen.queryByRole("button", { name: "Show the whole time" })).toBeNull();
  });

  it("T-SIMUI-04: stays as it is after a drag that goes only up or down", async () => {
    const { ask } = await show({ job: FIRST });
    const asked = ask.mock.calls.length;
    fireEvent.pointerDown(chart(), { button: 0, ...at(300, 50) });
    fireEvent.pointerMove(chart(), { buttons: 1, ...at(300, 90) });
    fireEvent.pointerUp(chart(), { button: 0, ...at(302, 90) });
    await settle();
    expect(numbers()).toEqual(expect.arrayContaining(["0 ms", "10 ms"]));
    expect(screen.queryByRole("button", { name: "Show the whole time" })).toBeNull();
    expect(ask.mock.calls).toHaveLength(asked);
  });

  it("T-SIMUI-04: moves without asking again as long as the points do", async () => {
    const { ask } = await show({ job: FIRST });
    await drag(120, 240);
    const asked = ask.mock.calls.length;
    await drag(300, 240, { shiftKey: true });
    expect(numbers()).toEqual(expect.arrayContaining(["2.5 ms", "4.0 ms"]));
    expect(ask.mock.calls).toHaveLength(asked);
    await drag(500, 100, { shiftKey: true });
    expect(ask.mock.calls).toHaveLength(asked + 1);
  });

  it("T-SIMUI-04: keeps the coarse picture until the finer one is there", async () => {
    const { ask } = await show({ job: FIRST });
    let answer = () => {};
    const waiting = new Promise<void>((resolve) => (answer = resolve));
    const reply = ask.getMockImplementation();
    ask.mockImplementationOnce(async (...question) => {
      await waiting;
      return reply?.(...question) as Promise<ShownCurves>;
    });
    await drag(120, 240);
    const coarse = pointsOf("OUT");
    expect(coarse).toBeGreaterThan(100);
    answer();
    await settle();
    expect(pointsOf("OUT")).toBeGreaterThan(2 * coarse);
  });

  it("T-SIMUI-05: shows the run before in grey, and hides it", async () => {
    await show({ job: SECOND, old: FIRST }, [...PICKED, { net: "NEW", color: 3 }], "old");
    expect(lineOf("OUT in the run before")?.classList.contains("sm-before")).toBe(true);
    expect(lineOf("NEW in the run before")).toBeUndefined();
    point(240);
    expect(rows("Curves")).toEqual([
      ["Curve", "4.00 ms", "Before"],
      ["OUT", "2.0000 V", "1.2000 V"],
      ["+5V", "5.0000 V", "5.0000 V"],
      ["Current into R1.1", "8.000 mA", "4.000 mA"],
      ["NEW", "1.0000 V"],
    ]);
    fireEvent.click(screen.getByLabelText("Show the run before"));
    await settle();
    expect(lineOf("OUT in the run before")).toBeUndefined();
    expect(rows("Curves")[0]).toEqual(["Curve", "4.00 ms"]);
  });

  it("T-SIMUI-05: compares values at rest", async () => {
    const old = { ...STILL, curves: [net("OUT", () => 3)] };
    await show({ job: STILL, old }, [], "old");
    expect(rows("Voltages and currents at rest")).toContainEqual(["OUT", "3.3 V", "3 V"]);
  });

  it("goes without the run before when it is about something else or its curves are gone", async () => {
    await show({ job: SECOND, old: STILL }, PICKED, "old");
    expect(rows("Curves")[0]).toEqual(["Curve", "Value"]);
    await show({ job: SECOND }, PICKED, "gone");
    expect(screen.getByText(/Its curves are not there. The curves had to make room for later ones/)).toBeTruthy();
  });

  it("keeps the part that is seen from one run to the next", async () => {
    const { pick, lastPart } = await show({ job: FIRST, next: SECOND });
    await drag(120, 240);
    await pick(PICKED, "next");
    expect(numbers()).toEqual(expect.arrayContaining(["2.0 ms", "4.0 ms"]));
    expect(lastPart()?.map((time) => time.toFixed(6))).toEqual(["0.001000", "0.005000"]);
  });

  it("says why something has no curve, and takes a curve away", async () => {
    const { onTakeAway, pick } = await show({ job: FIRST }, [{ net: "OUT", color: 0 }, { current: "U1.3", color: 1 }]);
    expect(rows("Curves")[2]).toEqual(["Current into U1.3It was not recorded."]);
    fireEvent.click(screen.getByRole("button", { name: "Take Current into U1.3 away" }));
    expect(onTakeAway).toHaveBeenCalledWith({ current: "U1.3", color: 1 });
    await pick([]);
    expect(screen.getByText("Click a net or a pin in the schematic to see its curve.")).toBeTruthy();
  });

  it("says when the curves cannot be read, and shows names as text only", async () => {
    await show({}, PICKED);
    expect(screen.getByRole("alert").textContent).toBe(
      "The curves could not be read. The curves had to make room for later ones.",
    );
    const odd = "<img src=x onerror=alert(1)>";
    await show({ job: { ...FIRST, curves: [net(odd, () => 1)] } }, [{ net: odd, color: 0 }]);
    expect(rows("Curves")[1]).toEqual([odd]);
    expect(document.querySelector("img")).toBeNull();
  });
});
