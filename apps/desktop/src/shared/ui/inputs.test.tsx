import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { AngleInput, CountInput, LengthInput, PercentInput, Select } from ".";

const HUGE = "9".repeat(400);

type Report = (value: number | undefined) => void;

const type = (text: string) => fireEvent.change(screen.getByLabelText("Amount"), { target: { value: text } });

describe("fields for numbers", () => {
  it.each([
    ["length", (report: Report) => <LengthInput label="Amount" units="millimeters" value={1} onChange={report} />],
    ["angle", (report: Report) => <AngleInput label="Amount" value={1} onChange={report} />],
    ["count", (report: Report) => <CountInput label="Amount" value={1} onChange={report} />],
  ])("report no %s that is larger than any project can hold", (_, field) => {
    const report = vi.fn();
    render(field(report));
    for (const text of ["1000001", HUGE]) {
      type(text);
      expect(report).toHaveBeenLastCalledWith(undefined);
    }
    type("1000000");
    expect(report).toHaveBeenLastCalledWith(1_000_000);
  });

  it("say what is wrong once the user leaves them", () => {
    render(<CountInput label="Amount" value={undefined} onChange={() => undefined} />);
    type(HUGE);
    fireEvent.blur(screen.getByLabelText("Amount"));
    expect(screen.getByRole("alert").textContent).toBe("That number is too large.");
  });
});

describe("a field for a part", () => {
  const show = (value: number | undefined, report: Report = () => undefined) =>
    render(<PercentInput label="Amount" value={value} onChange={report} />);

  it.each([
    [0.05, "5"],
    [-0.1, "-10"],
    [0.07, "7"],
    [0, "0"],
  ])("shows %d as percent", (part, shown) => {
    show(part);
    expect(screen.getByLabelText<HTMLInputElement>("Amount").value).toBe(shown);
  });

  it.each([
    ["5", 0.05],
    ["-10 %", -0.1],
    [".5%", 0.005],
    ["5 mm", undefined],
    ["", undefined],
  ])("reads %j", (typed, part) => {
    const report = vi.fn();
    show(0.2, report);
    type(typed);
    expect(report.mock.calls).toEqual([[part]]);
  });
});

describe("a field with choices", () => {
  const list = () => screen.getByLabelText<HTMLSelectElement>("Amount");

  it("lists them under their headings, and the others as they come", () => {
    const report = vi.fn();
    const options = [
      { value: "a", label: "Plate", group: "Parts" },
      { value: "b", label: "Main board", group: "Boards" },
      { value: "c", label: "Pin", group: "Parts" },
      { value: "d", label: "Nothing" },
    ];
    render(<Select label="Amount" value="a" options={options} onChange={report} />);
    const shown = [...list().children].map((child) =>
      child instanceof HTMLOptGroupElement ? [child.label, ...[...child.children].map(({ textContent }) => textContent)] : child.textContent,
    );
    expect(shown).toEqual([["Parts", "Plate", "Pin"], ["Boards", "Main board"], "Nothing"]);
    fireEvent.change(list(), { target: { value: "b" } });
    expect(report.mock.calls).toEqual([["b"]]);
  });
});
