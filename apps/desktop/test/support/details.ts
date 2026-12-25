import { fireEvent, screen } from "@testing-library/react";

import { fill } from "./form";
import { settle } from "./open";

/** Types into a field of the details and presses Enter. */
export async function enter(label: string, value: string): Promise<void> {
  fill(label, value);
  fireEvent.keyDown(screen.getByLabelText(label), { key: "Enter" });
  await settle();
  await settle();
}

/** What is said below a field, a reason or a hint. */
export const noteAt = (label: string): string | null => {
  const note = screen.getByLabelText(label).getAttribute("aria-describedby");
  return note && (document.getElementById(note)?.textContent ?? null);
};

/** What went wrong, wherever it is shown. */
export const reasons = (): string[] => screen.queryAllByRole("alert").map(({ textContent }) => textContent);

export const rows = (table: string): string[][] =>
  [...screen.getByRole("table", { name: table }).querySelectorAll("tbody tr")].map((row) =>
    [...row.querySelectorAll("td")].map(({ textContent }) => textContent),
  );
