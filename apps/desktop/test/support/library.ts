import { fireEvent, screen } from "@testing-library/react";

import { settle } from "./open";

const search = () => screen.queryByRole("combobox", { name: "Search" });

export const isLibraryOpen = (): boolean => search() !== null;

/** Takes a result from the open library window. `downwards` counts from the first one. */
export async function takeFromLibrary(downwards = 0): Promise<void> {
  const field = search();
  if (!field) throw new Error("The library is not open.");
  for (let step = 0; step < downwards; step += 1) fireEvent.keyDown(field, { key: "ArrowDown" });
  await settle();
  fireEvent.keyDown(field, { key: "Enter" });
  await settle();
  await settle();
}
