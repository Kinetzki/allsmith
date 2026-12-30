import { fireEvent, within } from "@testing-library/react";

import { dialog } from "./app";

/** The ticks of an open list, by what their lines say. */
export const boxes = () => within(dialog()).getAllByRole<HTMLInputElement>("checkbox");
export const box = (line: string) => within(dialog()).getByRole<HTMLInputElement>("checkbox", { name: line });
export const isTicked = ({ checked, indeterminate }: HTMLInputElement) => (indeterminate ? "in part" : checked);
export const lines = () =>
  boxes().map((one) => [one.closest("label")?.textContent?.replace(/\s+/g, " ").trim(), isTicked(one)]);
export const click = (line: string) => fireEvent.click(box(line));
