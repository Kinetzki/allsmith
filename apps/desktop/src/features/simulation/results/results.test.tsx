import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type { Basis, Measured, UnreadTolerance } from "../../../shared/contract";
import { Measurements } from "./Measurements";
import { ResultBasis } from "./ResultBasis";

const SOUND: Basis = { zero: "GND", left_out: [], models: [], held: [], nothing_to_simulate: 0, old_models: [] };
const DOUBTFUL: Basis = {
  ...SOUND,
  left_out: [
    { component: "u3", reference: "U3", reason: "no_model", nets: ["OUT"] },
    { component: "r7", reference: "R7", reason: "value_unreadable", nets: ["OUT", "LED"] },
  ],
  models: [
    { name: "2N3904", origin: "generic", components: [{ component: "q1", reference: "Q1" }] },
    { name: "BAT54", origin: "file", components: [{ component: "d1", reference: "D1" }] },
  ],
  held: ["SDA"],
};

function showBasis(basis: Basis, unread: UnreadTolerance[] = []) {
  const show = { toComponent: vi.fn(), toNet: vi.fn() };
  render(<ResultBasis basis={basis} unread={unread} show={show} />);
  return show;
}

const choose = (menu: string, item: string) => {
  fireEvent.click(screen.getByRole("button", { name: menu }));
  fireEvent.click(screen.getByRole("menuitem", { name: item }));
};

describe("ResultBasis", () => {
  it("T-SIMUI-02: names what is left out, generic and held, with a way to each", () => {
    const show = showBasis(DOUBTFUL);
    expect(screen.getAllByRole("button").map(({ textContent }) => textContent)).toEqual([
      "2 parts left out",
      "1 generic part",
      "1 held net",
    ]);
    choose("2 parts left out", "R7: its value cannot be read");
    expect(show.toComponent).toHaveBeenLastCalledWith("r7");
    choose("1 generic part", "Q1: 2N3904");
    expect(show.toComponent).toHaveBeenLastCalledWith("q1");
    choose("1 held net", "SDA");
    expect(show.toNet).toHaveBeenLastCalledWith("SDA");
  });

  it("T-SIMUI-13: says what a model lacks, for each component that has it", () => {
    const part = (reference: string) => ({ component: reference.toLowerCase(), reference });
    const show = showBasis({
      ...SOUND,
      models: [
        { name: "AO3400A", origin: "data_sheet", lacks: "its charge", components: [part("Q1"), part("Q3")] },
        { name: "CSD18510Q5B", origin: "data_sheet", components: [part("Q2")] },
      ],
    });
    expect(screen.getAllByRole("button").map(({ textContent }) => textContent)).toEqual(["1 incomplete model"]);
    choose("1 incomplete model", "Q1 lacks its charge");
    expect(show.toComponent).toHaveBeenLastCalledWith("q1");
    choose("1 incomplete model", "Q3 lacks its charge");
    expect(show.toComponent).toHaveBeenLastCalledWith("q3");
  });

  it("T-SIMUI-14: names the components that got another value after their model, with a way to each", () => {
    const older = { model: "Fast diode", for_value: "1N4148" };
    const show = showBasis({
      ...SOUND,
      old_models: [
        { component: "d1", reference: "D1", ...older, value: "SS34" },
        { component: "d2", reference: "D2", ...older, value: "" },
      ],
    });
    choose("2 models of old values", "D1: Fast diode was chosen for 1N4148, not for SS34");
    expect(show.toComponent).toHaveBeenLastCalledWith("d1");
    choose("2 models of old values", "D2: Fast diode was chosen for 1N4148");
    expect(show.toComponent).toHaveBeenLastCalledWith("d2");
  });

  it("T-SIMUI-11: names tolerances that cannot be read, with a way to each", () => {
    const show = showBasis(SOUND, [
      { component: "r4", reference: "R4", text: "5" },
      { component: "c2", reference: "C2", text: "K" },
    ]);
    choose("2 unreadable tolerances", "C2: K");
    expect(show.toComponent).toHaveBeenLastCalledWith("c2");
  });

  it("T-SIMUI-02: says nothing when there is no doubt", () => {
    showBasis({ ...SOUND, models: [{ name: "BAT54", origin: "data_sheet", components: [] }], nothing_to_simulate: 4 });
    expect(screen.queryByRole("button")).toBeNull();
  });
});

const rows = () =>
  within(screen.getByRole("table", { name: "Measurements" }))
    .getAllByRole("row")
    .slice(1)
    .map((row) => [...row.children].map((cell) => (cell.textContent ?? "").replaceAll("\u00a0", " ")));

describe("Measurements", () => {
  it("T-SIMUI-07: shows values with their limits, passed or failed", () => {
    const measurements: Measured[] = [
      { name: "Output", unit: "V", value: 3.2999, at_least: 3.2, at_most: 3.4, passed: true },
      { name: "Ripple", unit: "V", value: 0.0231, at_most: 0.02, passed: false },
      { name: "Start", unit: "s", value: 0.00012, at_least: 0.0001, passed: true },
      { name: "Load", unit: "A", value: 0.25 },
    ];
    render(<Measurements measurements={measurements} />);
    expect(rows()).toEqual([
      ["Output3.2 V to 3.4 V", "3.2999 V", "Passed"],
      ["RippleAt most 20 mV", "23.1 mV", "Failed"],
      ["StartAt least 100 µs", "120 µs", "Passed"],
      ["Load", "250 mA", ""],
    ]);
    expect(screen.getByText("1 of 3 failed")).toBeTruthy();
  });

  it("T-SIMUI-07: says why there is no value, and which component is missing", () => {
    const measurements: Measured[] = [
      { name: "Bus", unit: "V", no_value: "net_is_held", at_most: 1, passed: false },
      { name: "Rise", unit: "s", no_value: "never_reached" },
      { name: "Output", unit: "V", value: 3.3, at_least: 3, passed: true, without: ["U3"] },
      { name: "Supply", unit: "V", value: 5, without: ["U3", "U4"] },
    ];
    render(<Measurements measurements={measurements} />);
    expect(rows()).toEqual([
      ["BusAt most 1 VNothing holds its net at a voltage.", "No value", "Failed"],
      ["RiseThe curve does not get there.", "No value", ""],
      ["OutputAt least 3 VWithout U3, which is left out.", "3.3 V", "Passed"],
      ["SupplyWithout U3 and U4, which are left out.", "5 V", ""],
    ]);
  });

  it("T-SIMUI-07: judges nothing without limits", () => {
    render(<Measurements measurements={[{ name: "Output", unit: "V", value: 3.3 }]} />);
    expect(screen.queryByRole("columnheader", { name: "Limits" })).toBeNull();
    expect(screen.queryByText(/passed|failed/i)).toBeNull();
  });

  it("is not there when nothing is measured", () => {
    const { container } = render(<Measurements measurements={[]} />);
    expect(container.textContent).toBe("");
  });
});
