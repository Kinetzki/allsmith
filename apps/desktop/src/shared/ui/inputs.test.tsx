import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { AngleInput, CountInput, LengthInput } from ".";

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
